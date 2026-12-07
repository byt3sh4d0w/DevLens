# DevLens v0.2.12 — Phase 2 Static Analysis Intelligence and Accuracy

## Summary of Changes

Phase 2 replaces the monolithic heuristic resolver in `devlens-core` with a modular, AST- and manifest-informed static analysis pipeline:

1. **Modular `devlens-core` Architecture:**
   - `model.rs`: `ImportClassification`, `ImportEvidence`, `ImportSummary`, contextual `Finding`, backwards-compatible `Report`.
   - `metadata.rs`: Session-cached, bounded manifest readers for `Cargo.toml` (workspace/path/renamed/target deps), `package.json`, `tsconfig.json` (JSONC `baseUrl`/`paths`), `pyproject.toml`, and `requirements*.txt`.
   - `extract.rs`: Tree-sitter AST extraction for Rust (`use`, `mod`, `#[path]`, `#[cfg]`, inline `mod` scope), JS/TS (`import`, re-export `export ... from`, `require`, dynamic `import()`), and Python (`import`, `from ... import`).
   - `resolve_rust.rs`, `resolve_js.rs`, `resolve_python.rs`: Language-specific resolution with duplicate-filename safety and local shadowing priority.
   - `classify.rs`: Unified 8-category classification, consistent `ImportSummary` + `unique_edges` accounting, and sanitized `ImportEvidence`.
   - `security.rs`: AST-context-aware secret & `eval`/`exec` detection with confidence levels and strict redaction.
2. **API Extraction (`crates/devlens-api/src/main.rs`):** Included `package.json`, `tsconfig.json`, `pyproject.toml`, `requirements.txt`, `.mts`, `.cts`, and `.cjs` in checkout-free GitHub blob extraction.
3. **Frontend Integration (`apps/web/src/main.tsx`, `apps/web/src/graph.mjs`):** Exposed the 8 import categories in Repository Overview, per-file `Import evidence` in File Inspector, and `import_summary` in Markdown export.

See `docs/STATIC-ANALYSIS-ACCURACY-0.2.12.md` for controlled fixture precision/recall, DevLens self-analysis comparison, supported/unsupported constructs, and counting semantics.
