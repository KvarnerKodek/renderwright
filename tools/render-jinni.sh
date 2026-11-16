#!/usr/bin/env bash
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
jinni=${JINNI:-$root/../jinni}
bin=${RENDERWRIGHT_BIN:-$root/target/release/renderwright}
export RENDERWRIGHT_DESIGN_SYSTEMS=${RENDERWRIGHT_DESIGN_SYSTEMS:-$root/design-systems}
[ -x "$bin" ] || cargo build --release -p renderwright-cli --manifest-path "$root/Cargo.toml"

for page in \
  spec-core-architecture/index \
  spec-core-implementation/index \
  board-prototype/implementation \
  board-prototype/graph-implementation \
  company-spec-prototype/dist/implementation; do
  "$bin" html "$jinni/output/$page.renderwright" home --theme light --breakpoint web -o "$jinni/output/$page.html"
done
