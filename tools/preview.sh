#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
root=${RENDERWRIGHT_ROOT:-"$HOME/.local/share/renderwright/specs"}

if [ ! -d viewer/node_modules ]; then
  npm --prefix viewer ci --no-audit --no-fund
fi
npm --prefix viewer run build
CARGO_PROFILE_RELEASE_DEBUG=0 cargo build --locked --release -p renderwright-server

mkdir -p "$root/renderwright/examples"
rsync -a --delete examples/ "$root/renderwright/examples/"
if [ -d ../jinni/design ]; then
  mkdir -p "$root/jinni"
  rsync -a --delete ../jinni/design/ "$root/jinni/design/"
fi

export RENDERWRIGHT_ROOT="$root"
export RENDERWRIGHT_CHROME="$(tools/chromium.sh)"
export RENDERWRIGHT_VIEWER="$PWD/viewer/dist"
unset RENDERWRIGHT_ALLOW_SAVE
exec target/release/renderwright-server
