#!/usr/bin/env bash
source "$(dirname -- "${BASH_SOURCE[0]}")/common.sh"
check_tools
configure
if [[ ! -f "$DEVLENS_WEB_DIST/index.html" ]]; then
 if [[ "$DEVLENS_WEB_DIST" != "$ROOT/apps/web/dist" ]]; then echo 'Custom frontend path has no index.html' >&2; exit 1; fi
 npm --prefix apps/web ci
 npm --prefix apps/web run build
fi
node -e 'const s=require("net").createServer();s.on("error",e=>{console.error("Cannot bind 127.0.0.1:7878: "+e.message);process.exit(1)});s.listen(7878,"127.0.0.1",()=>s.close())'
exec cargo run --locked -p devlens-api "$@"
