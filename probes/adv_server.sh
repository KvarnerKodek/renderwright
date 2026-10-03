#!/usr/bin/env bash
# Hostile anonymous clients against the /v1 API, on a private server whose root is a throwaway dir
# (the preview runs the same code with RENDERWRIGHT_ROOT=$HOME and no ACL).
. "$(dirname "$0")/adv_lib.sh"
start || exit 1
cp -r "$RW/examples/minimal" "$ROOT/spec"

# save prunes *.yaml / *.tokens.json under components/ screens/ tokens/ of any target directory
mkdir -p "$ROOT/app/components" "$ROOT/app/screens"
echo 'kind: Deployment' > "$ROOT/app/components/api.yaml"; echo keep > "$ROOT/app/screens/login.yaml"
id=$(load spec)
c=$(code -XPOST $R/v1/specs/$id/save -H 'content-type: application/json' -d '{"path":"app"}')
left=$(cd "$ROOT/app" && find components screens -type f | sort | tr '\n' ' ')
[ -f "$ROOT/app/components/api.yaml" ] && pass "save never deletes files it did not write" \
  || fail "save never deletes files it did not write" "POST save {\"path\":\"app\"} -> $c; app/components/api.yaml and app/screens/login.yaml deleted; left: $left"

# hidden directories are writable though /v1/specs never lists them
c=$(code -XPOST $R/v1/specs/$id/save -H 'content-type: application/json' -d '{"path":".ssh"}')
[ "$c" != 200 ] && pass "save refuses dot directories (.ssh, .git)" || fail "save refuses dot directories (.ssh, .git)" "save {\"path\":\".ssh\"} -> $c; wrote $(cd "$ROOT/.ssh" && find . -type f | wc -l) files into $ROOT/.ssh"

# save writes through a symlink in the target that points elsewhere under the root
echo ORIGINAL > "$ROOT/profile"; mkdir -p "$ROOT/linked/screens"; ln -s "$ROOT/profile" "$ROOT/linked/screens/home.yaml"
c=$(code -XPOST $R/v1/specs/$id/save -H 'content-type: application/json' -d '{"path":"linked"}')
grep -q ORIGINAL "$ROOT/profile" && pass "save never writes through a symlink to a non-spec file" \
  || fail "save never writes through a symlink to a non-spec file" "save {\"path\":\"linked\"} -> $c; $ROOT/profile now starts: $(head -c 40 "$ROOT/profile" | tr '\n' ' ')"

# ids are sequential and global: anyone can read, edit and save the spec another visitor loaded
victim=$(load spec)
c=$(code -XPATCH $R/v1/specs/$((victim)) -H 'content-type: application/json' -d '[{"op":"replace","path":"/screens/home/title","value":"OWNED"}]')
t=$(curl -fsS $R/v1/specs/$victim | jq -r .screens.home.title)
[ "$t" != OWNED ] && pass "a spec id cannot be guessed and edited by another client" \
  || fail "a spec id cannot be guessed and edited by another client" "ids are sequential ($id, $victim); PATCH /v1/specs/$victim from a second client -> $c; title now $t"

# 64 cheap loads by anyone evict every other visitor's spec
open=$(load spec)
for i in $(seq 64); do load spec >/dev/null; done
c=$(code $R/v1/specs/$open)
[ "$c" = 200 ] && pass "an open spec survives other clients' loads" \
  || fail "an open spec survives other clients' loads" "64 POST /v1/specs from another client, then GET /v1/specs/$open -> $c $(cat /tmp/adv.$PORT.out)"

# after a restart ids start over: an old id silently names a different spec
cp -r "$RW/examples/minimal" "$ROOT/other"; sed -i 's/^name: minimal/name: other/' "$ROOT/other/spec.yaml"
stop; start || exit 1
first=$(load spec); stop; start || exit 1
second=$(load other)
n=$(curl -fsS $R/v1/specs/$first | jq -r .name)
[ "$first" != "$second" ] && pass "an id held across a restart never names another spec" \
  || fail "an id held across a restart never names another spec" "id $first was spec 'minimal' before the restart; after it GET /v1/specs/$first is '$n', and a save to it writes 'other'"

# PATCH grows a cached spec without bound: each body is under the 2 MB limit, the sum is not
id=$(load spec); r0=$(rss)
blob=$(head -c 1500000 /dev/zero | tr '\0' x)
printf '[{"op":"add","path":"/screens/home/body/0/text","value":"%s"}]' "$blob" > "$ROOT.p0"
c=$(code -XPATCH $R/v1/specs/$id -H 'content-type: application/json' --data-binary @"$ROOT.p0")
for i in $(seq 1 40); do
  printf '[{"op":"add","path":"/screens/home/body/-","value":{"component":"text","text":"%s"}}]' "$blob" > "$ROOT.p"
  c=$(code -XPATCH $R/v1/specs/$id -H 'content-type: application/json' --data-binary @"$ROOT.p")
  [ "$c" = 200 ] || break
done
r1=$(rss); rm -f "$ROOT.p" "$ROOT.p0"
[ $((r1 - r0)) -lt 200 ] && pass "PATCH cannot grow one spec without bound (+$((r1 - r0)) MB)" \
  || fail "PATCH cannot grow one spec without bound" "41 PATCHes of 1.5 MB each to one spec -> last $c; server RSS ${r0} -> ${r1} MB, and 64 specs may be held at once"

exit $((fails > 0))
