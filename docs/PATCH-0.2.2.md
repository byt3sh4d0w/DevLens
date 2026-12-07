# DevLens 0.2.2 — Workspace reliability and visual redesign

## Root cause and changes
The previous main grid used implicit child placement and conditionally hidden asides. Hiding an aside removed its grid item, moving the workspace or inspector into a wrong column. Explicit named areas and a dedicated full-width navigation row now prevent that. Panel toggles remain outside the panels; each panel also has a close button. Expand stores the current panel state; Restore/Escape restores it. Selecting a file opens its inspector. On small screens panels are overlays below navigation, initially closed. Opening a panel through its toggle on narrow screens closes the other.

The UI has five theme choices, semantic metric accents, clearer typography, compact sidebars, responsive cards and higher contrast. File nodes use rounded rectangles, connection-based sizes, and optional module, language or branch-count colors. Module colors are stable when filters change. The graph includes cluster, directed flow and radial layouts, readable legends, centered zoom, fit on panel resize and an accessible filter reset. Impact focus highlights edges between known affected nodes. Analysis remains partial: the Rust resolver, security detection and quality metrics were not changed. Branch count bands are visual heuristics, not vulnerability severity or cyclomatic complexity.

## Verification
- `npm --prefix apps/web test`: 9 passed, 0 failed, including independent sidebar state transitions and color mode thresholds.
- TypeScript compiler API TSX syntax parse: no diagnostics (syntax only; not a full type-check).
- Headless Chromium CSS fixture: used production stylesheet and representative DOM with named grid areas; checked all four panel combinations, repeat toggles, expand/restore, workspace width, navigation placement and control visibility at 1536, 1280, 1024, 850, 700 and 390 CSS pixels. Passed. This fixture does not execute React or Cytoscape.
- npm install failed due to registry DNS resolution (`EAI_AGAIN`); full frontend build, dependency audit and end-to-end application testing remain unverified in the packaging environment.
- Cargo unavailable in packaging environment; backend source is unchanged except workspace version metadata.

## Local acceptance checklist
1. Run npm install, npm audit, npm test and npm run build from the web package (or use npm --prefix apps/web).
2. Run Cargo check/test and start devlens-api with your working toolchain and project-local DEVLENS_TEMP.
3. Analyze HatchZip. Toggle Explorer twice, Inspector twice, and exercise all four combinations. The central content and toolbar must remain visible and the report must remain loaded.
4. Expand and Restore; verify Escape restores previous panels. Select a file and check inspector visibility. Resize the browser to narrow widths and check that the toolbar remains accessible.
5. Open Graph, switch to Files, cycle color modes and layouts, zoom, fit, filter, clear filter and visualize impact. Verify edges, selection and labels against actual analysis data.
6. Change each theme; verify readable text, consistent layout and usable controls. Check Overview, Matrix, Quality, Security, Architecture, Treemap and export.
7. Report any build errors, rendering issues or incorrect analysis with terminal output and screenshots.

No production-ready or verified cross-platform claim is made.
