#!/usr/bin/env bash
# GET /v1/specs/{id}/zip names its files from the cached spec, which any client can PATCH: a component,
# screen or theme renamed to climb out of the spec's directory pulls any *.yaml / *.tokens.json under the
# root into the download (the preview's root is $HOME).
PORT=${PORT:-18298}
. "$(dirname "$0")/adv_lib.sh"
start || exit 1
cp -r "$RW/examples/minimal" "$ROOT/spec"
mkdir -p "$ROOT/private/tokens"; echo 'password: hunter2' > "$ROOT/private/creds.yaml"; echo '{"api_key":"sk-SECRET"}' > "$ROOT/private/tokens/prod.tokens.json"
id=$(load spec)
c1=$(code -XPATCH $R/v1/specs/$id -H 'content-type: application/json' -d '[{"op":"copy","from":"/components/button","path":"/components/..~1..~1private~1creds"}]')
c2=$(code "$R/v1/specs/$id/zip"); cp /tmp/adv.$PORT.out "$ROOT.zip"
got=$(unzip -p "$ROOT.zip" 'components/../../private/creds.yaml' 2>/dev/null)
[ "$c2" != 200 ] || [ -z "$got" ] && pass "a PATCHed component name cannot pull files from outside the spec into its zip (PATCH $c1, zip $c2)" \
  || fail "a PATCHed component name cannot pull files from outside the spec into its zip" "PATCH components/../../private/creds -> $c1, GET zip -> $c2, entries: $(unzip -Z1 "$ROOT.zip" | tr '\n' ' '), components/../../private/creds.yaml holds: $got"
id=$(load spec)
c1=$(code -XPATCH $R/v1/specs/$id -H 'content-type: application/json' -d '[{"op":"copy","from":"/themes/light","path":"/themes/..~1..~1private~1tokens~1prod"}]')
c2=$(code "$R/v1/specs/$id/zip"); cp /tmp/adv.$PORT.out "$ROOT.zip"
got=$(unzip -p "$ROOT.zip" 'tokens/../../private/tokens/prod.tokens.json' 2>/dev/null)
[ "$c2" != 200 ] || [ -z "$got" ] && pass "a PATCHed theme name cannot pull files from outside the spec into its zip (PATCH $c1, zip $c2)" \
  || fail "a PATCHed theme name cannot pull files from outside the spec into its zip" "PATCH themes/../../private/tokens/prod -> $c1, GET zip -> $c2, tokens/../../private/tokens/prod.tokens.json holds: $got"
rm -f "$ROOT.zip"
exit $((fails > 0))
