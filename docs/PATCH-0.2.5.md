# v0.2.5 — Smart connection visualization

The frontend derives a separate display graph from the resolved dependency report. It never deletes or rewrites report edges. `connections.mjs` contains the display transformation, with matching TypeScript declarations and unit tests.

| Mode | Display |
| --- | --- |
| Smart (default) | Directed module-level links with counts. In file detail, aggregate cross-module links and reveal selected file relationships; hide unrelated internal links. |
| Focus | Incoming and outgoing relationships of the selected file/module. With no selection, no arrows appear. The existing Visualize impact action also includes relationships among potential transitive dependents. |
| Bundled | One directed edge per pair of module groups, plus individual internal edges. This is aggregation, not geometric edge bundling. |
| Full | All resolved file edges between currently visible files. |
| Clean | No dependency arrows. Nodes and inspection remain available. |

Click a module to inspect its files, then Explore module to drill down. Click an arrow to inspect the constituent source/target paths. Click the background to clear selection. The Smart button returns to module detail and clears module drill-down. File search and the existing 600-file rendering cap still apply. Architecture is module-level; Full and Bundled switch to the Graph file view. Changing connection visibility without changing detail or filters preserves node positions.

The existing Rust backend, five themes, circular file styles, sidebar toggles and clone reliability implementation are retained. No new dependencies.

Verification: 17 Node tests passed (7 new transformation tests). TSX transpilation syntax check passed. Full frontend build was blocked by missing installed React, Cytoscape and Vite dependencies in the packaging environment. Rust/Cargo unavailable; Windows and live browser interaction not verified. No guarantee of overlap-free layout for arbitrary repositories.
