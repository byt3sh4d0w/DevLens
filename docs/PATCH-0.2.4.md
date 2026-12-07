# v0.2.4 — Clone reliability

- Replaces fixed 90-second clone deadline with configurable 600-second default (30–3600 seconds).
- Explicit single-branch shallow clone, no tags or checkout; existing URL and Git security restrictions retained.
- Bounded local Git stderr diagnostics and direct-child cleanup on timeout. Git descendants may require additional platform-specific process-tree management.
- Shows actual elapsed request time, not download percentage.
- Adds Rust timeout configuration unit test.
- Does not change graph styles, themes or dependency resolver.

## Verification limits

Rust compilation, Windows clone behavior and full frontend build are not verified in the packaging environment. Increasing the deadline does not guarantee a faster transfer or resolve network restrictions. Full Git pack download still occurs, and extraction may take additional time.
