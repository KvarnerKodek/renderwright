#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
export RENDERWRIGHT_ROOT="${RENDERWRIGHT_ROOT:-$PWD/fixtures/application}"
export RENDERWRIGHT_ADDR="${RENDERWRIGHT_ADDR:-127.0.0.1:8097}"
export RENDERWRIGHT_VIEWER="$PWD/viewer/dist"
unset RENDERWRIGHT_ALLOW_SAVE
[ -d viewer/node_modules ] || npm --prefix viewer ci --no-audit --no-fund
npm --prefix viewer run build
cargo build --locked --release -p renderwright-server
RENDERWRIGHT_CHROME="$(tools/chromium.sh)"
export RENDERWRIGHT_CHROME
exec target/release/renderwright-server
