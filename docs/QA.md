# Quality evidence

## Historical baseline (v0.1.0 authoring environment)

Authoring environment: Node 22.16.0, npm 10.9.2, Git available; rustc and cargo unavailable; external Rust download hostname could not resolve. Executed: `npm --prefix apps/web test` — 3 passed, 0 failed.

## Current baseline (v0.2.12 + repository readiness updates on `main`, Windows GNU toolchain)

Verified on Windows 10/11 AMD64 with `rustc 1.100.1` (`stable-x86_64-pc-windows-gnu`), Node.js `v26.13.1`, npm `11.20.0`, and Git `2.56.0.windows.4`. Both `Cargo.lock` and `apps/web/package-lock.json` are present and locked. Note: the repository-readiness additions (`scripts/`, `docs/INSTALLATION.md`, `docs/TROUBLESHOOTING.md`, startup hardening, and `.github/` templates/workflows) are newer than the `v0.2.12` release tag while preserving version `0.2.12`. Linux, macOS, and Windows MSVC execution is covered by GitHub Actions workflows, not local hardware runs.

Verified checks:
- `cargo +stable-x86_64-pc-windows-gnu fmt --all -- --check`
- `cargo +stable-x86_64-pc-windows-gnu check --workspace --all-targets`
- `cargo +stable-x86_64-pc-windows-gnu test --workspace` (14/14 Rust tests including controlled accuracy fixtures & startup validation)
- `cargo +stable-x86_64-pc-windows-gnu clippy --workspace --all-targets -- -D warnings`
- `cargo-machete --with-metadata` (0 unused dependencies)
- `npm --prefix apps/web audit` (0 vulnerabilities)
- `npm --prefix apps/web test` (31 passed, 0 failed)
- `npm --prefix apps/web run build` (`tsc --noEmit && vite build`)
- Clean-clone verification (`scripts/doctor.ps1`, `scripts/setup.ps1`, `scripts/start.ps1`, `/api/health`, local & public GitHub analysis)

See `docs/PATCH-0.2.11.md` for exact command outputs and remaining known limitations.
