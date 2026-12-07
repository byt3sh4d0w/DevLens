# v0.2.3 — Clean code and circular file nodes

- Source based on the v0.2.2 workspace upgrade.
- File elements carry the `file` class. The `node.file` selector controls their shape, opacity, border and label style; group and module nodes keep the base rectangular shape.
- Existing selected and impact styles continue to override the normal border width.
- Rust, TSX, JavaScript, CSS and HTML were expanded and organized for editing. Added comments at key analysis, API and UI boundaries.
- No dependencies or analysis algorithms were intentionally changed.
- Standard rustfmt and a full frontend build were unavailable in this environment. Rust formatting is a token-preserving local pass, not rustfmt certification. Run Cargo fmt, check and test plus npm build on the target system.
