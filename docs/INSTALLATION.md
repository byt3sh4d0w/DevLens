# DevLens Installation Guide

## 1. Prerequisites

| Tool | Required Version | Official Link | Notes |
|---|---|---|---|
| **Git** | Any modern 2.x | https://git-scm.com/downloads | Required for cloning and public GitHub analysis |
| **Rust & Cargo** | Stable (`1.80+`, verified on `1.100.1`) | https://rustup.rs/ | Plus a C compiler for Tree-sitter native grammars |
| **Node.js & npm** | `20.19.0+` or `22.12.0+` (verified on `v26.13.1`) | https://nodejs.org/ | Used to build the React/TypeScript frontend |

### Windows (GNU Toolchain — Verified)
1. Install **Rustup** and add the GNU toolchain:
   ```powershell
   rustup toolchain install stable-x86_64-pc-windows-gnu
   ```
2. Install **MSYS2** (https://www.msys2.org/) and the UCRT64 `gcc` toolchain (`pacman -S mingw-w64-ucrt-x86_64-gcc`), then ensure `C:\msys64\ucrt64\bin` is on `PATH`.

### Windows (MSVC Alternative — Unverified Locally)
If you prefer `stable-x86_64-pc-windows-msvc`, install **Visual Studio Build Tools** with the **Desktop development with C++** workload (https://visualstudio.microsoft.com/visual-cpp-build-tools/). Note: Local verification in this repo was performed using `stable-x86_64-pc-windows-gnu`.

### Linux & macOS (CI-Configured; Not Locally Verified)
- **Ubuntu / Debian:** `sudo apt-get update && sudo apt-get install -y build-essential pkg-config git`
- **macOS:** `xcode-select --install` (provides `clang` and `git`)
- Install Rust via `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh` and Node.js 22 LTS via https://nodejs.org/.

---

## 2. Clone & Quick Setup

```powershell
git clone https://github.com/byt3sh4d0w/DevLens.git
cd DevLens
```

### Using Helper Scripts (Recommended)

**Windows (PowerShell):**
```powershell
.\scripts\doctor.ps1    # Read-only environment check
.\scripts\setup.ps1     # npm ci + frontend build + cargo check --locked
.\scripts\start.ps1     # Starts http://127.0.0.1:7878
```

**Linux / macOS (Bash):**
```bash
./scripts/doctor.sh
./scripts/setup.sh
./scripts/start.sh
```

---

## 3. Manual Build & Run

```powershell
# 1. Install exact frontend dependencies and build production bundle
npm --prefix apps/web ci
npm --prefix apps/web run build

# 2. Run backend in debug mode (or add --release for optimized build)
cargo +stable-x86_64-pc-windows-gnu run --locked -p devlens-api
# Release mode:
cargo +stable-x86_64-pc-windows-gnu run --locked --release -p devlens-api
```

---

## 4. Environment Variables & Modes

| Variable | Default | Description |
|---|---|---|
| `DEVLENS_ROOT` | *unset* | Canonical directory allowed for **Local folder** analysis. Do not set to `C:\` or `/`. |
| `DEVLENS_TEMP` | `./.devlens-workspaces` | Writable directory for temporary GitHub clones. |
| `DEVLENS_CLONE_TIMEOUT_SECS` | `600` | Git clone timeout (`30`–`3600` seconds). |
| `DEVLENS_WEB_DIST` | Auto-detected (`apps/web/dist` or `<exe>/web`) | Override path to built frontend assets. |
| `CARGO_TARGET_DIR` | `./target` | Override Cargo build output directory (useful on restricted Windows folders). |

- **Local analysis:** Set `DEVLENS_ROOT` (e.g. `.\scripts\start.ps1 -Root C:\Users\You\Projects`), select **Local folder**, and enter a relative subfolder name.
- **Public GitHub analysis:** Select **GitHub** and enter `https://github.com/owner/repo`.
- **Health check:** `GET http://127.0.0.1:7878/api/health` returns `{"status":"ok","version":"0.2.12"}`.
- **Shutdown:** Press `Ctrl+C` in the terminal running `devlens-api`.
