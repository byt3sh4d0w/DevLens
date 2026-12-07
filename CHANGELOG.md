# Changelog

All notable changes to DevLens are documented in this file.

## [0.2.13] - 2026-12-07

### Added & Fixed
- **DL-014 (Git Batch Extraction):** Replaced per-file `git cat-file blob` spawning with persistent `git cat-file --batch` streaming in `crates/devlens-api/src/git.rs`, bounding extraction to 2 Git subprocesses per clone while enforcing per-file (`1 MiB`), aggregate (`64 MiB`), and file-count (`5,000`) limits before allocation.
- **DL-003 (Subprocess-Tree Isolation):** Added `ManagedProcessGroup` using race-free `CREATE_SUSPENDED` + Windows Job Objects (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`) on Windows and process groups (`setpgid`/`killpg`) on Unix so child trees (including `git-remote-https.exe`) terminate cleanly on timeout, error, or cancellation.
- **DL-004 (Hardened GitHub URL Validation):** Added `parse_github_url()` with `OnceLock<Regex>`, supporting `.git` suffixes and canonicalizing to `https://github.com/<owner>/<repo>.git` while rejecting embedded credentials, queries, fragments, ports, traversal, percent-encoding, backslashes, and leading `-`.
- **DL-005 (Local API Security & Integration Tests):** Added `Sec-Fetch-Site` (`same-origin` / `none`) validation in `authorize()`, documented the local-process trust boundary in `SECURITY.md`, and added `tower::ServiceExt::oneshot` HTTP integration tests.
- **DL-015 & Section 8 (Performance & Stage Timings):** Added `OnceLock<Regex>` for `SECRET_RE` and `GITHUB_URL_RE`, plus `AnalysisTimings` (`manifest_ms`, `ast_parse_ms`, `security_ms`, `import_resolve_ms`, `graph_ms`, `total_ms`) on `Report` and backend clone/enumeration/extraction timing logs.
- **DL-020 (Architecture Arrow Label Fix):** Moved click/keyboard selection to `<g className="archmap-arrow">` in `apps/web/src/IntelligenceViews.tsx` with `pointer-events: all` on `.archmap-arrow text` so clicking either the arrow path or its dependency count selects the relationship.
- **Security Dependency Patch:** Updated `serde_json` (`1.0.154 -> 1.0.157`) resolving `RUSTSEC-2026-0649` and `RUSTSEC-2026-0650` (`cargo-deny 0.22.3` verified `advisories ok, bans ok, sources ok`).

## [Unreleased — Repository Readiness on `main` (post-`v0.2.12` tag)]

### Added & Improved
- Added cross-platform helper scripts (`scripts/common.*`, `scripts/doctor.*`, `scripts/setup.*`, `scripts/start.*` for PowerShell and Bash).
- Added `docs/INSTALLATION.md` and `docs/TROUBLESHOOTING.md` (covering `STATUS_DLL_INIT_FAILED`/`CARGO_TARGET_DIR`, `PermissionDenied`, missing `gcc`, port `7878`, and missing `dist/index.html`).
- Added `.github/ISSUE_TEMPLATE/`, `.github/PULL_REQUEST_TEMPLATE.md`, `.github/dependabot.yml`, `.github/workflows/release-build.yml`, and CI badge in `README.md`.
- Hardened `crates/devlens-api/src/main.rs` startup validation (`DEVLENS_ROOT`, `DEVLENS_TEMP` writability probe, `<exe_dir>/web` + `apps/web/dist` resolution with `index.html` check, and clear `AddrInUse` error on port `7878`).

## [0.2.12] - 2026-12-06

### Added
- **DL-010 (Import Classification Engine):** Modularized `devlens-core` (`model`, `metadata`, `extract`, `resolve_rust`, `resolve_js`, `resolve_python`, `classify`, `security`) with structured `ImportClassification` (8 categories), `ImportSummary`, and per-import `ImportEvidence`.
- **DL-011 (Advanced Rust Resolution):** AST extraction and resolution for nested/grouped `use` trees, `as` aliases, globs, `crate::`/`self::`/multi-level `super::`, inline `mod`, `#[path = "..."]`, `#[cfg(...)]`, workspace crates, path dependencies, renamed packages, and `std`/`core`/`alloc`.
- **DL-012 (Security Context):** Tree-sitter AST context tagging (`executable_code`, `comment`, `docstring`, `test_fixture`, `example_file`, `generated_file`) with confidence levels (`high`/`medium`/`low`), AST call-based `eval`/`exec` detection, and preserved secret redaction.
- **DL-013 (TypeScript & Python Resolution):** `tsconfig.json` (JSONC) `baseUrl`/`paths` wildcard aliases & nested configs, `package.json` dependency parsing, Python `src/`-layout & `pyproject.toml`/`requirements*.txt` metadata & relative submodule resolution.
- **GitHub Extraction (`devlens-api`):** Extended checkout-free blob extraction allowlist to include `package.json`, `tsconfig.json`, `pyproject.toml`, `requirements.txt`, `.mts`, `.cts`, and `.cjs`.
- **Frontend Integration:** Updated Repository Overview (`Analysis coverage`) and File Inspector (`Import evidence`) to display the 8 classification categories and per-file resolution evidence while remaining backwards-compatible with older reports.
- **Controlled Accuracy Fixtures:** Added `crates/devlens-core/tests/accuracy_fixtures.rs` covering Rust, JS/TS, Python, Security, and DevLens self-analysis.

## [0.2.11] - 2026-12-06

### Fixed
- **DL-001:** Removed unused `limit` feature from `tower-http` in `crates/devlens-api/Cargo.toml` while preserving `axum::extract::DefaultBodyLimit`.
- **DL-002:** Replaced hardcoded `core.hooksPath=/dev/null` with a dynamically created empty `empty-hooks` directory inside the temporary clone workspace for cross-platform Windows/Unix Git hook isolation; added regression test `isolated_hooks_directory_is_created_inside_workspace`.
- **DL-006:** Formatted all Rust workspace source files with `cargo fmt --all`.
- **DL-007:** Fixed `tests::graph_and_parser` `PermissionDenied` (OS error 5) failure by introducing `create_test_workspace()` backed by `tempfile::TempDir` with `DEVLENS_TEST_TEMP` / system temp / workspace `target/devlens-test-tmp` fallback and automatic panic-safe cleanup; added uniqueness and panic-cleanup regression tests.
- **DL-018:** Removed explicit `any` type annotations in `apps/web/src/IntelligenceViews.tsx` (`ArchitectureView`), replacing them with `ArchitectureArrow` and inferred `LayerModule` types.
- **DL-019:** Updated `.github/workflows/ci.yml` to enforce `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `npm --prefix apps/web ci`, `npm --prefix apps/web audit --audit-level=moderate`, `npm --prefix apps/web test`, and `npm --prefix apps/web run build`; refreshed stale compilation/lockfile claims in `README.md` and `docs/QA.md`.

### Changed
- Bumped workspace, frontend, and lockfile versions to `0.2.11`.

## [0.2.10] - Baseline
- Expanded graph: Aligned and Random (force-directed, click again to reshuffle), selection previews for files/modules/arrows, and More details to restore the full inspector.

## [0.2.0 - 0.2.9] - Historical releases
- See `docs/UPGRADE-0.2.md` and `docs/PATCH-0.2.1.md` through `docs/PATCH-0.2.10.md`.
