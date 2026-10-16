#!/usr/bin/env bash
# The preview after its server dies: the prototype supervisor brings it back and the viewer works again.
set -u
R=${PREVIEW:-http://localhost:8097}
fails=0
pass() { echo "PASS $1"; }
fail() { echo "FAIL $1 — $2"; fails=$((fails+1)); }
pid=$(pgrep -f 'target/(debug|release)/renderwright-server' | head -1)
[ -n "$pid" ] || { fail "server is running" "no renderwright-server process"; exit 1; }
kill "$pid"
start=$(date +%s); up=""
while [ $(( $(date +%s) - start )) -lt 400 ]; do
  curl -fsS -m2 $R/v1/health >/dev/null 2>&1 && { up=$(( $(date +%s) - start )); break; }
  sleep 3
done
[ -n "$up" ] && pass "preview answers health again ${up}s after its server was killed" || { fail "preview comes back after its server dies" "no health within 400s"; exit 1; }
[ "$up" -le 60 ] && pass "preview is back within 60s" || fail "preview is back within 60s" "took ${up}s (the restart reruns npm ci, a vite build and a cargo build)"
new=$(pgrep -f 'target/(debug|release)/renderwright-server' | head -1)
[ "$new" != "$pid" ] && pass "a new server process serves it" || fail "new server process" "same pid"
id=$(curl -fsS -XPOST $R/v1/specs -H 'content-type: application/json' -d '{"path":"jinni/design"}' | jq -r .id)
curl -fsS "$R/v1/specs/$id/render?format=html&screen=home&breakpoint=desktop&theme=light" | grep '<html' >/dev/null && pass "renders work after the restart" || fail "renders after restart" "no html"
curl -fsS "$R/?spec=jinni/design" | grep -i '<html' >/dev/null && pass "viewer is served after the restart" || fail "viewer after restart" "no html"
exit $((fails > 0))
