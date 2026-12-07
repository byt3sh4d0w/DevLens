# Static Analysis Accuracy & Semantics Report (v0.2.12)

## 1. Counting Semantics

- **`total_statements`**: Number of AST import/re-export/require/mod statements extracted across analyzed files.
- **`expanded_targets`**: Total import targets after expanding grouped statements (e.g. `use crate::{a, b};` = 1 statement → 2 targets; `import os, json` = 1 statement → 2 targets). Equal to the sum of the 8 classification counts:
  `resolved_internal + resolved_workspace + declared_external + standard_library + non_code_asset + dynamic_or_unsupported + ambiguous + unresolved`.
- **`unique_edges`**: Number of deduplicated directed graph edges (`Edge { from, to }`) produced from `resolved_internal` and `resolved_workspace` targets.

## 2. Confidence Levels

- **`high`**: Exact file match in repository, workspace/path dependency, recognized standard library, declared manifest dependency, or literal non-code asset / non-literal dynamic `import(expr)`.
- **`medium`**: Fallback crate-root/module-relative resolution, undeclared external package name, or `#[cfg]`-gated / test-fixture dynamic execution.
- **`low`**: `#[cfg]`-gated unresolved Rust path, ambiguous multi-candidate match, unparseable statement, or secret regex match in comment/docstring/test/example file.

## 3. Controlled Fixture Precision & Recall

Measured via `crates/devlens-core/tests/accuracy_fixtures.rs` (`cargo test --workspace`):

| Fixture | TP | FP | FN | Precision | Recall | Summary Highlights |
|---|---|---|---|---|---|---|
| **Rust** | 9 | 0 | 0 | 1.000 | 1.000 | `resolved_internal=8`, `resolved_workspace=2`, `declared_external=1`, `standard_library>=3`, `ambiguous=1`, `unresolved=2` |
| **JS / TS** | 3 | 0 | 0 | 1.000 | 1.000 | `resolved_internal=4`, `declared_external=2`, `non_code_asset=2`, `dynamic_or_unsupported=1`, `unresolved=1` |
| **Python** | 5 | 0 | 0 | 1.000 | 1.000 | `resolved_internal=5`, `declared_external=2`, `standard_library=2`, `unresolved=1` |

## 4. DevLens Self-Analysis Before vs. After

- **v0.2.10 / v0.2.11 Baseline** (via `POST /api/analyze`, 15 files): `13` edges, `51` unresolved imports, `5` external/builtin, `8` non-file (194 ms).
- **v0.2.12** (via `devlens_core::analyze` on workspace root, 28 files including test files): `37` unique edges, `0` unresolved imports, `33` declared external + `54` standard library (`87` external/builtin), `7` non-code/inline-mod (`207.4 ms`).

## 5. Supported vs. Unsupported Constructs

- **Supported:** Rust `use` (nested `{...}`, `as`, `*`, `crate::`, `self::`, multi-level `super::`, workspace/path/renamed Cargo deps), `mod` (`#[path]`, inline `mod`), `#[cfg]`; JS/TS `import`, `import type`, `export ... from`, `require('...')`, `import('...')`, `tsconfig.json` `baseUrl`/`paths` wildcards, scoped npm packages, Node built-ins; Python `import`, `from ... import`, relative `.`/`..`, `src/`-layout, `pyproject.toml`/`requirements*.txt`, Python 3 stdlib.
- **Unsupported (by design without compiler/runtime execution):** Rust macro-generated `use`/`mod` items, `build.rs` `OUT_DIR` `include!`, JS/TS computed `require(var)` / `import(var)` (classified as `dynamic_or_unsupported`), TypeScript `tsconfig.json` `extends` inheritance chains, Python runtime `sys.path.append(...)` mutations.
