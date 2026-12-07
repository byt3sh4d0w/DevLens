# DevLens v0.2.11 — Phase 1 Engineering Fixes and Dependency Health

## Scope

Phase 1 addresses low-risk, high-confidence engineering, security-hygiene, formatting, type-safety, CI, and documentation issues identified in the v0.2.10 audit while preserving all existing features, UI styling, and Windows GNU toolchain compatibility.

## Changes Implemented

1. **DL-001 (`crates/devlens-api/Cargo.toml`):** Removed the unused `"limit"` feature from `tower-http` (`features = ["fs"]`). `axum::extract::DefaultBodyLimit::max(2 * 1024 * 1024)` remains active.
2. **DL-002 (`crates/devlens-api/src/main.rs`):** Added `prepare_isolated_hooks_dir()` to create an empty `empty-hooks` directory inside the temporary clone workspace and pass `core.hooksPath=<empty-hooks>` to `git clone`, avoiding POSIX `/dev/null` on Windows. Added unit test `isolated_hooks_directory_is_created_inside_workspace`.
3. **DL-006 (`crates/devlens-core/src/lib.rs`, `crates/devlens-api/src/main.rs`):** Ran `cargo +stable-x86_64-pc-windows-gnu fmt --all` across the workspace.
4. **DL-007 (`crates/devlens-core/Cargo.toml`, `crates/devlens-core/src/lib.rs`):** Added `tempfile = "3"` as a dev-dependency and implemented `create_test_workspace()` (`DEVLENS_TEST_TEMP` -> `std::env::temp_dir()` -> `<manifest>/../../target/devlens-test-tmp`) with `tempfile::Builder::new().prefix("devlens-test-").tempdir_in(...)`. Added `test_workspace_is_unique_and_cleans_up` and `test_workspace_cleans_up_on_panic`.
5. **DL-018 (`apps/web/src/IntelligenceViews.tsx`):** Replaced `arrow: any` and `module: any` in `ArchitectureView` with `ArchitectureArrow` and inferred types.
6. **DL-019 (`.github/workflows/ci.yml`, `README.md`, `docs/QA.md`, `BRAIN.md`, `CHANGELOG.md`):** Enforced `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, and `cargo clippy --workspace --all-targets -- -D warnings` in CI; updated stale v0.1.0 documentation; bumped version to `0.2.11`.

## Before-and-After Verification

| Check | v0.2.10 (Before) | v0.2.11 (After) |
|---|---|---|
| `cargo fmt --all -- --check` | Failed (exit 1) | Passed (exit 0) |
| `cargo check --workspace --all-targets` | Passed (exit 0) | Passed (exit 0) |
| `cargo test --workspace` | Failed (exit 101; `graph_and_parser` OS error 5) | Passed (exit 0; 8/8 Rust tests) |
| `cargo clippy --workspace --all-targets -- -D warnings` | Passed (exit 0) | Passed (exit 0) |
| `cargo tree --duplicates` | 0 duplicates | 0 duplicates |
| `cargo-machete --with-metadata` | Not installed | Passed (0 unused deps) |
| `npm --prefix apps/web audit` | 0 vulnerabilities | 0 vulnerabilities |
| `npm --prefix apps/web test` | 30 passed, 0 failed | 30 passed, 0 failed |
| `npm --prefix apps/web run build` | Passed (`tsc --noEmit && vite build`) | Passed (`tsc --noEmit && vite build`) |
