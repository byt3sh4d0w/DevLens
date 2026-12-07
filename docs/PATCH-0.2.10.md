# v0.2.10 — Expanded graph controls

- Aligned uses the existing packed file grid (and a regular module grid).
- Random uses Cytoscape's randomized force-directed layout. Clicking Random again reshuffles. Random layouts may have overlapping groups.
- Clicking files, groups or arrows in expanded mode shows a compact preview without reopening sidebars. More details restores the inspector with the same selection; Restore and Escape retain their existing behavior.
- No analysis-engine or dependency changes.
- Verification: JavaScript tests and TSX syntax checks only; dependency installation, complete type checking, Vite build and browser interaction tests unavailable in the packaging environment.
