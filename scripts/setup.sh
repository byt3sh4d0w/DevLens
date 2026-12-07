#!/usr/bin/env bash
source "$(dirname -- "${BASH_SOURCE[0]}")/common.sh"
check_tools
npm --prefix apps/web ci
npm --prefix apps/web run build
cargo build --locked -p devlens-api "$@"
echo 'Setup complete. Run scripts/start.sh (pass --release for release mode).'
