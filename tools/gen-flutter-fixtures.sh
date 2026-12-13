#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
bin="${RENDERWRIGHT_BIN:-$root/target/release/renderwright}"
out="$root/flutter/renderwright_flutter/test/fixtures"
mkdir -p "$out"
[ -x "$bin" ] || cargo build --release -p renderwright-cli --manifest-path "$root/Cargo.toml"
for spec in fixtures/design-systems/base fixtures/documents/report fixtures/application/layout fixtures/application/minimal; do
  "$bin" bundle "$root/$spec" -o "$out/$(basename "$spec").json"
done

RENDERWRIGHT_BIN="$bin" node "$root/tools/flutter-parity.mjs"
