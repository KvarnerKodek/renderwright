#!/usr/bin/env bash
# Chrome's lifecycle under a private server: a server stopped by a signal, clients that hang up
# mid-render, and a missing browser binary.
. "$(dirname "$0")/adv_lib.sh"
CHROME=$(bash "$RW/tools/chromium.sh")
export TMPDIR=$ROOT.tmp; mkdir -p "$TMPDIR"
cp -r "$RW/examples/minimal" "$ROOT/spec"
mine() { for p in $(pgrep -f "user-data-dir=$TMPDIR/renderwright-"); do tr '\0' ' ' </proc/$p/cmdline 2>/dev/null | grep -q -- '--type=' || echo $p; done; }
png() { code "$R/v1/specs/$1/render?format=png&screen=home&breakpoint=desktop&theme=light"; }

# a server stopped with SIGTERM (systemd, docker stop, a deploy) or SIGKILL leaves its browsers running
for sig in TERM KILL; do
  start env RENDERWRIGHT_CHROME="$CHROME" || exit 1
  id=$(load spec); c=$(png $id)
  before=$(mine | wc -l); kill -$sig $SPID; wait $SPID 2>/dev/null; SPID=; sleep 2
  left=$(mine)
  [ -z "$left" ] && pass "SIG$sig to the server leaves no Chrome behind" \
    || fail "SIG$sig to the server leaves no Chrome behind" "render -> $c with $before browser(s); after kill -$sig, $(echo $left | wc -w) still run with ppid $(ps -o ppid= -p $(echo $left | cut -d' ' -f1)) and $(for p in $left; do awk '/VmRSS/{s+=$2} END{printf "%d", s/1024}' /proc/$p/status; done) MB RSS"
  for p in $(pgrep -f "user-data-dir=$TMPDIR/renderwright-"); do kill -9 $p 2>/dev/null; done
done

# clients that hang up mid-render: every abandoned page stays open in the browser
start env RENDERWRIGHT_CHROME="$CHROME" || exit 1
id=$(load spec); png $id >/dev/null
tabs() { for d in "$TMPDIR"/renderwright-$SPID-*; do p=$(head -1 "$d/DevToolsActivePort" 2>/dev/null) && curl -fsS http://127.0.0.1:$p/json/list | jq '[.[]|select(.type=="page")]|length'; done | awk '{s+=$1} END{print s+0}'; }
t0=$(tabs)
for i in $(seq 40); do curl -sS -o /dev/null --max-time 0.03 "$R/v1/specs/$id/render?format=png&screen=home&breakpoint=desktop&theme=light" 2>/dev/null & done; wait
sleep 3; t1=$(tabs); c=$(png $id)
[ "$t1" -le 4 ] && pass "abandoned renders leave no open pages ($t0 -> $t1)" \
  || fail "abandoned renders leave no open pages" "40 PNG requests that hang up after 30 ms: open pages $t0 -> $t1 (pool keeps 2 idle per process); next render -> $c"
stop

# a missing browser binary: what the client gets, and whether the server retries the launch every time
start env RENDERWRIGHT_CHROME=/nonexistent/chrome || exit 1
id=$(load spec); c=$(png $id); body=$(cat /tmp/adv.$PORT.out)
[ "$c" = 503 ] && pass "a missing browser binary answers 503" || fail "a missing browser binary answers 503 like an unset one" "-> $c $body"
stop
rm -rf "$TMPDIR"
exit $((fails > 0))
