# DevLens — Intelligent Repository Analyzer

Rust-first, local web application for static repository exploration. This is a **development preview**, not a production-certified release. No Python runtime or AI credentials are required.

## Start on Windows, Linux or macOS

Install a supported Rust toolchain with Cargo and a C/C++ build toolchain (Tree-sitter grammars compile native code), Git, Node.js 20+ and npm. On Windows, use a working Rust target and corresponding linker/compiler. From the repository root:

```sh
npm --prefix apps/web install
npm --prefix apps/web run build
cargo run -p devlens-api
```

Open http://127.0.0.1:7878. Public GitHub HTTPS URLs are accepted. For local analysis, restart with a dedicated allowed root. PowerShell:

```powershell
$env:DEVLENS_ROOT = 'C:\Users\YourName\Projects'
cargo run -p devlens-api
```

Bash:

```sh
DEVLENS_ROOT="$HOME/projects" cargo run -p devlens-api
```

Enter a directory relative to that root. Do not set the root to your entire home or system disk. The API is local-only; do not expose it through a proxy or port forwarding. Use trusted, reasonably small repositories during preview testing.

## Features in source

- AST parsing and symbol extraction for Rust, Python, JavaScript and TypeScript.
- Heuristic file-level import resolution, directed graph and strongly connected components.
- Interactive graph, matrix, directory grouping, file inspector and filtering.
- Reverse dependency traversal for estimated change impact.
- Branch counts, line counts, syntax warnings and language distribution.
- Redacted credential-pattern and dynamic execution review findings.
- JSON and deterministic Markdown reports.
- Public GitHub ingestion without checkout and bounded local source traversal.

## Limitations and release blockers

Import resolution is heuristic, not a compiler; missing edges affect impact and cycle results. Branch count is not cyclomatic complexity. Pattern findings are not confirmed vulnerabilities. Git clone disk consumption, extraction subprocess duration, local file replacement races, operating-system isolation and comprehensive resource quotas require hardening. Private Git, GitLab, archive upload, persistent storage, Tauri, AI/RAG, MCP, full security scanners, history analysis and advanced quality metrics are not implemented. Do not deploy publicly.

## Verification

```sh
cargo fmt --all -- --check
cargo check --workspace --all-targets
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
npm --prefix apps/web test
npm --prefix apps/web run build
```

See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) and [docs/QA.md](docs/QA.md) for scope and verification results.

## v0.2 upgrade
See [upgrade notes](docs/UPGRADE-0.2.md) for changes, limitations and Windows build instructions.

## v0.2.1 corrective release

See [patch notes](docs/PATCH-0.2.1.md). Use Node 20.19+ (20.x) or 22.12+ (22 or later), npm, and the installed Rust toolchain. Run `npm --prefix apps/web install`, `npm --prefix apps/web audit`, `npm --prefix apps/web test`, `npm --prefix apps/web run build`, `cargo check --workspace`, and `cargo test --workspace` before starting the server. No forced audit upgrade is needed. Retain the generated dependency lockfiles for reproducibility.

## v0.2.2 — Workspace and visualization update

The navigation is now a permanent row above the three named grid areas. Explorer and Inspector controls independently hide and restore their panels; Expand hides both, Restore (or Esc) restores the previous combination. On narrow screens the side panels overlay the workspace below the toolbar. The theme selector provides five palettes. In Graph → Files, choose module, language or branch-count coloring; use Cluster, Flow or Radial layout and the legend. Branch counts are not cyclomatic complexity. Use Clear filter to return from a filtered graph. No new runtime dependencies were added. See [release and verification notes](docs/PATCH-0.2.2.md).

## v0.2.3 — Clean code and circular file nodes

Restores circular file nodes with a dedicated `node.file` style in `apps/web/src/main.tsx`. Preserves rectangular groups and existing theme and panel controls. Source formatting and comments improved; see [release notes](docs/PATCH-0.2.3.md).

## v0.2.4 — Clone reliability

Git clone timeout defaults to 600 seconds. Set `DEVLENS_CLONE_TIMEOUT_SECS` to 30–3600 seconds before launching the API. Invalid values use the default. Shallow single-branch cloning remains checkout-free; local stderr diagnostics are bounded and the direct Git child is killed on timeout. The UI shows elapsed analysis time. Large repositories may still require local analysis. See [patch notes](docs/PATCH-0.2.4.md).

## v0.2.5 — Smart graph

Current connection modes: Smart, Focus, Full and Clean. Click module cards or arrows to inspect real dependency evidence. See [release notes](docs/PATCH-0.2.5.md).

## v0.2.7 — Focus and layout fix

Focus enters file detail immediately. Bundled mode removed. See [patch notes](docs/PATCH-0.2.6.md).

## v0.2.9 intelligence views

Architecture, Treemap and Matrix now have dedicated interfaces. See [release notes](docs/PATCH-0.2.8.md).


## v0.2.10
Expanded graph: Aligned and Random (force-directed, click again to reshuffle), selection previews for files/modules/arrows, and More details to restore the full inspector.

## v0.2.11 — Phase 1 engineering fixes and dependency health

- Removed unused `limit` feature from `tower-http` in `crates/devlens-api/Cargo.toml`.
- Replaced `core.hooksPath=/dev/null` with a securely created empty hooks directory inside the temporary clone workspace for cross-platform Windows/Unix Git isolation.
- Formatted all Rust workspace crates with `cargo fmt --all` and enforced `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets -- -D warnings` in CI.
- Replaced `std::env::temp_dir()` test directory handling with `tempfile::TempDir` and a configurable writable fallback (`DEVLENS_TEST_TEMP` -> system temp -> workspace target temp) with automatic panic-safe cleanup.
- Removed explicit `any` annotations in `apps/web/src/IntelligenceViews.tsx`.
- See [patch notes](docs/PATCH-0.2.11.md).

## v0.2.12 — Phase 2 static analysis intelligence and accuracy

- Modularized `devlens-core` into focused extraction, metadata, language resolution, classification, and security context modules.
- Replaced naive text-based `export_statement` matching with AST `source`-node checking and added `require()` / dynamic `import()` extraction.
- Added manifest-backed external dependency classification (`Cargo.toml`, `package.json`, `pyproject.toml`, `requirements*.txt`) and `tsconfig.json` `baseUrl`/`paths` wildcard resolution.
- Added AST-context security tagging (`executable_code`, `comment`, `docstring`, `test_fixture`, `example_file`) with confidence levels while preserving secret redaction.
- See [patch notes](docs/PATCH-0.2.12.md) and [accuracy report](docs/STATIC-ANALYSIS-ACCURACY-0.2.12.md).
