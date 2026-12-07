# Contributing to DevLens

Thank you for your interest in contributing to DevLens!

## Engineering Principles

1. **Rust-first & static-only:** Never introduce a mandatory Python runtime or execute code from analyzed repositories.
2. **Evidence over speculation:** Preserve source evidence (`ImportEvidence`, line numbers, confidence) and never fabricate health scores or scanner results.
3. **Preserve Windows GNU compatibility:** All Rust code must compile and pass tests on `stable-x86_64-pc-windows-gnu` as well as Linux and macOS.

## Development Workflow

1. Fork or branch from `main`.
2. Make focused, modular changes and add unit or fixture tests (`crates/devlens-core/tests/` or `apps/web/src/*.test.mjs`).
3. Run all verification checks before opening a pull request:

```powershell
cargo fmt --all -- --check
cargo check --workspace --all-targets
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
npm --prefix apps/web test
npm --prefix apps/web run build
```

4. Update `CHANGELOG.md` and relevant `docs/` notes when changing user-facing behavior or analysis semantics.
