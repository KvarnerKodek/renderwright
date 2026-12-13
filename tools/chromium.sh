#!/usr/bin/env bash
# Prints the path of the pinned chrome-headless-shell (or RENDERWRIGHT_CHROME), installing it through Playwright when missing.
set -euo pipefail
if [ -n "${RENDERWRIGHT_CHROME:-}" ]; then
  [ -x "$RENDERWRIGHT_CHROME" ] || { echo "RENDERWRIGHT_CHROME is not executable: $RENDERWRIGHT_CHROME" >&2; exit 1; }
  printf '%s\n' "$RENDERWRIGHT_CHROME"
  exit 0
fi
playwright=1.63.0
build=1243
case "$(uname -s)-$(uname -m)" in
  Darwin-arm64)
    cache=${PLAYWRIGHT_BROWSERS_PATH:-$HOME/Library/Caches/ms-playwright}
    plat=mac-arm64
    ;;
  Darwin-*)
    cache=${PLAYWRIGHT_BROWSERS_PATH:-$HOME/Library/Caches/ms-playwright}
    plat=mac-x64
    ;;
  *)
    cache=${PLAYWRIGHT_BROWSERS_PATH:-$HOME/.cache/ms-playwright}
    plat=linux64
    ;;
esac
bin="$cache/chromium_headless_shell-$build/chrome-headless-shell-$plat/chrome-headless-shell"
if [ ! -x "$bin" ]; then
  npx --yes "playwright@$playwright" install chromium-headless-shell >&2
fi
[ -x "$bin" ] || { echo "chrome-headless-shell build $build not found at $bin" >&2; exit 1; }
printf '%s\n' "$bin"
