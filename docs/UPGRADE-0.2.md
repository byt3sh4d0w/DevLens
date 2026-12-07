# DevLens 0.2 source upgrade

This is a development release, not a certified production build.

- Overview, folder tree, module and grouped file graphs, directed flow layout, filters, graph controls, grouped security findings, sortable quality table and paginated matrix.
- Module size map uses proportional flex weights, not a true two-dimensional squarified treemap.
- Graph architecture groups are path-derived, not inferred semantic layers. The matrix shows within-block links only. Graph file view has a 600-node cap. Impact is reachability over resolved edges only.
- Rust resolver now finds the nearest src directory and recognizes simple manifest package names, nested paths, crate/self/super paths and some public declarations. It does not fully model Cargo dependency aliases, cfg, grouped imports, custom targets or re-exports. Standard-library statements are separated from unresolved statements in limited recognized cases. Unknown imports remain reported.
- Git extraction includes Cargo.toml without running Cargo or repository code.
- Dedicated workspace defaults to .devlens-workspaces under the launch directory, supports DEVLENS_TEMP and retries permission-denied creation four times. Actual Windows behavior requires local verification. No security protections are disabled.
- No new AI, external scanners, source viewer, Tauri, persistence or semantic analysis implementation.

## Verification
Seven Node helper tests passed. Rust/Cargo not installed in the build environment. npm dependencies unavailable offline; TypeScript full build and browser runtime unverified. Rust fixture added but not executed. No 97/100 claim.

## Windows verification
Run from the extracted root in PowerShell:

```powershell
$env:DEVLENS_TEMP = Join-Path (Get-Location).Path '.devlens-workspaces'
New-Item -ItemType Directory -Force -Path $env:DEVLENS_TEMP
npm --prefix apps/web install
npm --prefix apps/web test
npm --prefix apps/web run build
cargo +stable-x86_64-pc-windows-gnu check --workspace
cargo +stable-x86_64-pc-windows-gnu test --workspace
cargo +stable-x86_64-pc-windows-gnu run -p devlens-api
```
Open http://127.0.0.1:7878 and analyze the same repository. Compare unresolved counts and inspect individual relationships; a lower count alone does not prove accuracy.
