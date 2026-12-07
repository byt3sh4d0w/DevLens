//! Bounded Git subprocess-tree management (Windows Job Objects / Unix process groups)
//! and persistent `git cat-file --batch` blob extraction.

use anyhow::{anyhow, bail, Result};
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    path::{Component, Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

pub const MAX_EXTRACTED_FILES: usize = 5000;
pub const MAX_FILE_BYTES: usize = 1_048_576;
pub const MAX_TOTAL_BYTES: u64 = 64 * 1024 * 1024;
const MAX_LS_TREE_ENTRIES: usize = 100_000;
const MAX_HEADER_LINE_BYTES: usize = 512;

#[derive(Debug, Clone, Default)]
pub struct ExtractionStats {
    pub enumerate_ms: u64,
    pub extract_ms: u64,
    pub git_subprocesses: usize,
    pub extracted_files: usize,
    pub total_bytes: u64,
}

/// Cross-platform guard owning a subprocess tree (Job Object on Windows, process group on Unix).
/// Dropping the guard terminates any surviving processes in the tree without affecting unrelated processes.
#[cfg(windows)]
pub struct ManagedProcessGroup {
    job: windows_sys::Win32::Foundation::HANDLE,
}

#[cfg(windows)]
unsafe impl Send for ManagedProcessGroup {}
#[cfg(windows)]
unsafe impl Sync for ManagedProcessGroup {}

#[cfg(windows)]
impl ManagedProcessGroup {
    pub fn new() -> Result<Self> {
        use windows_sys::Win32::System::JobObjects::{
            CreateJobObjectW, JobObjectExtendedLimitInformation, SetInformationJobObject,
            JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        };
        let job = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
        if job.is_null() {
            return Err(anyhow!(
                "CreateJobObjectW failed: {}",
                std::io::Error::last_os_error()
            ));
        }
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let ok = unsafe {
            SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                (&raw const info).cast(),
                std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            )
        };
        if ok == 0 {
            let err = std::io::Error::last_os_error();
            unsafe { windows_sys::Win32::Foundation::CloseHandle(job) };
            return Err(anyhow!("SetInformationJobObject failed: {err}"));
        }
        Ok(Self { job })
    }

    /// Spawn a std `Command` suspended, assign it to this Job Object, then resume its main thread.
    pub fn spawn_std(&self, cmd: &mut Command) -> Result<Child> {
        use std::os::windows::{io::AsRawHandle, process::CommandExt};
        use windows_sys::Win32::{
            Foundation::CloseHandle,
            System::{
                Diagnostics::ToolHelp::{
                    CreateToolhelp32Snapshot, Thread32First, Thread32Next, TH32CS_SNAPTHREAD,
                    THREADENTRY32,
                },
                JobObjects::AssignProcessToJobObject,
                Threading::{OpenThread, ResumeThread, CREATE_SUSPENDED, THREAD_SUSPEND_RESUME},
            },
        };

        cmd.creation_flags(CREATE_SUSPENDED);
        let mut child = cmd.spawn()?;
        let pid = child.id();
        let proc_handle = child.as_raw_handle() as windows_sys::Win32::Foundation::HANDLE;

        let assigned = unsafe { AssignProcessToJobObject(self.job, proc_handle) };
        if assigned == 0 {
            let err = std::io::Error::last_os_error();
            let _ = child.kill();
            let _ = child.wait();
            return Err(anyhow!("AssignProcessToJobObject failed: {err}"));
        }

        // Resume all threads belonging to the newly spawned suspended process.
        let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) };
        if snap == windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE {
            let err = std::io::Error::last_os_error();
            let _ = child.kill();
            let _ = child.wait();
            return Err(anyhow!("CreateToolhelp32Snapshot failed: {err}"));
        }
        let mut te: THREADENTRY32 = unsafe { std::mem::zeroed() };
        te.dwSize = std::mem::size_of::<THREADENTRY32>() as u32;
        let mut resumed = false;
        if unsafe { Thread32First(snap, &raw mut te) } != 0 {
            loop {
                if te.th32OwnerProcessID == pid {
                    let th = unsafe { OpenThread(THREAD_SUSPEND_RESUME, 0, te.th32ThreadID) };
                    if !th.is_null() {
                        unsafe {
                            ResumeThread(th);
                            CloseHandle(th);
                        }
                        resumed = true;
                    }
                }
                if unsafe { Thread32Next(snap, &raw mut te) } == 0 {
                    break;
                }
            }
        }
        unsafe { CloseHandle(snap) };
        if !resumed {
            let _ = child.kill();
            let _ = child.wait();
            return Err(anyhow!("Failed to resume suspended child process"));
        }
        Ok(child)
    }

    /// Configure a tokio `Command` before spawn so it is isolated in its own process tree.
    pub fn prepare_tokio_command(&self, cmd: &mut tokio::process::Command) {
        cmd.kill_on_drop(true);
    }

    /// Spawn a tokio `Command` inside this Job Object (post-spawn assignment + kill_on_drop).
    pub fn assign_tokio_child(&self, child: &tokio::process::Child) -> Result<()> {
        use windows_sys::Win32::System::JobObjects::AssignProcessToJobObject;
        if let Some(raw) = child.raw_handle() {
            let ok = unsafe {
                AssignProcessToJobObject(self.job, raw as windows_sys::Win32::Foundation::HANDLE)
            };
            if ok == 0 {
                return Err(anyhow!(
                    "AssignProcessToJobObject failed: {}",
                    std::io::Error::last_os_error()
                ));
            }
        }
        Ok(())
    }

    pub fn terminate(&self) {
        unsafe {
            windows_sys::Win32::System::JobObjects::TerminateJobObject(self.job, 1);
        }
    }
}

