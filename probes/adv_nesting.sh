#!/usr/bin/env bash
# Deeply nested nodes built up by anonymous PATCHes, each body within serde_json's nesting limit.
. "$(dirname "$0")/adv_lib.sh"
start || exit 1
cp -r "$RW/examples/minimal" "$ROOT/spec"
# deep nesting: each PATCH nests 50 more levels under the last (one body stays under serde_json's 128 limit)
id=$(load spec)
path=/screens/home/body
op='"path":"/screens/home/body/-"'
for i in $(seq 1 200); do
  v='{"component":"stack"}'
  for j in $(seq 49); do v="{\"component\":\"stack\",\"children\":[$v]}"; done
  [ $i = 1 ] && val=$v || val="[$v]"
  c=$(code -XPATCH $R/v1/specs/$id -H 'content-type: application/json' -d "[{\"op\":\"add\",$op,\"value\":$val}]")
  [ "$c" = 200 ] || break
  [ $i = 1 ] && path=/screens/home/body/1 || path=$path/children/0
  path="$path$(printf '/children/0%.0s' $(seq 49))"; op="\"path\":\"$path/children\""
  curl -sS -o /dev/null "$R/v1/specs/$id/validate"; curl -sS -o /dev/null "$R/v1/specs/$id/render?format=html&screen=home&breakpoint=desktop&theme=light"
  if ! alive; then break; fi
done
alive && pass "deeply nested nodes do not crash the server (stopped at depth $((i*50)), last $c)" \
  || fail "deeply nested nodes do not crash the server" "PATCH #$i (depth ~$((i*50))) -> $c; server died: $(grep -m1 -E 'overflow|panick' "$ROOT.log")"
exit $((fails > 0))
