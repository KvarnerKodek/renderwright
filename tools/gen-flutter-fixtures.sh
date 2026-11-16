#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
bin="$root/target/release/renderwright"
out="$root/flutter/renderwright_flutter/test/fixtures"
mkdir -p "$out"
[ -x "$bin" ] || cargo build --release -p renderwright-cli --manifest-path "$root/Cargo.toml"
for spec in design-systems/korsar examples/korsar-docs examples/harbor examples/minimal; do
  "$bin" bundle "$root/$spec" -o "$out/$(basename "$spec").json"
done
