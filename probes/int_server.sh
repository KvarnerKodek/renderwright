#!/usr/bin/env bash
# Integration seams of the /v1 API on this branch's server code (own debug server on :18397, a temp
# copy of jinni/design under $HOME): phase 23's merged GET vs PATCH/save/MCP, phase 22's zip vs
# PATCH, openapi.json vs routes, and phase 18's select on every invoke-project-* screen.
set -u
cd "$(dirname "$0")/.."
RW=$PWD; R=http://127.0.0.1:18397; T="$HOME/int-probe-$$"
fails=0
pass() { echo "PASS $1"; }
fail() { echo "FAIL $1 — $2"; fails=$((fails+1)); }
cargo build -q -j2 -p renderwright-server || { echo "FAIL build"; exit 1; }
mkdir -p "$T/jinni" && cp -r ../jinni/design "$T/jinni/"
RENDERWRIGHT_ROOT="$T" RENDERWRIGHT_ADDR=127.0.0.1:18397 target/debug/renderwright-server >"$T.log" 2>&1 &
pid=$!
trap 'kill $pid 2>/dev/null; rm -rf "$T" "$T.log"' EXIT
for i in $(seq 50); do curl -fsS -o /dev/null $R/v1/health 2>/dev/null && break; sleep 0.2; done
load() { curl -fsS -XPOST $R/v1/specs -H 'content-type: application/json' -d "{\"path\":\"$1\"}" | jq -r .id; }
patch() { curl -sS -o "$T/patch.out" -w '%{http_code}' -XPATCH "$R/v1/specs/$1" -H 'content-type: application/json' -d "$2"; }
id=$(load jinni/design)

# 1. GET's themes are layered over base; PATCH applies to the unlayered form. A path read from GET
#    (what the MCP `get` tool says "edit patches") does not exist for PATCH.
curl -fsS "$R/v1/specs/$id" > "$T/get.json"
key=$(jq -r '.themes.light | keys[] | select(startswith("$") | not)' "$T/get.json" | while read k; do jq -e --arg k "$k" '.themes.light | has($k)' "$T/get.json" >/dev/null && ! jq -e --arg k "$k" 'has($k)' "$T/jinni/design/tokens/light.tokens.json" >/dev/null && { echo "$k"; break; }; done)
leaf=$(jq -r --arg k "$key" '.themes.light[$k] | paths(type == "object" and has("$value")) | map(tostring) | join("/")' "$T/get.json" | head -1)
ptr="/themes/light/$key/$leaf/\$value"
val=$(jq -c --arg k "$key" ".themes.light[\$k] | getpath(\"$leaf\" | split(\"/\")) | .\"\$value\"" "$T/get.json")
code=$(patch "$id" "[{\"op\":\"test\",\"path\":\"$ptr\",\"value\":$val}]")
[ "$code" = 200 ] && pass "a JSON Patch `test` of a value GET /v1/specs/{id} shows ($ptr = $val) applies" \
  || fail "a path GET /v1/specs/{id} returns is not patchable" "PATCH test $ptr (value $val as GET shows it) -> $code $(cat "$T/patch.out")"
code=$(patch "$id" "[{\"op\":\"replace\",\"path\":\"$ptr\",\"value\":$val}]")
[ "$code" = 200 ] && pass "PATCH replace at a GET path applies" || fail "PATCH replace of a token GET shows in themes.light" "-> $code $(cat "$T/patch.out")"
code=$(patch "$id" '[]')
a=$(jq -S .themes.light "$T/get.json" | sha256sum); b=$(jq -S .themes.light "$T/patch.out" | sha256sum)
[ "$a" = "$b" ] && pass "PATCH answers the same JSON form GET does" \
  || fail "PATCH [] answers a different spec form than GET" "themes.light keys GET: $(jq -c '.themes.light|keys' "$T/get.json") PATCH: $(jq -c '.themes.light|keys' "$T/patch.out")"

# 2. Read-modify-write with the merged form (MCP get /themes/light, edit replace /themes/light):
#    saving it copies every base token into light.tokens.json, so later base edits no longer reach light.
id2=$(load jinni/design)
light=$(jq -c '.themes.light' "$T/get.json")
code=$(patch "$id2" "[{\"op\":\"replace\",\"path\":\"/themes/light\",\"value\":$light}]")
cp -r "$T/jinni/design" "$T/rmw"
curl -sS -o /dev/null -XPOST "$R/v1/specs/$id2/save" -H 'content-type: application/json' -d '{"path":"rmw"}'
before=$(jq '[paths(type=="object" and has("$value"))]|length' "$T/jinni/design/tokens/light.tokens.json")
after=$(jq '[paths(type=="object" and has("$value"))]|length' "$T/rmw/tokens/light.tokens.json")
[ "$before" = "$after" ] && pass "writing back themes.light as GET shows it keeps light.tokens.json's own tokens" \
  || fail "writing back themes.light as GET returns it copies base into light.tokens.json" "PATCH replace /themes/light <GET value> -> $code; save; light.tokens.json tokens $before -> $after; git diff --stat: $(git -C "$T" diff --no-index --shortstat jinni/design/tokens/light.tokens.json rmw/tokens/light.tokens.json)"

