# DevLens v0.2.13 — Phase 3: Security, Performance & Repository Ingestion Reliability

## Summary of Changes

1. **DL-014 (`crates/devlens-api/src/git.rs`):** Persistent `git cat-file --batch` extraction replaces per-file `git cat-file blob` subprocess spawning, reducing extraction to at most 2 Git subprocesses (`git ls-tree -r -z HEAD` + `git cat-file --batch`) with pre-allocation size checks and binary-safe raw writes.
2. **DL-003 (`crates/devlens-api/src/git.rs`, `crates/devlens-api/Cargo.toml`):** Added `windows-sys` (`0.61.2`, already in `Cargo.lock`) for `ManagedProcessGroup` using `CREATE_SUSPENDED` + `AssignProcessToJobObject` (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`) + `ResumeThread` on Windows and `process_group(0)` / `kill(-pgid, 9)` on Unix.
3. **DL-004 & DL-005 (`crates/devlens-api/src/main.rs`, `SECURITY.md`):** Strict `parse_github_url()` canonicalization, `Sec-Fetch-Site` check in `authorize()`, and `oneshot` HTTP integration tests.
4. **DL-015 & Timing Diagnostics (`crates/devlens-core/src/model.rs`, `lib.rs`, `main.rs`):** `OnceLock<Regex>` reuse for `SECRET_RE` and `GITHUB_URL_RE`, plus `AnalysisTimings` and backend stage timings.
5. **DL-020 (`apps/web/src/IntelligenceViews.tsx`, `style.css`, `intelligence.test.mjs`):** Made `<g className="archmap-arrow">` the accessible click/keyboard target covering both `<path>` and `<text>` count labels.
6. **RustSec Advisory Patch (`Cargo.lock`):** `cargo update -p serde_json` (`1.0.154 -> 1.0.157`) resolved `RUSTSEC-2026-0649` and `RUSTSEC-2026-0650`.
