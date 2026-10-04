#!/usr/bin/env bash
# Shared by the adv_* probes: a private debug renderwright-server on its own port with a throwaway root.
set -u
RW=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
PORT=${PORT:-18297}
R=http://127.0.0.1:$PORT
ROOT=$(mktemp -d "$HOME/rwprobe-adv-XXXX")
BIN=$ROOT.bin
fails=0
pass() { echo "PASS $1"; }
fail() { echo "FAIL $1 — $2"; fails=$((fails+1)); }
SPID=
start() {
  local built=$RW/target/debug/renderwright-server
  if [ ! -x "$built" ] || [ -n "$(find "$RW/crates" "$RW/Cargo.lock" -newer "$built" -type f -path "*/src/*" -o -newer "$built" -name Cargo.toml | head -1)" ]; then
    (cd "$RW" && cargo build -q -j2 -p renderwright-server) || return 1
  fi
  [ -x "$BIN" ] || cp "$built" "$BIN"
  RENDERWRIGHT_ROOT=$ROOT RENDERWRIGHT_ADDR=127.0.0.1:$PORT "$@" "$BIN" >"$ROOT.log" 2>&1 &
  SPID=$!
  for _ in $(seq 100); do curl -fsS -o /dev/null $R/v1/health 2>/dev/null && return 0; sleep 0.1; done
  echo "server did not start"; cat "$ROOT.log"; return 1
}
stop() { [ -n "$SPID" ] && kill "$SPID" 2>/dev/null; wait "$SPID" 2>/dev/null; SPID=; }
alive() { [ -n "$SPID" ] && kill -0 "$SPID" 2>/dev/null; }
rss() { awk '/VmRSS/{print int($2/1024)}' /proc/$SPID/status; }
load() { curl -fsS -XPOST $R/v1/specs -H 'content-type: application/json' -d "{\"path\":\"$1\"}" | jq -r .id; }
code() { curl -sS -o /tmp/adv.$PORT.out -w '%{http_code}' "$@"; }
cleanup() { stop; rm -rf "$ROOT" "$ROOT.log" "$BIN"; }
trap cleanup EXIT