#[cfg(windows)]
impl Drop for ManagedProcessGroup {
    fn drop(&mut self) {
        self.terminate();
        unsafe {
            windows_sys::Win32::Foundation::CloseHandle(self.job);
        }
    }
}

#[cfg(unix)]
pub struct ManagedProcessGroup {
    pgid: std::sync::Mutex<Option<i32>>,
}

#[cfg(unix)]
unsafe extern "C" {
    fn kill(pid: i32, sig: i32) -> i32;
}

#[cfg(unix)]
impl ManagedProcessGroup {
    pub fn new() -> Result<Self> {
        Ok(Self {
            pgid: std::sync::Mutex::new(None),
        })
    }

    pub fn spawn_std(&self, cmd: &mut Command) -> Result<Child> {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
        let child = cmd.spawn()?;
        if let Ok(mut guard) = self.pgid.lock() {
            *guard = Some(child.id() as i32);
        }
        Ok(child)
    }

    /// Configure a tokio `Command` before spawn so it becomes its own process-group leader.
    pub fn prepare_tokio_command(&self, cmd: &mut tokio::process::Command) {
        cmd.kill_on_drop(true);
        cmd.process_group(0);
    }

    pub fn assign_tokio_child(&self, child: &tokio::process::Child) -> Result<()> {
        if let Some(pid) = child.id() {
            if let Ok(mut guard) = self.pgid.lock() {
                *guard = Some(pid as i32);
            }
        }
        Ok(())
    }

    pub fn terminate(&self) {
        if let Ok(guard) = self.pgid.lock() {
            if let Some(pgid) = *guard {
                unsafe {
                    kill(-pgid, 9);
                }
            }
        }
    }
}

#[cfg(unix)]
impl Drop for ManagedProcessGroup {
    fn drop(&mut self) {
        self.terminate();
    }
}

pub fn is_allowed_repo_path(name: &str) -> bool {
    let relative = Path::new(name);
    if name.contains('\\')
        || name.contains(':')
        || relative
            .components()
            .any(|c| !matches!(c, Component::Normal(_)))
        || name.split('/').any(|p| {
            (p.starts_with('.') && p != ".gitignore")
                || matches!(p, "node_modules" | "target" | "vendor" | "dist")
        })
    {
        return false;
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
        return false;
    }
    !name.split('/').any(|p| {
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
    })
}

fn read_line_bounded<R: BufRead>(reader: &mut R) -> Result<String> {
    let mut line = Vec::new();
    let n = reader
        .take(MAX_HEADER_LINE_BYTES as u64)
        .read_until(b'\n', &mut line)?;
    if n == 0 {
        bail!("Unexpected EOF reading Git batch header");
    }
    if line.len() >= MAX_HEADER_LINE_BYTES && !line.ends_with(b"\n") {
        bail!("Git batch header exceeded maximum length");
    }
    while matches!(line.last(), Some(b'\n' | b'\r')) {
        line.pop();
    }
    String::from_utf8(line).map_err(|_| anyhow!("Non-UTF8 Git batch header"))
}

/// Stream object IDs to `git cat-file --batch` and write validated blob bytes to `dest`.
pub fn extract_from_batch_streams<W: Write, R: BufRead>(
    entries: &[(String, PathBuf)],
    dest: &Path,
    writer: &mut W,
    reader: &mut R,
    started: Instant,
    deadline: Duration,
) -> Result<(usize, u64)> {
    let mut total_bytes = 0u64;
    let mut extracted = 0usize;

    for (oid, rel_path) in entries {
        if started.elapsed() > deadline {
            bail!("Git extraction timed out after {}s", deadline.as_secs());
        }
        if oid.is_empty() || !oid.chars().all(|c| c.is_ascii_hexdigit()) {
            bail!("Invalid Git object identifier");
        }
        writeln!(writer, "{oid}")?;
        writer.flush()?;

        let header = read_line_bounded(reader)?;
        let mut parts = header.split_whitespace();
        let resp_oid = parts
            .next()
            .ok_or_else(|| anyhow!("Malformed Git batch header"))?;
        if resp_oid != oid {
            bail!("Git batch OID mismatch");
        }
        let kind = parts
            .next()
            .ok_or_else(|| anyhow!("Malformed Git batch header (missing type)"))?;
        if kind == "missing" {
            bail!("Missing Git object: {oid}");
        }
        if kind != "blob" {
            bail!("Unsupported Git object type `{kind}` for {oid}");
        }
        let size_str = parts
            .next()
            .ok_or_else(|| anyhow!("Malformed Git batch header (missing size)"))?;
        if parts.next().is_some() {
            bail!("Unexpected trailing tokens in Git batch header");
        }
        let size: usize = size_str
            .parse()
            .map_err(|_| anyhow!("Invalid Git object size: {size_str}"))?;
        if size > MAX_FILE_BYTES {
            bail!("Git blob exceeds per-file limit ({size} > {MAX_FILE_BYTES})");
        }
        let next_total = total_bytes
            .checked_add(size as u64)
            .ok_or_else(|| anyhow!("Size overflow"))?;
        if next_total > MAX_TOTAL_BYTES {
            bail!("Aggregate extracted source size limit exceeded");
        }

        let mut buf = vec![0u8; size];
        reader
            .read_exact(&mut buf)
            .map_err(|e| anyhow!("Truncated Git blob payload for {oid}: {e}"))?;
        let mut lf = [0u8; 1];
        reader
            .read_exact(&mut lf)
            .map_err(|e| anyhow!("Missing trailing newline after Git blob {oid}: {e}"))?;
        if lf[0] != b'\n' {
            bail!("Malformed framing after Git blob {oid}");
        }

        total_bytes = next_total;
        extracted += 1;
        let out = dest.join(rel_path);
        if let Some(parent) = out.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(out, &buf)?;
    }

    Ok((extracted, total_bytes))
}

