mod git;

use axum::{
    extract::{DefaultBodyLimit, State},
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use devlens_core::{analyze, impact, Report};
use serde::{Deserialize, Serialize};
use std::{
    path::PathBuf,
    sync::{Arc, OnceLock},
    time::Duration,
};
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
    if let Some(fetch_site) = headers.get("sec-fetch-site") {
        let val = fetch_site.to_str().unwrap_or("");
        if !matches!(val, "same-origin" | "none") {
            return Err(error(StatusCode::FORBIDDEN, "Invalid Sec-Fetch-Site"));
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

static GITHUB_URL_RE: OnceLock<regex::Regex> = OnceLock::new();

/// Validate and canonicalize public GitHub HTTPS repository URLs (with or without `.git`).
fn parse_github_url(s: &str) -> Option<String> {
    let trimmed = s.trim();
    if trimmed.is_empty()
        || trimmed.contains('\\')
        || trimmed.contains('%')
        || trimmed.contains('@')
        || trimmed.contains("..")
    {
        return None;
    }
    let re = GITHUB_URL_RE.get_or_init(|| {
        regex::Regex::new(
            r"^https://github\.com/([A-Za-z0-9][A-Za-z0-9._-]{0,99})/([A-Za-z0-9][A-Za-z0-9._-]{0,99})/?$",
        )
        .expect("constant regex")
    });
    let caps = re.captures(trimmed)?;
    let owner = caps.get(1)?.as_str();
    let raw_repo = caps.get(2)?.as_str();
    let repo = raw_repo.strip_suffix(".git").unwrap_or(raw_repo);
    if repo.is_empty()
        || repo.starts_with('-')
        || owner.starts_with('-')
        || owner == "."
        || repo == "."
    {
        return None;
    }
    Some(format!("https://github.com/{owner}/{repo}.git"))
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

    let proc_group = git::ManagedProcessGroup::new().map_err(|e| {
        eprintln!("[DevLens] Process group init failed: {e}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Cannot initialize subprocess isolation",
        )
    })?;
    proc_group.prepare_tokio_command(&mut cmd);
    eprintln!("[DevLens] Starting shallow clone (timeout: {seconds}s)");
    let started = std::time::Instant::now();
    let mut child = cmd.spawn().map_err(|e| {
        eprintln!("[DevLens] Git spawn failed: {e}");
        error(
            StatusCode::BAD_GATEWAY,
            "Cannot start Git; check that Git is installed and on PATH",
        )
    })?;
    if let Err(e) = proc_group.assign_tokio_child(&child) {
        eprintln!("[DevLens] Process group assignment warning: {e}");
    }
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
    if !matches!(&status, Ok(Ok(s)) if s.success()) {
        // Terminate the entire Git process tree (including git-remote-https.exe) before cleanup.
        proc_group.terminate();
        let _ = child.kill().await;
        let _ = child.wait().await;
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
    let total_t0 = std::time::Instant::now();
    let mut clone_ms = 0u64;
    let mut ext_stats = git::ExtractionStats::default();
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
            let canonical_url = parse_github_url(&req.source).ok_or_else(|| {
                error(
                    StatusCode::BAD_REQUEST,
                    "Use a public HTTPS github.com owner/repository URL",
                )
            })?;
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
            let clone_t0 = std::time::Instant::now();
            // No checkout: extract tracked regular blobs ourselves from Git's object database.
            clone_repository(&canonical_url, &path, temp.path()).await?;
            clone_ms = clone_t0.elapsed().as_millis() as u64;

            let treepath = temp.path().join("source");
            let repo = path.clone();
            let dest = treepath.clone();
            let deadline = Duration::from_secs(parse_clone_timeout(
                std::env::var("DEVLENS_CLONE_TIMEOUT_SECS").ok().as_deref(),
            ));
            let (temp, result) = tokio::task::spawn_blocking(move || {
                let r = git::extract_with_stats(&repo, &dest, deadline);
                (temp, r)
            })
            .await
            .map_err(|_| {
                error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Extraction worker failed",
                )
            })?;
            ext_stats = result.map_err(|e| {
                eprintln!("[DevLens] Extraction failed: {e}");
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
    eprintln!(
        "[DevLens] Analysis complete: clone={}ms enum={}ms extract={}ms (git_procs={}, files={}, bytes={}) core={}ms total={}ms",
        clone_ms,
        ext_stats.enumerate_ms,
        ext_stats.extract_ms,
        ext_stats.git_subprocesses,
        ext_stats.extracted_files,
        ext_stats.total_bytes,
        report.timings.total_ms,
        total_t0.elapsed().as_millis()
    );
    Ok(Json(report))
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

fn build_router(app: App, web: &std::path::Path) -> Router {
    Router::new()
        .route("/api/health", get(health))
        .route("/api/analyze", post(scan))
        .route("/api/impact", post(impact_route))
        .layer(DefaultBodyLimit::max(2 * 1024 * 1024))
        .fallback_service(ServeDir::new(web))
        .with_state(app)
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
    let router = build_router(app, &web);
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
        assert_eq!(
            parse_github_url("https://github.com/owner/repo").as_deref(),
            Some("https://github.com/owner/repo.git")
        );
        assert_eq!(
            parse_github_url("https://github.com/owner/repo.git/").as_deref(),
            Some("https://github.com/owner/repo.git")
        );
        for bad in [
            "http://github.com/a/b",
            "https://github.com.evil.test/a/b",
            "https://github.com:443/a/b",
            "https://user:pass@github.com/a/b",
            "https://github.com/a/b?x=1",
            "https://github.com/a/b#frag",
            "https://github.com/a/../b",
            "https://github.com/a/%2e%2e/b",
            "https://github.com/-bad/repo",
            "https://github.com/owner/-bad",
            "https://github.com/owner/repo\\evil",
            "https://github.com/owner/.git",
        ] {
            assert!(
                parse_github_url(bad).is_none(),
                "Expected URL to be rejected: {bad}"
            );
        }
    }

    fn test_workspace_dir(prefix: &str) -> tempfile::TempDir {
        let base = std::env::var_os("DEVLENS_TEST_TEMP")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/devlens-test-tmp")
            });
        std::fs::create_dir_all(&base).unwrap();
        tempfile::Builder::new()
            .prefix(prefix)
            .tempdir_in(&base)
            .unwrap()
    }

    #[test]
    fn batch_extraction_protocol_and_limits() {
        use std::io::Cursor;
        let ws = test_workspace_dir("devlens-batch-test-");
        let oid = "0123456789abcdef0123456789abcdef01234567".to_owned();
        let entries = vec![(oid.clone(), PathBuf::from("src/lib.rs"))];

        // 1. Valid response (including non-UTF8 binary-safe bytes)
        let payload = b"fn a() {}\n\xff\xfe";
        let mut resp = format!("{oid} blob {}\n", payload.len()).into_bytes();
        resp.extend_from_slice(payload);
        resp.push(b'\n');
        let mut out_reqs = Vec::new();
        let (count, bytes) = git::extract_from_batch_streams(
            &entries,
            ws.path(),
            &mut out_reqs,
            &mut Cursor::new(resp),
            std::time::Instant::now(),
            Duration::from_secs(10),
        )
        .unwrap();
        assert_eq!(count, 1);
        assert_eq!(bytes, payload.len() as u64);
        assert_eq!(
            std::fs::read(ws.path().join("src/lib.rs")).unwrap(),
            payload
        );

        // 2. Missing object
        let err = git::extract_from_batch_streams(
            &entries,
            ws.path(),
            &mut Vec::new(),
            &mut Cursor::new(format!("{oid} missing\n").into_bytes()),
            std::time::Instant::now(),
            Duration::from_secs(10),
        )
        .unwrap_err();
        assert!(err.to_string().contains("Missing Git object"));

        // 3. Oversized object rejected before allocation
        let err = git::extract_from_batch_streams(
            &entries,
            ws.path(),
            &mut Vec::new(),
            &mut Cursor::new(format!("{oid} blob {}\n", git::MAX_FILE_BYTES + 1).into_bytes()),
            std::time::Instant::now(),
            Duration::from_secs(10),
        )
        .unwrap_err();
        assert!(err.to_string().contains("per-file limit"));

        // 4. Malformed header & truncated payload
        assert!(git::extract_from_batch_streams(
            &entries,
            ws.path(),
            &mut Vec::new(),
            &mut Cursor::new(b"not-a-valid-header\n".to_vec()),
            std::time::Instant::now(),
            Duration::from_secs(10),
        )
        .is_err());

        assert!(git::extract_from_batch_streams(
            &entries,
            ws.path(),
            &mut Vec::new(),
            &mut Cursor::new(format!("{oid} blob 100\nabc").into_bytes()),
            std::time::Instant::now(),
            Duration::from_secs(10),
        )
        .is_err());

        // 5. Expired extraction deadline
        assert!(git::extract_from_batch_streams(
            &entries,
            ws.path(),
            &mut Vec::new(),
            &mut Cursor::new(Vec::<u8>::new()),
            std::time::Instant::now() - Duration::from_secs(5),
            Duration::from_secs(1),
        )
        .is_err());
    }

    #[test]
    fn batch_extraction_against_real_git_repo() {
        let ws = test_workspace_dir("devlens-git-real-");
        let repo = ws.path().join("repo");
        let dest = ws.path().join("extracted");
        std::fs::create_dir_all(repo.join("src")).unwrap();
        std::fs::write(repo.join("src/main.rs"), "fn main() {}\n").unwrap();
        std::fs::write(repo.join("package.json"), "{}\n").unwrap();
        std::fs::write(repo.join("ignored.bin"), [0u8, 1, 2, 3]).unwrap();

        for args in [
            vec!["init", "-b", "main"],
            vec!["config", "user.name", "test"],
            vec!["config", "user.email", "test@local"],
            vec!["add", "-A"],
            vec!["commit", "-m", "init"],
        ] {
            let st = std::process::Command::new("git")
                .arg("-C")
                .arg(&repo)
                .args(&args)
                .status()
                .unwrap();
            assert!(st.success());
        }

        let stats = git::extract_with_stats(&repo, &dest, Duration::from_secs(30)).unwrap();
        assert_eq!(stats.git_subprocesses, 2);
        assert_eq!(stats.extracted_files, 2);
        assert!(dest.join("src/main.rs").is_file());
        assert!(dest.join("package.json").is_file());
        assert!(!dest.join("ignored.bin").exists());
    }

    #[test]
    fn process_group_terminates_child_tree() {
        let group = git::ManagedProcessGroup::new().unwrap();
        #[cfg(windows)]
        let mut cmd = {
            let mut c = std::process::Command::new("cmd");
            c.args(["/C", "ping -n 30 127.0.0.1 > nul"]);
            c
        };
        #[cfg(unix)]
        let mut cmd = {
            let mut c = std::process::Command::new("sh");
            c.args(["-c", "sleep 30"]);
            c
        };
        let mut child = group.spawn_std(&mut cmd).unwrap();
        group.terminate();
        let status = child.wait().unwrap();
        assert!(!status.success());
    }

    #[tokio::test]
    async fn tokio_process_group_terminates_tree_on_timeout() {
        let group = git::ManagedProcessGroup::new().unwrap();
        #[cfg(windows)]
        let mut cmd = {
            let mut c = tokio::process::Command::new("cmd");
            c.args(["/C", "ping -n 30 127.0.0.1 > nul"]);
            c
        };
        #[cfg(unix)]
        let mut cmd = {
            let mut c = tokio::process::Command::new("sh");
            c.args(["-c", "sleep 30 & wait"]);
            c
        };
        group.prepare_tokio_command(&mut cmd);
        let mut child = cmd.spawn().unwrap();
        group.assign_tokio_child(&child).unwrap();
        let timed = tokio::time::timeout(Duration::from_millis(100), child.wait()).await;
        assert!(timed.is_err());
        group.terminate();
        let _ = child.kill().await;
        let status = child.wait().await.unwrap();
        assert!(!status.success());
    }

    #[tokio::test]
    async fn api_authorization_and_security_controls() {
        use axum::body::Body;
        use axum::http::Request as HttpRequest;
        use tower::ServiceExt;

        let ws = test_workspace_dir("devlens-api-http-");
        let web = ws.path().join("web");
        let allowed_root = ws.path().join("projects");
        std::fs::create_dir_all(&web).unwrap();
        std::fs::create_dir_all(allowed_root.join("sample")).unwrap();
        std::fs::write(web.join("index.html"), "<!doctype html>").unwrap();
        std::fs::write(allowed_root.join("sample/a.py"), "x = 1\n").unwrap();

        let app = App {
            root: Some(allowed_root.canonicalize().unwrap()),
            slots: Arc::new(Semaphore::new(1)),
        };
        let router = build_router(app, &web);

        // 1. /api/health succeeds
        let res = router
            .clone()
            .oneshot(
                HttpRequest::builder()
                    .uri("/api/health")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);

        // 2. Missing X-DevLens-Client -> 403
        let res = router
            .clone()
            .oneshot(
                HttpRequest::builder()
                    .method("POST")
                    .uri("/api/analyze")
                    .header("host", "127.0.0.1:7878")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"kind":"local","source":"sample"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::FORBIDDEN);

        // 3. Invalid Host (DNS rebinding) -> 403
        let res = router
            .clone()
            .oneshot(
                HttpRequest::builder()
                    .method("POST")
                    .uri("/api/analyze")
                    .header("host", "evil.local:7878")
                    .header("x-devlens-client", "local")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"kind":"local","source":"sample"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::FORBIDDEN);

        // 4. Cross-site Sec-Fetch-Site -> 403
        let res = router
            .clone()
            .oneshot(
                HttpRequest::builder()
                    .method("POST")
                    .uri("/api/analyze")
                    .header("host", "127.0.0.1:7878")
                    .header("sec-fetch-site", "cross-site")
                    .header("x-devlens-client", "local")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"kind":"local","source":"sample"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::FORBIDDEN);

        // 5. Path traversal outside DEVLENS_ROOT -> 403
        let res = router
            .clone()
            .oneshot(
                HttpRequest::builder()
                    .method("POST")
                    .uri("/api/analyze")
                    .header("host", "127.0.0.1:7878")
                    .header("x-devlens-client", "local")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"kind":"local","source":"../web"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::FORBIDDEN);

        // 6. Valid local request -> 200
        let res = router
            .oneshot(
                HttpRequest::builder()
                    .method("POST")
                    .uri("/api/analyze")
                    .header("host", "127.0.0.1:7878")
                    .header("origin", "http://127.0.0.1:7878")
                    .header("sec-fetch-site", "same-origin")
                    .header("x-devlens-client", "local")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"kind":"local","source":"sample"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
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
