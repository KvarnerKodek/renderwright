#!/usr/bin/env bash
# Runs every probe against the running preview; restart.sh last, since it kills the server.
cd "$(dirname "$0")"
export RENDERWRIGHT_ROOT=${RENDERWRIGHT_ROOT:-"$HOME/.local/share/renderwright/specs"}
rc=0
echo "== api.sh"; bash api.sh || rc=1
echo "== viewer.mjs"; node viewer.mjs || rc=1
echo "== chrome_leak.sh"; bash chrome_leak.sh || rc=1
echo "== restart.sh"; bash restart.sh || rc=1
exit $rc
