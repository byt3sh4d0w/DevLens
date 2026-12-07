# v0.2.8 — Intelligence views

- Architecture is a dedicated dependency-ranked module view. Strongly connected module groups share a layer; this is static dependency structure, not inferred runtime control flow or architectural policy validation.
- Treemap uses recursive proportional partitioning with module and file drill-down, five metrics, and a breakdown including zero values.
- Matrix defaults to module-level counts, supports file-level counts, independent 16-item row and column blocks, reciprocal-link markers, sticky labels, and file-pair evidence.
- No new dependencies. Rust analysis behavior is unchanged. Existing graph controls remain available in Graph. Added a restore control to expanded non-graph pages.
- Verification: Node regression tests and TypeScript syntax transpilation. Full build, browser interactions and Windows runtime require local verification.
