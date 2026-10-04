#!/usr/bin/env bash
# The /v1 API as the preview exposes it: bad input, trust boundary, load.
set -u
cd "$(dirname "$0")/.."
R=${PREVIEW:-http://localhost:8097}
T=rwprobe-tmp
ROOT=${RENDERWRIGHT_ROOT:-$HOME}
fails=0
pass() { echo "PASS $1"; }
fail() { echo "FAIL $1 — $2"; fails=$((fails+1)); }
expect() { [ "$2" = "$3" ] && pass "$1" || fail "$1" "want $3, got $2"; }
load() { curl -sS -o /tmp/rwp.out -w '%{http_code}' -XPOST "$R/v1/specs" -H 'content-type: application/json' -d "{\"path\":\"$1\"}"; }
cleanup() { rm -rf "$ROOT/$T" /tmp/rw-outside /tmp/rw-secret.yaml; }
trap cleanup EXIT
cleanup; mkdir -p "$ROOT/$T"

expect "health answers" "$(curl -sS -o /dev/null -w '%{http_code}' $R/v1/health)" 200
for p in '../' '/etc' '..' 'jinni/../../etc' '/home/dev/jinni/design' 'jinni/design/../../renderwright/examples/minimal'; do
  expect "load refuses path outside the root: $p" "$(load "$p")" 400
done
cp -r examples/minimal /tmp/rw-outside; ln -s /tmp/rw-outside "$ROOT/$T/dirlink"
expect "load refuses a symlinked dir that leaves the root" "$(load $T/dirlink)" 400
cp -r examples/minimal "$ROOT/$T/toctou"
id=$(curl -fsS -XPOST $R/v1/specs -H 'content-type: application/json' -d "{\"path\":\"$T/toctou\"}" | jq -r .id)
echo SECRET-OUTSIDE > /tmp/rw-secret.yaml; ln -sf /tmp/rw-secret.yaml "$ROOT/$T/toctou/components/card.yaml"
code=$(curl -sS -o /tmp/rwp.zip -w '%{http_code}' "$R/v1/specs/$id/zip")
[ "$code" != 200 ] || ! unzip -p /tmp/rwp.zip | grep -q SECRET-OUTSIDE && pass "zip never includes a file swapped for a symlink out of the root" || fail "zip symlink swap" "secret leaked"

expect "malformed JSON body is a 400" "$(curl -sS -o /dev/null -w '%{http_code}' -XPOST $R/v1/specs -H 'content-type: application/json' -d '{bad')" 400
expect "huge body is refused, not buffered" "$(head -c 50000000 /dev/zero | tr '\0' a | curl -sS -o /dev/null -w '%{http_code}' -XPOST $R/v1/specs -H 'content-type: application/json' --data-binary @-)" 413
id=$(curl -fsS -XPOST $R/v1/specs -H 'content-type: application/json' -d '{"path":"jinni/design"}' | jq -r .id)
expect "unknown spec id is a 404" "$(curl -sS -o /dev/null -w '%{http_code}' $R/v1/specs/999999/validate)" 404
for q in 'screen=nope&breakpoint=desktop&theme=light' 'screen=home&breakpoint=huge&theme=light' 'screen=home&breakpoint=desktop&theme=sepia' 'screen=../../etc/passwd&breakpoint=desktop&theme=light'; do
  expect "render rejects $q" "$(curl -sS -o /dev/null -w '%{http_code}' "$R/v1/specs/$id/render?format=html&$q")" 404
done
expect "render rejects an unknown format" "$(curl -sS -o /dev/null -w '%{http_code}' "$R/v1/specs/$id/render?format=gif&screen=home&breakpoint=desktop&theme=light")" 400

codes=$(seq 40 | xargs -P 20 -I{} curl -sS -o /dev/null -w '%{http_code}\n' "$R/v1/specs/$id/render?format=html&screen=invoke-project-map&breakpoint=phone&theme=dark" | sort -u | tr '\n' ' ')
expect "40 concurrent renders all succeed" "$codes" "200 "
a=$(curl -sS "$R/v1/specs/$id/render?format=html&screen=home&breakpoint=desktop&theme=light" | sha256sum)
b=$(curl -sS "$R/v1/specs/$id/render?format=html&screen=home&breakpoint=desktop&theme=light" | sha256sum)
expect "render is deterministic" "$a" "$b"

expect "PNG render works in the preview" "$(curl -sS -o /dev/null -w '%{http_code}' "$R/v1/specs/$id/render?format=png&screen=home&breakpoint=phone&theme=light")" 200
expect "export (with measured issues) works in the preview" "$(curl -sS -o /dev/null -w '%{http_code}' "$R/v1/specs/$id/export?screen=home&breakpoint=desktop&theme=light&issues_only=true")" 200

mid=$(curl -fsS -XPOST $R/v1/specs -H 'content-type: application/json' -d '{"path":"renderwright/examples/minimal"}' | jq -r .id)
mkdir -p "$ROOT/$T/not-a-spec"; echo keep > "$ROOT/$T/not-a-spec/sentinel.txt"
code=$(curl -sS -o /dev/null -w '%{http_code}' -XPOST "$R/v1/specs/$mid/save" -H 'content-type: application/json' -d "{\"path\":\"$T/not-a-spec\"}")
[ "$code" != 200 ] && pass "save refuses to write a spec into a directory that is not one" || fail "save writes into any directory under the configured root from the public preview" "POST /v1/specs/$mid/save {\"path\":\"$T/not-a-spec\"} -> $code; wrote: $(cd "$ROOT/$T/not-a-spec" && find . -type f | sort | tr '\n' ' ')"
code=$(curl -sS -o /dev/null -w '%{http_code}' -XPOST "$R/v1/specs/$mid/save" -H 'content-type: application/json' -d "{\"path\":\"$T/new/deep/dir\"}")
[ "$code" != 200 ] && pass "save refuses to create new directories anywhere under the configured root" || fail "save creates directories anywhere under the configured root" "-> $code; $(find "$ROOT/$T/new" -type f | wc -l) files written"

pid=$(pgrep -f 'target/(debug|release)/renderwright-server' | head -1)
loads() { for i in $(seq $1); do curl -fsS -o /dev/null -XPOST $R/v1/specs -H 'content-type: application/json' -d '{"path":"jinni/design"}'; done; }
loads 1500; rss0=$(awk '/VmRSS/{print $2}' /proc/$pid/status)
loads 600; rss1=$(awk '/VmRSS/{print $2}' /proc/$pid/status)
grow=$(( (rss1 - rss0) / 1024 ))
[ $grow -lt 10 ] && pass "memory stays bounded under repeated loads: +${grow} MB over 600 loads after warm-up" || fail "memory grows with every load" "RSS ${rss0} kB -> ${rss1} kB over 600 loads"

exit $((fails > 0))
