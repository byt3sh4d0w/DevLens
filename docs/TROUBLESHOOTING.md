# DevLens Troubleshooting Guide

Run `.\scripts\doctor.ps1` (Windows) or `./scripts/doctor.sh` (Linux/macOS) first for read-only diagnostics.

---

### 1. `STATUS_DLL_INIT_FAILED` (`0xc0000142`) when building Tree-sitter on Windows
**Symptom:** Cargo fails running `build_script_build.exe` inside `DevLens\target\debug\build\tree-sitter\...` with exit code `0xc0000142`.
**Cause:** Restricted directory ACLs or security policies blocking newly linked executables under the project folder (e.g. `Music` or sandboxed folders).
**Fix (without weakening permissions):** Point `CARGO_TARGET_DIR` to a writable directory outside the restricted path:
```powershell
$env:CARGO_TARGET_DIR = "$env:LOCALAPPDATA\devlens-target"
cargo +stable-x86_64-pc-windows-gnu test --workspace
```

---

### 2. `PermissionDenied` / OS Error 5 in `tests::graph_and_parser` or Temporary Workspaces
**Symptom:** `Os { code: 5, kind: PermissionDenied, message: "Access is denied." }` when creating temp directories.
**Fix:**
- For **tests**, set `DEVLENS_TEST_TEMP` to a writable directory (DevLens `v0.2.11+` also automatically falls back to `target/devlens-test-tmp`).
- For **GitHub cloning at runtime**, set `DEVLENS_TEMP` to a writable folder:
  ```powershell
  $env:DEVLENS_TEMP = "$PWD\.devlens-workspaces"
  ```

---

### 3. Missing `gcc` / C Compiler Error (`cc` crate failure)
**Symptom:** `error: linker 'gcc' not found` or Tree-sitter fails to compile C files.
**Fix (Windows GNU):** Install MSYS2 (`mingw-w64-ucrt-x86_64-gcc`) and add `C:\msys64\ucrt64\bin` to `PATH`.
**Fix (Linux):** `sudo apt-get install build-essential`. **Fix (macOS):** `xcode-select --install`.

---

### 4. Incorrect Rust Toolchain (MSVC vs. GNU)
**Symptom:** Linker errors (`link.exe` not found) when running `cargo run` on a Windows system with only MinGW `gcc` installed.
**Fix:** Use the GNU toolchain explicitly:
```powershell
rustup toolchain install stable-x86_64-pc-windows-gnu
cargo +stable-x86_64-pc-windows-gnu check --workspace --locked
```

---

### 5. Missing or Outdated Node.js
**Symptom:** `vite` or `npm ci` fails with syntax/engine errors.
**Fix:** Install Node.js `20.19.0+` or `22.12.0+` (https://nodejs.org/). Verify with `node --version`.

---

### 6. `npm ci` / `npm install` Failures
**Symptom:** `EINTEGRITY`, `ENOTFOUND`, or locked file errors in `apps/web/node_modules`.
**Fix:**
- Ensure no running dev server holds locks on `node_modules`.
- Always use `npm --prefix apps/web ci` (not `npm audit fix --force`).
- Check network/proxy settings if `registry.npmjs.org` cannot be reached.

---

### 7. Missing Frontend Build (`apps/web/dist/index.html`)
**Symptom:** `devlens-api` exits with `Frontend bundle not found (missing apps/web/dist/index.html)`.
**Fix:** Build the frontend before starting the backend:
```powershell
npm --prefix apps/web ci
npm --prefix apps/web run build
```

---

### 8. Port `7878` Already Occupied (`AddrInUse`)
**Symptom:** `Port 127.0.0.1:7878 is already in use.`
**Fix:** Find and stop the existing DevLens process (do not blindly kill unrelated processes):
```powershell
Get-NetTCPConnection -LocalPort 7878 -State Listen | Select-Object OwningProcess
```

---

### 9. Invalid `DEVLENS_ROOT`
**Symptom:** `Invalid DEVLENS_ROOT (...): ...` on startup.
**Fix:** Ensure `DEVLENS_ROOT` points to an existing directory (and never to `C:\` or `/`), or unset it if you only need public GitHub analysis.

---

### 10. Git Clone Timeouts
**Symptom:** `Clone timed out after 600s.`
**Fix:** Increase `DEVLENS_CLONE_TIMEOUT_SECS` (valid range `30`–`3600`), or clone the repository locally and analyze it via `DEVLENS_ROOT`.