/// Extract tracked regular blobs using a single `git ls-tree` and a single `git cat-file --batch`.
pub fn extract_with_stats(repo: &Path, dest: &Path, deadline: Duration) -> Result<ExtractionStats> {
    let started = Instant::now();
    fs::create_dir_all(dest)?;

    let enum_start = Instant::now();
    let tree_group = ManagedProcessGroup::new()?;
    let mut tree_cmd = Command::new("git");
    tree_cmd
        .arg("-C")
        .arg(repo)
        .args(["ls-tree", "-r", "-z", "HEAD"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut tree = tree_group.spawn_std(&mut tree_cmd)?;

    let mut entries_list: Vec<(String, PathBuf)> = Vec::new();
    let ls_result = (|| -> Result<()> {
        let stdout = tree
            .stdout
            .take()
            .ok_or_else(|| anyhow!("Missing ls-tree stdout"))?;
        let mut reader = BufReader::new(stdout);
        let mut count = 0usize;
        loop {
            if started.elapsed() > deadline {
                bail!("Git object enumeration timed out");
            }
            let mut raw = Vec::new();
            let n = reader.by_ref().take(16385).read_until(0, &mut raw)?;
            if n == 0 {
                break;
            }
            count += 1;
            if n > 16384 || raw.last() != Some(&0) || count > MAX_LS_TREE_ENTRIES {
                bail!("Tree limit");
            }
            raw.pop();
            let Ok(entry) = String::from_utf8(raw) else {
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
            if !is_allowed_repo_path(name) {
                continue;
            }
            if !fields[2].chars().all(|c| c.is_ascii_hexdigit()) {
                continue;
            }
            if entries_list.len() >= MAX_EXTRACTED_FILES {
                bail!("File limit");
            }
            entries_list.push((fields[2].to_owned(), PathBuf::from(name)));
        }
        Ok(())
    })();

    if ls_result.is_err() {
        tree_group.terminate();
    }
    let tree_status = tree.wait()?;
    ls_result?;
    if !tree_status.success() {
        bail!("Tree command failed");
    }
    let enumerate_ms = enum_start.elapsed().as_millis() as u64;

    if entries_list.is_empty() {
        return Ok(ExtractionStats {
            enumerate_ms,
            extract_ms: 0,
            git_subprocesses: 1,
            extracted_files: 0,
            total_bytes: 0,
        });
    }

    let extract_start = Instant::now();
    let batch_group = ManagedProcessGroup::new()?;
    let mut batch_cmd = Command::new("git");
    batch_cmd
        .arg("-C")
        .arg(repo)
        .args(["cat-file", "--batch"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut batch = batch_group.spawn_std(&mut batch_cmd)?;

    let batch_result = (|| -> Result<(usize, u64)> {
        let mut stdin = batch
            .stdin
            .take()
            .ok_or_else(|| anyhow!("Missing batch stdin"))?;
        let stdout = batch
            .stdout
            .take()
            .ok_or_else(|| anyhow!("Missing batch stdout"))?;
        let mut reader = BufReader::new(stdout);
        let res = extract_from_batch_streams(
            &entries_list,
            dest,
            &mut stdin,
            &mut reader,
            started,
            deadline,
        );
        drop(stdin);
        res
    })();

    if batch_result.is_err() {
        batch_group.terminate();
    }
    let batch_status = batch.wait()?;
    let (extracted_files, total_bytes) = batch_result?;
    if !batch_status.success() {
        bail!("Git batch extraction failed");
    }
    let extract_ms = extract_start.elapsed().as_millis() as u64;

    Ok(ExtractionStats {
        enumerate_ms,
        extract_ms,
        git_subprocesses: 2,
        extracted_files,
        total_bytes,
    })
}
