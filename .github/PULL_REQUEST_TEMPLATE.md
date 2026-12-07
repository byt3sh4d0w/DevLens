## Summary
Describe what changed and which issue/task it addresses.

## Verification Checklist
- [ ] `cargo fmt --all -- --check` passed
- [ ] `cargo check --workspace --all-targets` passed
- [ ] `cargo test --workspace` passed
- [ ] `cargo clippy --workspace --all-targets -- -D warnings` passed
- [ ] `npm --prefix apps/web test` passed
- [ ] `npm --prefix apps/web run build` passed
- [ ] Preserves static-only analysis (no target repository code execution)