# 3. A no-op load -> save round trip leaves every file byte-identical (else the generated stamp goes stale).
id3=$(load jinni/design); cp -r "$T/jinni/design" "$T/noop"
curl -sS -o /dev/null -XPOST "$R/v1/specs/$id3/save" -H 'content-type: application/json' -d '{"path":"noop"}'
d=$(diff -rq "$T/jinni/design" "$T/noop" | grep -v '^Only in .*fixture' )
[ -z "$d" ] && pass "load -> save without edits rewrites every spec file byte-for-byte" || fail "a no-op save rewrites spec files" "$(echo "$d" | head -5 | tr '\n' ';')"

# 4. Zip after an edit: the zip reads the manifest from memory but files from disk.
id4=$(load jinni/design)
patch "$id4" '[{"op":"add","path":"/components/probe_new","value":{"primitive":"text"}}]' >/dev/null
code=$(curl -sS -o "$T/z.out" -w '%{http_code}' "$R/v1/specs/$id4/zip")
[ "$code" = 200 ] && pass "zip after PATCH adding a component" || fail "Download .zip fails once the spec was edited (manifest from memory, files from disk)" "PATCH add /components/probe_new -> 200; GET zip -> $code $(head -c 200 "$T/z.out")"
id5=$(load jinni/design)
patch "$id5" '[{"op":"replace","path":"/name","value":"edited"}]' >/dev/null
curl -sS -o "$T/z2.zip" "$R/v1/specs/$id5/zip"
n=$(unzip -p "$T/z2.zip" spec.yaml | head -1)
[ "$n" = "name: edited" ] && pass "zip holds the edited spec" || fail "zip holds the files on disk, not the spec as edited and rendered" "PATCH /name=edited; zip spec.yaml first line: '$n'"

# 5. openapi.json committed in viewer/ vs the server's own document and its routes.
curl -fsS $R/v1/openapi.json | jq -S '.paths|to_entries|map({k:.key,m:(.value|keys)})' > "$T/live.json"
jq -S '.paths|to_entries|map({k:.key,m:(.value|keys)})' viewer/openapi.json > "$T/file.json"
d=$(diff "$T/file.json" "$T/live.json")
[ -z "$d" ] && pass "viewer/openapi.json lists the same paths and methods as the server" || fail "viewer/openapi.json differs from the server's routes" "$(echo "$d" | head -6 | tr '\n' ' ')"
bad=""
for p in $(jq -r '.paths|keys[]' viewer/openapi.json); do
  u=$(echo "$p" | sed "s/{id}/$id/; s/{name}/nope/")
  for m in $(jq -r --arg p "$p" '.paths[$p]|keys[]' viewer/openapi.json); do
    c=$(curl -sS -o /dev/null -w '%{http_code}' -X "${m^^}" "$R$u" -H 'content-type: application/json' -d '{}')
    [ "$c" = 405 ] || [ "$c" = 404 -a "$p" != "/v1/fonts/{name}" -a "$p" != "/v1/specs/{id}" ] && bad="$bad ${m^^} $p->$c"
  done
done
[ -z "$bad" ] && pass "every openapi path+method is routed" || fail "openapi lists routes the server does not answer" "$bad"
c=$(curl -sS -o /dev/null -w '%{http_code}' "$R/api/specs")
pass "legacy /api/specs (phase 14 name) answers $c on this server (renamed to /v1/specs in phase 15)"

# 6. select: every invoke-project-<tab> screen marks exactly its own tab active, at every breakpoint.
wrong=""
for s in $(jq -r '.screens|keys[]' "$T/get.json" | grep '^invoke-project-'); do
  tab=${s#invoke-project-}
  for bp in phone tablet desktop; do
    html=$(curl -fsS "$R/v1/specs/$id/render?format=html&screen=$s&breakpoint=$bp&theme=light")
    act=$(echo "$html" | python3 -c '
import sys,re,html
from html.parser import HTMLParser
class P(HTMLParser):
    def __init__(s): super().__init__(); s.stack=[]; s.out=[]
    def handle_starttag(s,t,a):
        a=dict(a); act=a.get("role")=="tab" and a.get("aria-selected")=="true"
        s.stack.append([t,act,""])
    def handle_endtag(s,t):
        while s.stack:
            e=s.stack.pop()
            if s.stack: s.stack[-1][2]+=e[2]
            if e[1]: s.out.append(e[2].strip())
            if e[0]==t: break
    def handle_data(s,d):
        if s.stack: s.stack[-1][2]+=d
p=P(); p.feed(sys.stdin.read()); print("|".join(p.out))')
    [ "${act,,}" = "$tab" ] || wrong="$wrong $s@$bp:[$act]"
  done
done
[ -z "$wrong" ] && pass "each invoke-project-<tab> screen marks only its own tab active at phone/tablet/desktop" || fail "wrong project tab marked active" "$wrong"
sel=$(jq -c '.screens["invoke-project-plan"] | [paths(type=="object" and has("select"))][0] | map(tostring) | join("/")' "$T/get.json" | tr -d '"')
id6=$(load jinni/design)
code=$(patch "$id6" "[{\"op\":\"replace\",\"path\":\"/screens/invoke-project-plan/$sel/select\",\"value\":\"tab-nope\"}]")
v=$(curl -fsS "$R/v1/specs/$id6/validate" | jq -c .errors)
r=$(curl -sS -o /dev/null -w '%{http_code}' "$R/v1/specs/$id6/render?format=html&screen=invoke-project-plan&breakpoint=desktop&theme=light")
echo "$v" | grep -q 'tab-nope' && [ "$r" = 422 ] && pass "an unknown select value fails validate and render (render $r): $(echo "$v" | head -c 160)" || fail "an unknown select value is accepted" "patch $code; validate $v; render $r"
exit $((fails > 0))
