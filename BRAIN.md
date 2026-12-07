# Project state

Current release: 0.1.0 source preview. The core parser, graph, heuristic security rules, local API and frontend are written but not compiled together. Three JavaScript utility tests pass. Rust toolchain and package access are missing in the creation environment. Next action: local compilation, dependency lockfiles, formatting and adversarial ingestion tests. Refer to README and docs/QA for limitations; no production certification is claimed.

## v0.2
UI and partial Rust resolver upgraded; see docs/UPGRADE-0.2.md. Seven JS tests passed; Rust and full frontend build pending.

## v0.2.1
Explicit Cargo package map type fixes reported E0282. Vite 8.4.1 pinned based on user's audit recommendation; graph-engine chunk configured. Seven dependency-free JS tests pass; new build, security audit and Rust compilation pending local verification. See docs/PATCH-0.2.1.md.

## v0.2.2
Fixed grid auto-placement when sidebars were hidden by assigning named areas and placing navigation in a permanent separate row. Added independent toggles, expand/restore, narrow-screen behavior, five UI palettes, graph color modes and radial layout, centered zoom, resize/fit and clearer graph legends. Backend logic and dependencies unchanged. Nine dependency-free JS tests and TSX syntax parse pass; Chromium layout fixture passed across six viewport widths. Full React/Vite, live Cytoscape and Windows build not verified here; npm registry DNS unavailable and Cargo absent. See docs/PATCH-0.2.2.md.

## v0.2.3 — Clean code and circular file nodes

Restores circular file nodes with a dedicated `node.file` style in `apps/web/src/main.tsx`. Preserves rectangular groups and existing theme and panel controls. Source formatting and comments improved; see [release notes](docs/PATCH-0.2.3.md).

## v0.2.4 — Clone reliability

Git clone timeout defaults to 600 seconds. Set `DEVLENS_CLONE_TIMEOUT_SECS` to 30–3600 seconds before launching the API. Invalid values use the default. Shallow single-branch cloning remains checkout-free; local stderr diagnostics are bounded and the direct Git child is killed on timeout. The UI shows elapsed analysis time. Large repositories may still require local analysis. See [patch notes](docs/PATCH-0.2.4.md).

## v0.2.5 — Smart graph

Presentation-only edge aggregation and filtering; original analysis and report exports preserved. 17 Node tests passed; full build and live interaction pending. See docs/PATCH-0.2.5.md.

## v0.2.7

Four connection modes, deterministic cluster packing, thin edges, immediate file-level Focus. Live GUI verification pending.

## v0.2.9

Dedicated architecture, treemap and matrix pages implemented in `IntelligenceViews.tsx`; pure algorithms in `intelligence.mjs`. Full build and browser verification pending.


## v0.2.10
Expanded graph: Aligned and Random (force-directed, click again to reshuffle), selection previews for files/modules/arrows, and More details to restore the full inspector.

## v0.2.11 — Phase 1 engineering fixes and dependency health
Removed unused `tower-http` `limit` feature, replaced `core.hooksPath=/dev/null` with an isolated empty hooks directory inside the temporary workspace, formatted all Rust code (`cargo fmt --all`), fixed `tests::graph_and_parser` temp workspace handling with `tempfile::TempDir` and a writable fallback, removed `any` types in `ArchitectureView`, tightened CI gates, and updated docs/lockfiles.

## v0.2.12 — Phase 2 static analysis intelligence and accuracy
Modularized `devlens-core` into `model`, `metadata`, `extract`, `resolve_rust`, `resolve_js`, `resolve_python`, `classify`, and `security`. Added 8-category import classification (`ImportSummary` + `ImportEvidence`), nested/grouped Rust `use` & `#[path]` & workspace/path dependency resolution, `tsconfig.json` `baseUrl`/`paths` wildcard & JSONC support, Python `src`-layout & relative submodule resolution, AST-context security findings, and Overview/Inspector UI evidence integration.

### Post-tag repository readiness updates (on `main`, newer than `v0.2.12` tag)
Added cross-platform `scripts/` (`doctor`, `setup`, `start`, `common` for PowerShell and Bash), `docs/INSTALLATION.md`, `docs/TROUBLESHOOTING.md`, GitHub issue/PR templates, `.github/dependabot.yml`, `.github/workflows/release-build.yml` (artifact-only manual dispatch), CI status badge in `README.md`, and hardened `devlens-api` startup checks (`DEVLENS_ROOT`, `DEVLENS_TEMP`, `DEVLENS_WEB_DIST` / `<exe_dir>/web`, port `7878` `AddrInUse` error). Verified locally on Windows GNU; Linux/macOS/MSVC workflows are CI-configured.

## v0.2.13 — Phase 3 security, performance & repository ingestion reliability
Added `crates/devlens-api/src/git.rs` with persistent `git cat-file --batch` extraction (`DL-014`) and `ManagedProcessGroup` (Windows Job Objects / Unix process groups, `DL-003`). Hardened `parse_github_url` (`DL-004`), `authorize()` `Sec-Fetch-Site` check + HTTP integration tests (`DL-005`), `OnceLock<Regex>` reuse (`DL-015`), `AnalysisTimings` stage instrumentation, and `ArchitectureView` arrow `<g>` click/keyboard handling (`DL-020`). Updated `serde_json` to `1.0.157` (`RUSTSEC-2026-0649` / `RUSTSEC-2026-0650`) verified via `cargo-deny 0.22.3`.
