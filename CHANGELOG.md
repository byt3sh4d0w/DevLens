# Changelog

All notable changes to DevLens are documented in this file.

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
