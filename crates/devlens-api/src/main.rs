use axum::{
    extract::{DefaultBodyLimit, State},
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use devlens_core::{analyze, impact, Report};
use serde::{Deserialize, Serialize};
use std::{path::PathBuf, sync::Arc, time::Duration};
use tokio::sync::Semaphore;
use tower_http::services::ServeDir;
#[derive(Clone)]
struct App {
    root: Option<PathBuf>,
    slots: Arc<Semaphore>,
}
#[derive(Deserialize)]
struct Request {
    source: String,
    kind: String,
}
#[derive(Serialize)]
struct Failure {
    error: String,
}
type ApiError = (StatusCode, Json<Failure>);
fn error(status: StatusCode, message: impl Into<String>) -> ApiError {
    (
        status,
        Json(Failure {
            error: message.into(),
        }),
    )
}
// Restrict API requests to the expected local host and client.
fn authorize(headers: &HeaderMap) -> Result<(), ApiError> {
    let host = headers
        .get("host")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if !matches!(host, "127.0.0.1:7878" | "localhost:7878") {
        return Err(error(StatusCode::FORBIDDEN, "Invalid Host"));
    }
    if let Some(origin) = headers.get("origin") {
        if !matches!(
            origin.to_str().unwrap_or(""),
            "http://127.0.0.1:7878" | "http://localhost:7878"
        ) {
            return Err(error(StatusCode::FORBIDDEN, "Invalid Origin"));
        }
    }
    if headers
        .get("x-devlens-client")
        .and_then(|v| v.to_str().ok())
        != Some("local")
    {
        return Err(error(StatusCode::FORBIDDEN, "Missing local client header"));
    }
    Ok(())
}
fn github_url(s: &str) -> bool {
    regex::Regex::new(
        r"^https://github\.com/[A-Za-z0-9][A-Za-z0-9._-]{0,99}/[A-Za-z0-9][A-Za-z0-9._-]{0,99}/?$",
    )
    .expect("constant regex")
    .is_match(s)
}
// Bound the clone duration while allowing slower connections to complete.
const DEFAULT_CLONE_TIMEOUT_SECS: u64 = 600;

fn parse_clone_timeout(value: Option<&str>) -> u64 {
    value
        .and_then(|s| s.parse::<u64>().ok())
        .filter(|n| (30..=3600).contains(n))
        .unwrap_or(DEFAULT_CLONE_TIMEOUT_SECS)
}

fn prepare_isolated_hooks_dir(workspace: &std::path::Path) -> std::io::Result<PathBuf> {
    let hooks_dir = workspace.join("empty-hooks");
    std::fs::create_dir_all(&hooks_dir)?;
    Ok(hooks_dir)
}

async fn clone_repository(
    source: &str,
    path: &std::path::Path,
    workspace: &std::path::Path,
) -> Result<(), ApiError> {
    use std::ffi::OsString;
    use std::process::Stdio;
    use tokio::io::AsyncReadExt;

    let seconds = parse_clone_timeout(std::env::var("DEVLENS_CLONE_TIMEOUT_SECS").ok().as_deref());
    let hooks_dir = prepare_isolated_hooks_dir(workspace).map_err(|e| {
        eprintln!("[DevLens] Cannot prepare isolated hooks directory: {e}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Cannot initialize isolated Git workspace",
        )
    })?;
    let mut hooks_arg = OsString::from("core.hooksPath=");
    hooks_arg.push(hooks_dir.as_os_str());
    let mut cmd = tokio::process::Command::new("git");
    cmd.env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", workspace.join("empty-config"))
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_CONFIG_COUNT", "0")
        .env_remove("GIT_CONFIG_PARAMETERS")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_SSH_COMMAND")
        .kill_on_drop(true)
        .args([
            "-c",
            "protocol.allow=never",
            "-c",
            "protocol.https.allow=always",
            "-c",
            "http.followRedirects=false",
        ])
        .arg("-c")
        .arg(&hooks_arg)
        .args([
            "-c",
            "credential.helper=",
            "clone",
            "--depth",
            "1",
            "--single-branch",
            "--no-tags",
            "--no-checkout",
            "--no-progress",
            "--",
        ])
        .arg(source)
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());

    eprintln!("[DevLens] Starting shallow clone (timeout: {seconds}s)");
    let started = std::time::Instant::now();
    let mut child = cmd.spawn().map_err(|e| {
        eprintln!("[DevLens] Git spawn failed: {e}");
        error(
            StatusCode::BAD_GATEWAY,
            "Cannot start Git; check that Git is installed and on PATH",
        )
    })?;
    // Drain stderr concurrently so a full pipe cannot stall Git. Keep only a
    // bounded tail for local diagnostics, never expose it to the browser.
    let mut stderr = child.stderr.take().expect("stderr is piped");
    let mut diagnostics = tokio::spawn(async move {
        let mut tail = Vec::new();
        let mut buf = [0u8; 4096];
        while let Ok(n) = stderr.read(&mut buf).await {
            if n == 0 {
                break;
            }
            tail.extend_from_slice(&buf[..n]);
            if tail.len() > 8192 {
                let excess = tail.len() - 8192;
                tail.drain(..excess);
            }
        }
        tail
    });
    let status = tokio::time::timeout(Duration::from_secs(seconds), child.wait()).await;
    if !matches!(&status, Ok(Ok(_))) {
        // Reap the direct Git child before the temporary workspace is dropped.
        let _ = child.kill().await;
    }
    let diagnostic_tail = match tokio::time::timeout(Duration::from_secs(2), &mut diagnostics).await
    {
        Ok(Ok(bytes)) => bytes,
        _ => {
            diagnostics.abort();
            Vec::new()
        }
    };
    // Git can include local paths or network details; keep diagnostics local.
    if !matches!(&status, Ok(Ok(s)) if s.success()) && !diagnostic_tail.is_empty() {
        eprintln!(
            "[DevLens] Git stderr: {:?}",
            String::from_utf8_lossy(&diagnostic_tail)
        );
    }
    match status {
        Err(_) => Err(error(StatusCode::GATEWAY_TIMEOUT, format!(
            "Clone timed out after {seconds}s. Check GitHub connectivity or increase DEVLENS_CLONE_TIMEOUT_SECS (30–3600). You can also analyze a local checkout."
        ))),
        Ok(Err(e)) => {
            eprintln!("[DevLens] Git wait failed: {e}");
            Err(error(StatusCode::BAD_GATEWAY, "Git process failed; check backend log"))
        }
        Ok(Ok(status)) if !status.success() => {
            eprintln!("[DevLens] Git exited with {status}");
            Err(error(StatusCode::BAD_GATEWAY, "Public repository clone failed; check URL, connectivity and backend log"))
        }
        Ok(Ok(_)) => {
            eprintln!("[DevLens] Clone completed in {:.1}s; extracting source", started.elapsed().as_secs_f64());
            Ok(())
        }
    }
}

