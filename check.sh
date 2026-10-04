#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
RENDERWRIGHT_CHROME=${RENDERWRIGHT_CHROME:-$(tools/chromium.sh)}
export RENDERWRIGHT_CHROME
setsid cargo test --locked -j 2 --workspace -- --test-threads=1 &
test_group=$!
trap 'kill -- -"$test_group" 2>/dev/null || true' EXIT
wait "$test_group"
cd viewer
npm ci --no-audit --no-fund
npx vitest run --maxWorkers=2
npm run build
