#!/usr/bin/env bash
# Prints the path of the pinned chrome-headless-shell (or RENDERWRIGHT_CHROME), installing it through Playwright when missing.
set -euo pipefail
if [ -n "${RENDERWRIGHT_CHROME:-}" ]; then echo "$RENDERWRIGHT_CHROME"; exit 0; fi
playwright=1.63.0
build=1243
bin=${PLAYWRIGHT_BROWSERS_PATH:-$HOME/.cache/ms-playwright}/chromium_headless_shell-$build/chrome-headless-shell-linux64/chrome-headless-shell
if [ ! -x "$bin" ]; then
  npx --yes "playwright@$playwright" install chromium-headless-shell >&2
fi
[ -x "$bin" ] || { echo "chrome-headless-shell build $build not found at $bin" >&2; exit 1; }
echo "$bin"