// Acquire an analysis slot and retain temporary workspace ownership until scanning completes.
async fn scan(
    State(app): State<App>,
    headers: HeaderMap,
    Json(req): Json<Request>,
) -> Result<Json<Report>, ApiError> {
    authorize(&headers)?;
    let permit = app.slots.clone().try_acquire_owned().map_err(|_| {
        error(
            StatusCode::TOO_MANY_REQUESTS,
            "An analysis is already running",
        )
    })?;
    let (path, temp) = match req.kind.as_str() {
        "local" => {
            let root = app.root.as_ref().ok_or_else(|| {
                error(
                    StatusCode::FORBIDDEN,
                    "Local analysis requires DEVLENS_ROOT",
                )
            })?;
            let path = root
                .join(&req.source)
                .canonicalize()
                .map_err(|_| error(StatusCode::BAD_REQUEST, "Directory unavailable"))?;
            if !path.starts_with(root) || !path.is_dir() {
                return Err(error(
                    StatusCode::FORBIDDEN,
                    "Directory outside allowed root",
                ));
            }
            (path, None)
        }
        "github" => {
            if !github_url(&req.source) {
                return Err(error(
                    StatusCode::BAD_REQUEST,
                    "Use a public HTTPS github.com owner/repository URL",
                ));
            }
            let base = std::env::var_os("DEVLENS_TEMP")
                .map(PathBuf::from)
                .unwrap_or_else(|| {
                    std::env::current_dir()
                        .unwrap_or_else(|_| std::env::temp_dir())
                        .join(".devlens-workspaces")
                });
            std::fs::create_dir_all(&base).map_err(|e| {
                eprintln!("Workspace root: {e}");
                error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Cannot initialize workspace root",
                )
            })?;
            let mut attempt = 0;
            let temp = loop {
                match tempfile::Builder::new()
                    .prefix("devlens-")
                    .tempdir_in(&base)
                {
                    Ok(t) => break t,
                    Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied && attempt < 4 => {
                        attempt += 1;
                        tokio::time::sleep(Duration::from_millis(100 * attempt)).await;
                    }
                    Err(e) => {
                        eprintln!("Workspace creation: {e:?}");
                        return Err(error(
                            StatusCode::INTERNAL_SERVER_ERROR,
                            "Cannot create temporary workspace; check backend log and DEVLENS_TEMP",
                        ));
                    }
                }
            };
            let path = temp.path().join("repo");
            // No checkout: extract tracked regular blobs ourselves from Git's object database.
            clone_repository(&req.source, &path, temp.path()).await?;
            let treepath = temp.path().join("source");
            let repo = path.clone();
            let dest = treepath.clone();
            let (temp, result) = tokio::task::spawn_blocking(move || {
                let r = extract(&repo, &dest);
                (temp, r)
            })
            .await
            .map_err(|_| {
                error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Extraction worker failed",
                )
            })?;
            result.map_err(|_| {
                error(
                    StatusCode::BAD_REQUEST,
                    "Repository extraction failed or exceeded limits",
                )
            })?;
            (treepath, Some(temp))
        }
        _ => return Err(error(StatusCode::BAD_REQUEST, "Unsupported source kind")),
    };
    let report = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let _temp = temp;
        analyze(&path)
    })
    .await
    .map_err(|_| error(StatusCode::INTERNAL_SERVER_ERROR, "Analysis worker failed"))?
    .map_err(|_| {
        error(
            StatusCode::UNPROCESSABLE_ENTITY,
            "Repository analysis failed",
        )
    })?;
    Ok(Json(report))
}
// Extract tracked regular blobs without checking out or executing repository code.
fn extract(repo: &std::path::Path, dest: &std::path::Path) -> anyhow::Result<()> {
    use std::{
        fs,
        io::{BufRead, BufReader, Read},
        path::Component,
        process::{Command, Stdio},
    };
    fs::create_dir_all(dest)?;
    let mut tree = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(["ls-tree", "-r", "-z", "HEAD"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let result = (|| -> anyhow::Result<()> {
        let mut reader = BufReader::new(
            tree.stdout
                .take()
                .ok_or_else(|| anyhow::anyhow!("Missing stdout"))?,
        );
        let mut total = 0u64;
        let mut entries = 0;
        let mut extracted = 0;
        loop {
            let mut entry = Vec::new();
            let n = reader.by_ref().take(16385).read_until(0, &mut entry)?;
            if n == 0 {
                break;
            }
            entries += 1;
            if n > 16384 || entry.last() != Some(&0) || entries > 100_000 {
                anyhow::bail!("Tree limit");
            }
            entry.pop();
            let Ok(entry) = String::from_utf8(entry) else {
                continue;
            };
            let Some((meta, name)) = entry.split_once('\t') else {
                continue;
            };
            let fields: Vec<_> = meta.split_whitespace().collect();
            if fields.len() != 3 || !matches!(fields[0], "100644" | "100755") || fields[1] != "blob"
            {
                continue;
            }
            let relative = std::path::Path::new(name);
            if name.contains('\\')
                || name.contains(':')
                || relative
                    .components()
                    .any(|c| !matches!(c, Component::Normal(_)))
                || name.split('/').any(|p| {
                    p.starts_with('.') && p != ".gitignore"
                        || matches!(p, "node_modules" | "target" | "vendor" | "dist")
                })
            {
                continue;
            }
            if !matches!(
                relative.extension().and_then(|x| x.to_str()),
                Some("rs" | "py" | "js" | "jsx" | "mjs" | "mts" | "cjs" | "cts" | "ts" | "tsx")
            ) && !matches!(
                relative.file_name().and_then(|x| x.to_str()),
                Some(
                    ".gitignore"
                        | "Cargo.toml"
                        | "package.json"
                        | "tsconfig.json"
                        | "pyproject.toml"
                        | "requirements.txt"
                )
            ) {
                continue;
            }
            if name.split('/').any(|p| {
                let stem = p.split('.').next().unwrap_or("").to_ascii_uppercase();
                p.ends_with('.')
                    || p.ends_with(' ')
                    || matches!(
                        stem.as_str(),
                        "CON"
                            | "PRN"
                            | "AUX"
                            | "NUL"
                            | "COM1"
                            | "COM2"
                            | "COM3"
                            | "COM4"
                            | "COM5"
                            | "COM6"
                            | "COM7"
                            | "COM8"
                            | "COM9"
                            | "LPT1"
                            | "LPT2"
                            | "LPT3"
                            | "LPT4"
                            | "LPT5"
                            | "LPT6"
                            | "LPT7"
                            | "LPT8"
                            | "LPT9"
                    )
            }) {
                continue;
            }
            extracted += 1;
            if extracted > 5000 {
                anyhow::bail!("File limit");
            }
            if !fields[2].chars().all(|c| c.is_ascii_hexdigit()) {
                continue;
            }
            let mut blob = Command::new("git")
                .arg("-C")
                .arg(repo)
                .args(["cat-file", "blob", fields[2]])
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()?;
            let mut bytes = Vec::new();
            let read = blob
                .stdout
                .take()
                .ok_or_else(|| anyhow::anyhow!("Missing blob"))?
                .take(1_048_577)
                .read_to_end(&mut bytes);
            if read.is_err() || bytes.len() > 1_048_576 {
                let _ = blob.kill();
                let _ = blob.wait();
                continue;
            }
            if !blob.wait()?.success() {
                continue;
            }
            total += bytes.len() as u64;
            if total > 64 * 1024 * 1024 {
                anyhow::bail!("Source limit");
            }
            let out = dest.join(relative);
            if let Some(parent) = out.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(out, bytes)?;
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = tree.kill();
    }
    let status = tree.wait()?;
    result?;
    if !status.success() {
        anyhow::bail!("Tree command failed");
    }
    Ok(())
}
#[derive(Deserialize)]
struct ImpactRequest {
    report: Report,
    target: String,
}
// Expose the deterministic impact traversal through the local API.
async fn impact_route(
    headers: HeaderMap,
    Json(req): Json<ImpactRequest>,
) -> Result<Json<Vec<String>>, ApiError> {
    authorize(&headers)?;
    Ok(Json(impact(&req.report, &req.target)))
}
async fn health() -> impl IntoResponse {
    Json(serde_json::json!( {
        "status": "ok",
        "version": env!("CARGO_PKG_VERSION")
    }))
}
fn resolve_devlens_root(value: Option<&std::ffi::OsStr>) -> anyhow::Result<Option<PathBuf>> {
    let Some(raw) = value else {
        return Ok(None);
    };
    if raw.is_empty() {
        anyhow::bail!("DEVLENS_ROOT is set but empty. Unset it or set it to a valid directory.");
    }
    let path = PathBuf::from(raw);
    let canonical = path.canonicalize().map_err(|e| {
        anyhow::anyhow!(
            "Invalid DEVLENS_ROOT ('{}'): {e}. Set DEVLENS_ROOT to an existing directory.",
            path.display()
        )
    })?;
    if !canonical.is_dir() {
        anyhow::bail!(
            "Invalid DEVLENS_ROOT ('{}'): path is not a directory.",
            canonical.display()
        );
    }
    Ok(Some(canonical))
}

fn resolve_web_dist(
    env_val: Option<&std::ffi::OsStr>,
    cwd: &std::path::Path,
    exe_path: Option<&std::path::Path>,
) -> anyhow::Result<PathBuf> {
    if let Some(raw) = env_val {
        let dir = PathBuf::from(raw);
        if !dir.is_dir() || !dir.join("index.html").is_file() {
            anyhow::bail!(
                "DEVLENS_WEB_DIST ('{}') is missing index.html. Build the frontend with `npm --prefix apps/web ci && npm --prefix apps/web run build`.",
                dir.display()
            );
        }
        return Ok(dir);
    }

    let mut candidates = vec![cwd.join("apps").join("web").join("dist")];
    if let Some(exe_dir) = exe_path.and_then(|p| p.parent()) {
        candidates.push(exe_dir.join("web"));
        candidates.push(exe_dir.join("dist"));
        candidates.push(exe_dir.join("apps").join("web").join("dist"));
        candidates.push(
            exe_dir
                .join("..")
                .join("..")
                .join("apps")
                .join("web")
                .join("dist"),
        );
        candidates.push(
            exe_dir
                .join("..")
                .join("..")
                .join("..")
                .join("apps")
                .join("web")
                .join("dist"),
        );
    }

    for candidate in &candidates {
        if candidate.is_dir() && candidate.join("index.html").is_file() {
            return Ok(candidate
                .canonicalize()
                .unwrap_or_else(|_| candidate.clone()));
        }
    }

    anyhow::bail!(
        "Frontend bundle not found (missing apps/web/dist/index.html). Run `npm --prefix apps/web ci && npm --prefix apps/web run build` (or run scripts/setup.ps1 / scripts/setup.sh) before starting DevLens."
    );
}

fn warn_startup_environment() -> anyhow::Result<()> {
    if std::process::Command::new("git")
        .arg("--version")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_err()
    {
        eprintln!("[DevLens] Warning: `git` was not found on PATH. Public GitHub analysis will fail until Git is installed; local folder analysis remains available.");
    }

    if let Some(temp_base) = std::env::var_os("DEVLENS_TEMP") {
        let p = PathBuf::from(&temp_base);
        std::fs::create_dir_all(&p)
            .map_err(|e| anyhow::anyhow!("Cannot create DEVLENS_TEMP ('{}'): {e}", p.display()))?;
        let probe = tempfile::Builder::new()
            .prefix(".devlens-probe-")
            .tempdir_in(&p)
            .map_err(|e| {
                anyhow::anyhow!("DEVLENS_TEMP ('{}') is not writable: {e}", p.display())
            })?;
        probe.close()?;
    }
    Ok(())
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let root = resolve_devlens_root(std::env::var_os("DEVLENS_ROOT").as_deref())?;
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let exe = std::env::current_exe().ok();
    let web = resolve_web_dist(
        std::env::var_os("DEVLENS_WEB_DIST").as_deref(),
        &cwd,
        exe.as_deref(),
    )?;
    warn_startup_environment()?;

    let app = App {
        root,
        slots: Arc::new(Semaphore::new(1)),
    };
    let router = Router::new()
        .route("/api/health", get(health))
        .route("/api/analyze", post(scan))
        .route("/api/impact", post(impact_route))
        .layer(DefaultBodyLimit::max(2 * 1024 * 1024))
        .fallback_service(ServeDir::new(&web))
        .with_state(app);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:7878")
        .await
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::AddrInUse {
                anyhow::anyhow!(
                    "Port 127.0.0.1:7878 is already in use. Stop the existing DevLens instance or free port 7878 before starting DevLens."
                )
            } else {
                anyhow::anyhow!("Cannot bind to 127.0.0.1:7878: {e}")
            }
        })?;
    println!(
        "DevLens: http://127.0.0.1:7878 (frontend: {})",
        web.display()
    );
    axum::serve(listener, router).await?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clone_timeout_configuration() {
        assert_eq!(parse_clone_timeout(None), 600);
        assert_eq!(parse_clone_timeout(Some("900")), 900);
        assert_eq!(parse_clone_timeout(Some("30")), 30);
        assert_eq!(parse_clone_timeout(Some("3600")), 3600);
        for invalid in ["", "abc", "0", "29", "3601"] {
            assert_eq!(parse_clone_timeout(Some(invalid)), 600);
        }
    }

    #[test]
    fn urls() {
        assert!(github_url("https://github.com/owner/repo"));
        for bad in [
            "http://github.com/a/b",
            "https://github.com.evil.test/a/b",
            "https://github.com/a/b?x=1",
            "https://github.com/a/../b",
        ] {
            assert!(!github_url(bad));
        }
    }

    #[test]
    fn isolated_hooks_directory_is_created_inside_workspace() {
        let base = std::env::var_os("DEVLENS_TEST_TEMP")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/devlens-test-tmp")
            });
        std::fs::create_dir_all(&base).unwrap();
        let workspace = tempfile::Builder::new()
            .prefix("devlens-hooks-test-")
            .tempdir_in(&base)
            .unwrap();
        let hooks = prepare_isolated_hooks_dir(workspace.path()).unwrap();
        assert!(hooks.is_dir());
        assert!(hooks.starts_with(workspace.path()));
        assert_ne!(hooks, std::path::Path::new("/dev/null"));
        assert_eq!(std::fs::read_dir(&hooks).unwrap().count(), 0);
    }

    #[test]
    fn startup_root_and_web_dist_validation() {
        let base = std::env::var_os("DEVLENS_TEST_TEMP")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/devlens-test-tmp")
            });
        std::fs::create_dir_all(&base).unwrap();
        let ws = tempfile::Builder::new()
            .prefix("devlens-startup-test-")
            .tempdir_in(&base)
            .unwrap();

        assert!(resolve_devlens_root(None).unwrap().is_none());
        assert!(resolve_devlens_root(Some(std::ffi::OsStr::new(""))).is_err());
        assert!(resolve_devlens_root(Some(ws.path().join("missing").as_os_str())).is_err());
        assert!(resolve_devlens_root(Some(ws.path().as_os_str()))
            .unwrap()
            .is_some());

        let empty_cwd = ws.path().join("other-cwd");
        std::fs::create_dir_all(&empty_cwd).unwrap();
        let pkg_dir = ws.path().join("pkg");
        let bundled_web = pkg_dir.join("web");
        std::fs::create_dir_all(&bundled_web).unwrap();
        let fake_exe = pkg_dir.join("devlens-api.exe");

        // Missing index.html must fail clearly
        assert!(resolve_web_dist(None, &empty_cwd, Some(&fake_exe)).is_err());
        assert!(resolve_web_dist(Some(bundled_web.as_os_str()), &empty_cwd, None).is_err());

        // Creating index.html allows discovery from exe_dir/web even from another CWD
        std::fs::write(bundled_web.join("index.html"), "<!doctype html>").unwrap();
        let found = resolve_web_dist(None, &empty_cwd, Some(&fake_exe)).unwrap();
        assert_eq!(found, bundled_web.canonicalize().unwrap());
    }
}
