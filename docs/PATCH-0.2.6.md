# v0.2.7 — Focus and layout fix

- Remove Bundled from the UI and supported mode list.
- Smart returns to module detail; Focus and Full immediately switch to file detail, including from Architecture. Clean preserves detail.
- Focus with no selected file displays no arrows until a file is selected. Existing file selection is preserved.
- Cap aggregated edge width at 1.6 and highlighted edge width at 1.5; preserve counts and evidence.
- Cluster file layout uses deterministic packed regions instead of unconstrained force layout. Flow and Radial remain available.
- Preserve circular file styles, module colors, themes and Rust analysis logic.

Node regression tests and TSX syntax checks are local checks only; full dependency build and live Windows rendering require verification.
