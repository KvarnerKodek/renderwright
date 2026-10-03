#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
RENDERWRIGHT_CHROME=${RENDERWRIGHT_CHROME:-$(tools/chromium.sh)}
export RENDERWRIGHT_CHROME
cargo test --locked -j 1 --workspace -- --test-threads=1
cd viewer
npm ci --no-audit --no-fund
npx vitest run --maxWorkers=2
npm run build
