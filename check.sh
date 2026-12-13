#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
node tools/check-repository.mjs
node --test tools/studio/serve.test.mjs tools/flutter/tokens.test.mjs
npm --prefix tools/review ci --no-audit --no-fund
export NODE_PATH="$PWD/tools/review/node_modules"
npm --prefix tools/report ci --no-audit --no-fund
npm --prefix tools/report test
RENDERWRIGHT_CHROME=${RENDERWRIGHT_CHROME:-$(tools/chromium.sh)}
export RENDERWRIGHT_CHROME
tests=(cargo test --locked -j 2 --workspace -- --test-threads=1)
if command -v setsid >/dev/null 2>&1; then
  setsid "${tests[@]}" &
  test_group=$!
  trap 'kill -- -"$test_group" 2>/dev/null || true' EXIT
  wait "$test_group"
  trap - EXIT
else
  # macOS does not ship setsid. Keep Cargo in the foreground process group.
  "${tests[@]}"
fi
cd viewer
npm ci --no-audit --no-fund
npx vitest run --maxWorkers=2
npm run build
