<div align="center">

# ◈ DevLens

**Rust-first local repository intelligence platform for exploring codebase structure, dependencies, architecture layers, change impact, and static review findings — without executing repository code.**

[![CI](https://github.com/byt3sh4d0w/DevLens/actions/workflows/ci.yml/badge.svg)](https://github.com/byt3sh4d0w/DevLens/actions/workflows/ci.yml) ![Version](https://img.shields.io/badge/version-v0.2.13-39cda3) ![Rust](https://img.shields.io/badge/rust-1.100.1%20GNU-e8b768) ![Frontend](https://img.shields.io/badge/frontend-React%2018%20%2B%20TS-67cbd8) ![Graph](https://img.shields.io/badge/graph-Cytoscape%20%2B%20Petgraph-a78bfa) ![License](https://img.shields.io/badge/license-MIT-2fd39a)

[Install](#installation) · [Usage](#usage-guide) · [Gallery](#visual-product-gallery) · [How It Works](#how-devlens-works) · [Accuracy](#static-analysis--accuracy) · [Security](#security-and-privacy) · [Tests](#testing-and-quality) · [Releases](https://github.com/byt3sh4d0w/DevLens/releases)

<img src="docs/assets/overview.png" alt="DevLens v0.2.12 Repository Overview showing 28 files, 37 resolved links, 8-category Analysis Coverage, and File Inspector" width="880">

</div>

> **Status & Scope.** DevLens `v0.2.13` is a **local-first development preview** verified on Windows (`x86_64-pc-windows-gnu`, Rust `1.100.1`, Node `v26.13.1`). It analyzes **Rust**, **Python**, **JavaScript**, and **TypeScript** repositories statically via Tree-sitter without running `build.rs`, `npm install`, or target code. Do not expose the local API to untrusted networks.

---

## About DevLens

DevLens helps engineers understand unfamiliar repositories quickly and safely. Point it at a **public GitHub HTTPS URL** (cloned shallowly with `--no-checkout` and zero hook execution) or a **local directory** under `DEVLENS_ROOT`, and it builds an interactive dependency & intelligence workspace in your browser.

### Core Strengths
- **Zero target-code execution:** Static AST parsing via Tree-sitter (`0.24`) and bounded manifest reading (`Cargo.toml`, `package.json`, `tsconfig.json`, `pyproject.toml`, `requirements*.txt`).
- **8-category import classification:** Distinguishes resolved internal files, workspace/path crates, declared external packages, standard-library modules, non-code assets, dynamic imports, ambiguous targets, and genuinely unresolved imports.
- **Interactive structural intelligence:** Module & file dependency graphs (`Smart`, `Focus`, `Full`, `Clean`), Architecture layer SVG map, proportional Treemap, Dependency Matrix, Quality branch-count table, and redacted Security review findings.
- **Loopback-only & browser-origin protected:** Binds strictly to `127.0.0.1:7878`, enforces `Host`/`Origin`/`X-DevLens-Client` checks, skips symlinks, and enforces canonical root boundaries.

---

## Features

<details open>
<summary><b>Interactive Graph & Workspace Modes</b></summary>

- **4 Connection Modes:**
  - `Smart` — Aggregated module-to-module overview with constituent file evidence.
  - `Focus` — Isolates incoming and outgoing relationships for the selected file or module.
  - `Full` — Displays all resolved file-level edges (up to 600 visible nodes).
  - `Clean` — Hides all arrows to inspect node clustering and structure.
- **Layouts & Navigation:** `Cluster`, `Aligned`, `Random` (reshuffleable force-directed), `Flow` (`breadthfirst`), and `Radial` (`circle`), plus centered Zoom (`+`/`−`), `Fit`, and `Isolated` node toggle.
- **Expanded Workspace:** Full-viewport graph with `Aligned` / `Random` controls, floating selection preview cards for files/modules/arrows, `More details →`, and `Esc` restore.
- **5 Built-in Color Themes:** `Aurora / emerald`, `Nebula / violet`, `Ocean / cyan`, `Ember / amber`, and `Obsidian / neutral`.

</details>

<details open>
<summary><b>Intelligence Views & Exports</b></summary>

- **Repository Overview:** Metric cards, language distribution bars, largest modules, and the **8-category Analysis Coverage** breakdown (`statements → expanded targets → unique edges`).
- **Architecture:** Condensation-graph layering (consumers above dependencies), cycle badges, interactive SVG arrow map, and file-level evidence drill-down.
- **Dependency Matrix:** Paginated module/file adjacency matrix (`16×16` blocks) with heat-map intensity, mutual-dependency markers (`↔`), and click-to-inspect evidence.
- **Treemap:** Proportional binary-partition treemap sized by `lines`, `files`, `branches`, `links`, or `reviews`, with module drill-down.
- **File Inspector:** Line/branch counts, transitive **Change Impact** (`O(V+E)` reverse BFS), incoming/outgoing links, AST symbols, and per-file **Import Evidence** (line, classification, confidence, reason).
- **Exports:** One-click client-side **JSON** and sanitized **Markdown** report downloads.

</details>

<details>
<summary><b>Static Analysis & Security Review (v0.2.12)</b></summary>

- **Rust:** Nested/grouped `use` trees, `as` aliases, `*` globs, `crate::`/`self::`/multi-level `super::`, inline `mod`, `#[path = "..."]`, `#[cfg(...)]`, workspace/path/renamed Cargo deps, `std`/`core`/`alloc`, duplicate-filename safety.
- **JavaScript / TypeScript:** AST `import`, `import type`, `export ... from` re-exports (ignoring ordinary `export const`), `require()`, dynamic `import()`, `tsconfig.json` (JSONC) `baseUrl`/`paths` wildcards, scoped npm packages, Node built-ins, asset imports.
- **Python:** `src/`-layout & package-root resolution, relative `.`/`..` submodules, aliases, local shadowing, `pyproject.toml`/`requirements*.txt`, Python 3 stdlib.
- **Context-Aware Security Findings:** Tags findings with AST/file context (`executable_code`, `comment`, `docstring`, `test_fixture`, `example_file`, `generated_file`) and confidence (`high`/`medium`/`low`), filters `eval`/`exec` to AST call expressions, and **always redacts** secret values.

</details>

---

## Visual Product Gallery

| | |
|---|---|
| <img src="docs/assets/overview.png" alt="DevLens Repository Overview with 8-category Analysis Coverage and Import Evidence" width="430"><br>**Repository Overview & Import Evidence** | <img src="docs/assets/graph.png" alt="DevLens Interactive Graph with circular file nodes, compound module groups, Explorer and File Inspector" width="430"><br>**Interactive Graph (`Files` + `Smart` mode)** |
| <img src="docs/assets/architecture.png" alt="DevLens Architecture view with dependency-derived layers and SVG arrow map" width="430"><br>**Architecture Layer Map** | <img src="docs/assets/treemap.png" alt="DevLens Proportional Treemap sized by source lines" width="430"><br>**Proportional Treemap** |
| <img src="docs/assets/matrix.png" alt="DevLens Dependency Matrix with module heat-map cells and evidence inspector" width="430"><br>**Dependency Matrix** | |

---

## How DevLens Works

```mermaid
flowchart TD
  A["User Input: Public GitHub HTTPS URL or Local Path"] --> B{"Source Kind?"}
  B -- "github" --> C["git clone --depth 1 --no-checkout<br/>Isolated empty-hooks dir, no redirects"]
  C --> D["git ls-tree + cat-file<br/>Extract tracked source & manifest blobs only"]
  B -- "local" --> E["Canonicalize under DEVLENS_ROOT<br/>Skip symlinks, enforce 5,000 files / 64 MiB limits"]
  D --> F["devlens-core::analyze()"]
  E --> F
  F --> G["Tree-sitter AST Extraction<br/>Rust / Python / JS / TS"]
  F --> H["Session-Cached Repo Metadata<br/>Cargo.toml, package.json, tsconfig.json, pyproject.toml"]
  G --> I["Language Resolvers & 8-Category Classifier<br/>ImportSummary + ImportEvidence + Edges"]
  H --> I
  G --> J["AST-Context Security Scanner<br/>Redacted secrets + eval/exec calls"]
  I --> K["Petgraph Kosaraju SCC (cycles)<br/>& Reverse BFS (change impact)"]
  K --> L["Axum JSON API -> React + Cytoscape Workspace"]
```

---

## Technology Stack

| Layer | Technology | Role |
|---|---|---|
| **Core Analysis** | Rust (`devlens-core`) | Bounded traversal, Tree-sitter parsing, manifest metadata, import classification, Petgraph SCC |
| **Parsers** | `tree-sitter` `0.24` + Rust/Python/JS/TS `0.23` | Native AST extraction without executing target code |
| **Backend API** | Axum `0.7` + Tokio `1` + Tower-HTTP `0.5` | Loopback server (`127.0.0.1:7878`), `Semaphore(1)` slot guard, static asset serving |
| **Frontend** | React `18.3` + TypeScript `5.6` + Vite `8.4` | Workspace UI, Overview, Explorer, Inspector, Quality, Security, Matrix, Treemap, Architecture |
| **Graph Engine** | Cytoscape `3.35` | Interactive module/file canvas, compound groups, multiple layouts |

---

## Installation

**Prerequisites:**
- **Git** (`2.x+`): https://git-scm.com/downloads
- **Rust & Cargo** (`1.80+`, verified on `1.100.1`): https://rustup.rs/ — on Windows, install `stable-x86_64-pc-windows-gnu` and MSYS2 `gcc` (https://www.msys2.org/); on Linux install `build-essential`; on macOS run `xcode-select --install` *(Windows MSVC, Linux, and macOS are CI-configured; local verification was performed on Windows GNU)*.
- **Node.js & npm** (`20.19.0+` or `22.12.0+`, verified on `v26.13.1`): https://nodejs.org/

### Clone & Quick Start

```powershell
git clone https://github.com/byt3sh4d0w/DevLens.git
cd DevLens

# Windows (PowerShell)
.\scripts\doctor.ps1
.\scripts\setup.ps1
.\scripts\start.ps1
```

```bash
# Linux / macOS (Bash)
./scripts/doctor.sh
./scripts/setup.sh
./scripts/start.sh
```

### Manual Build & Startup

```powershell
# 1. Install exact frontend dependencies and build production bundle
npm --prefix apps/web ci
npm --prefix apps/web run build

# 2. Start the backend (debug or --release)
$env:DEVLENS_ROOT = "C:\path\to\your\projects"   # optional: required only for Local folder analysis
cargo +stable-x86_64-pc-windows-gnu run --locked -p devlens-api
# Or optimized release mode:
cargo +stable-x86_64-pc-windows-gnu run --locked --release -p devlens-api
```

Open **http://127.0.0.1:7878** in your browser. Verify backend health at `GET http://127.0.0.1:7878/api/health`. Press `Ctrl+C` in the terminal to shut down cleanly.

> For full platform instructions and common fixes (including `STATUS_DLL_INIT_FAILED` / `CARGO_TARGET_DIR`, `PermissionDenied`, port `7878`, and missing `gcc`), see [docs/INSTALLATION.md](docs/INSTALLATION.md) and [docs/TROUBLESHOOTING.md](docs/TROUBLESHOOTING.md).

### Environment Variables

| Variable | Default | Purpose |
|---|---|---|
| `DEVLENS_ROOT` | *unset* | Canonical root directory allowed for `Local folder` analysis (required for local mode; do not set to `/` or `C:\`) |
| `DEVLENS_TEMP` | `./.devlens-workspaces` | Base directory for temporary GitHub clone workspaces |
| `DEVLENS_CLONE_TIMEOUT_SECS` | `600` (`30–3600`) | Timeout in seconds for `git clone` |
| `DEVLENS_WEB_DIST` | `apps/web/dist` | Path to built frontend static assets |

---

## Usage Guide

1. **Analyze a repository:** Choose **GitHub** (public `https://github.com/owner/repo`) or **Local folder** (relative path under `DEVLENS_ROOT`) and click **Analyze repository**.
2. **Review Overview:** Inspect file/edge counts, language distribution, and the **8-category Analysis coverage** breakdown.
3. **Explore Graph:** Switch between `Smart`, `Focus`, `Full`, and `Clean` connection modes; toggle `Modules` vs `Files`; click **Expand** for full-screen graph navigation.
4. **Inspect Files & Impact:** Click any file in Explorer or Graph to view symbols, **Change impact**, incoming/outgoing links, and **Import evidence**.
5. **Audit Architecture & Quality:** Use **Architecture** (layer diagram), **Matrix** (adjacency grid), **Treemap**, **Quality**, and **Security** tabs, then export **JSON** or **MD**.

---

## Static Analysis & Accuracy

Controlled fixture benchmarks (`crates/devlens-core/tests/accuracy_fixtures.rs`) and DevLens self-analysis (`v0.2.12`):

| Benchmark | True Positives | False Positives | False Negatives | Precision | Recall |
|---|---|---|---|---|---|
| **Rust Controlled Fixture** | 9 | 0 | 0 | **1.000** | **1.000** |
| **JS / TS Controlled Fixture** | 3 | 0 | 0 | **1.000** | **1.000** |
| **Python Controlled Fixture** | 5 | 0 | 0 | **1.000** | **1.000** |
| **DevLens Self-Analysis** *(28 files)* | — | — | — | — | `37` unique edges, `0` unresolved *(down from `51` in v0.2.11)* |

> See [docs/STATIC-ANALYSIS-ACCURACY-0.2.12.md](docs/STATIC-ANALYSIS-ACCURACY-0.2.12.md) for counting semantics, confidence levels, and unsupported constructs (such as macro-generated `use` items or runtime `sys.path` mutations).

---

## Security and Privacy

- **Local-only:** Binds to `127.0.0.1:7878` and validates `Host`, `Origin`, and `X-DevLens-Client: local` headers.
- **No repository execution:** Remote GitHub clones use `--no-checkout`, `protocol.allow=never` (HTTPS only), `http.followRedirects=false`, an isolated empty `core.hooksPath` directory, and `GIT_TERMINAL_PROMPT=0`.
- **Filesystem boundaries:** Local traversal skips symlinks (`follow_links(false)`) and verifies canonical root containment; file size (`1 MiB`), total size (`64 MiB`), and file count (`5,000`) are bounded.
- **Secret redaction:** Matched credential literals are never stored or returned in API responses or exported reports.

Report security issues privately per [SECURITY.md](SECURITY.md).

---

## Testing and Quality

Verified on `v0.2.13` (`stable-x86_64-pc-windows-gnu`, Node `v26.13.1`):

```powershell
cargo +stable-x86_64-pc-windows-gnu fmt --all -- --check   # PASS (exit 0)
cargo +stable-x86_64-pc-windows-gnu check --workspace --all-targets  # PASS (exit 0)
cargo +stable-x86_64-pc-windows-gnu test --workspace       # PASS (18/18 Rust tests)
cargo +stable-x86_64-pc-windows-gnu clippy --workspace --all-targets -- -D warnings  # PASS (0 warnings)
npm --prefix apps/web audit                                # PASS (0 vulnerabilities)
npm --prefix apps/web test                                 # PASS (32/32 frontend tests)
npm --prefix apps/web run build                            # PASS (tsc --noEmit && vite build)
```

---

## Project Structure

```text
DevLens/
├── crates/
│   ├── devlens-core/      # Static analysis engine (model, metadata, extract, resolvers, classify, security)
│   │   └── tests/         # Controlled accuracy & security fixture suites
│   └── devlens-api/       # Axum HTTP adapter, GitHub shallow clone & blob extractor
├── apps/web/              # React + TypeScript + Vite + Cytoscape frontend
├── docs/                  # Architecture, QA, patch notes (0.2.1–0.2.12), accuracy report
├── .github/workflows/     # Cross-platform CI (Ubuntu, Windows, macOS)
├── README.md  CHANGELOG.md  BRAIN.md  SECURITY.md  CONTRIBUTING.md  CODE_OF_CONDUCT.md  LICENSE
```

---

## Project Documentation

| Area | Documents |
|---|---|
| **Installation & Troubleshooting** | [docs/INSTALLATION.md](docs/INSTALLATION.md), [docs/TROUBLESHOOTING.md](docs/TROUBLESHOOTING.md) |
| **Architecture & Internals** | [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md), [BRAIN.md](BRAIN.md) |
| **Accuracy & Quality** | [docs/STATIC-ANALYSIS-ACCURACY-0.2.12.md](docs/STATIC-ANALYSIS-ACCURACY-0.2.12.md), [docs/PERFORMANCE-BENCHMARK-0.2.13.md](docs/PERFORMANCE-BENCHMARK-0.2.13.md), [docs/QA.md](docs/QA.md) |
| **Release Notes** | [CHANGELOG.md](CHANGELOG.md), [docs/PATCH-0.2.13.md](docs/PATCH-0.2.13.md), [docs/PATCH-0.2.12.md](docs/PATCH-0.2.12.md), [docs/PATCH-0.2.11.md](docs/PATCH-0.2.11.md) |
| **Security & Governance** | [SECURITY.md](SECURITY.md), [CONTRIBUTING.md](CONTRIBUTING.md), [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) |

---

## FAQ

**Does DevLens execute code from analyzed repositories?**  
No. It never runs `cargo build`, `npm install`, `python`, or Git hooks.

**Why are some imports still marked `unresolved`?**  
Unresolved imports represent missing local targets, undeclared external packages, or dynamic/macro-generated imports that cannot be resolved without running a compiler.

**Is DevLens a replacement for Semgrep, CodeQL, or `cargo audit`?**  
No. Pattern findings (`possible-hardcoded-secret`, `dynamic-execution`) are heuristic review prompts, not confirmed vulnerabilities or CVE scans.

---

## License

MIT License — see [LICENSE](LICENSE). Built with Rust, Axum, Tree-sitter, Petgraph, React, TypeScript, Vite, and Cytoscape.js.
