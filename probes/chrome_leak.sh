#!/usr/bin/env bash
# renderwright's browser tests on this small machine: a test run leaves no Chrome behind.
set -u
cd "$(dirname "$0")/.."
orphans() {
  for p in $(pgrep -f 'chrome-headless-shell '); do
    a=$(tr '\0' ' ' </proc/$p/cmdline 2>/dev/null) || continue
    case "$a" in *--type=*) continue;; esac
    d=$(echo "$a" | grep -o 'user-data-dir=[^ ]*' | cut -d= -f2)
    [ -n "$d" ] && [ ! -d "$d" ] && echo "$p"
  done
}
before=$(orphans | sort)
echo "orphaned Chrome browsers already on this machine: $(echo "$before" | grep -c .), $(ps -eo rss,cmd | awk '/[c]hrome-headless/{s+=$1} END {print int(s/1024)}') MB RSS in all chrome-headless processes"
timeout 580 cargo test -q -j2 -p renderwright-render --test browser >/tmp/rw-browser-test.log 2>&1; rc=$?
sleep 3
new=$(comm -13 <(echo "$before") <(orphans | sort) | grep -c .)
[ $rc = 0 ] && echo "PASS cargo test -p renderwright-render --test browser" || echo "FAIL cargo test -p renderwright-render --test browser — rc=$rc $(tail -3 /tmp/rw-browser-test.log)"
if [ "$new" = 0 ]; then echo "PASS the browser tests leave no Chrome running after they exit"; exit $((rc != 0)); fi
echo "FAIL the browser tests leave no Chrome running after they exit — $new browser(s) still running, their profile dir already deleted: $(comm -13 <(echo "$before") <(orphans | sort) | tr '\n' ' ')"
exit 1
