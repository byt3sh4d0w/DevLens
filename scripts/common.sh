#!/usr/bin/env bash
set -euo pipefail
ROOT=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd -P)
cd "$ROOT"
need() { command -v "$1" >/dev/null || { echo "Missing $1; see docs/INSTALLATION.md" >&2; exit 1; }; }
check_tools() {
 for tool in git cargo rustc node npm cc; do need "$tool"; done
 node -e 'const [a,b]=process.versions.node.split(".").map(Number); if(!((a===20&&b>=19)||(a===22&&b>=12)||a>22)){console.error("Node >=22.12 recommended; see installation guide");process.exit(1)}'
 cargo --version; rustc --version; git --version; node --version; npm --version; cc --version | head -n 1
}
configure() {
 export DEVLENS_WEB_DIST="${DEVLENS_WEB_DIST:-$ROOT/apps/web/dist}"
 export DEVLENS_TEMP="${DEVLENS_TEMP:-$ROOT/.devlens-workspaces}"
 if [[ -n ${DEVLENS_ROOT:-} && ! -d $DEVLENS_ROOT ]]; then echo 'DEVLENS_ROOT must be a directory' >&2; exit 1; fi
 mkdir -p -- "$DEVLENS_TEMP"
 probe=$(mktemp -d "$DEVLENS_TEMP/.probe.XXXXXXXX") || { echo 'DEVLENS_TEMP is not writable' >&2; exit 1; }
 rmdir -- "$probe"
}
