#!/usr/bin/env bash
source "$(dirname -- "${BASH_SOURCE[0]}")/common.sh"
check_tools
printf 'Project: %s\n' "$ROOT"
for f in Cargo.lock apps/web/package-lock.json apps/web/dist/index.html; do if [[ -f $f ]]; then echo "Present: $f"; else echo "Missing: $f"; fi; done
for name in DEVLENS_ROOT DEVLENS_TEMP DEVLENS_WEB_DIST DEVLENS_CLONE_TIMEOUT_SECS CARGO_TARGET_DIR; do printf '%s=%s\n' "$name" "${!name:-<unset>}"; done
node -e 'const s=require("net").connect(7878,"127.0.0.1");s.on("connect",()=>{console.log("Port 7878 occupied");s.end()});s.on("error",()=>console.log("No listener detected on 7878"))'
