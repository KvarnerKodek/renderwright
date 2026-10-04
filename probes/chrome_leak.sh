#!/usr/bin/env bash
# renderwright's checks on this small machine: a finished check leaves no Chrome behind.
# Each target alone (browser, export, issues, poster) left none when run here; the browsers counted
# below were left by full `bash check.sh` runs, whose profile dirs (check-*) are already deleted.
set -u
orphans() {
  for p in $(pgrep -f 'chrome-headless-shell '); do
    a=$(tr '\0' ' ' </proc/$p/cmdline 2>/dev/null) || continue
    case "$a" in *--type=*) continue;; esac
    d=$(echo "$a" | grep -o 'user-data-dir=[^ ]*' | cut -d= -f2)
    [ -n "$d" ] && [ ! -d "$d" ] && echo "$p $d"
  done
}
all=$(orphans)
checks=$(echo "$all" | grep -c '/check-[0-9]*/renderwright-')
mb=$(for p in $(pgrep -f 'chrome-headless-shell'); do d=$(tr '\0' ' ' </proc/$p/cmdline 2>/dev/null | grep -o 'user-data-dir=[^ ]*/check-[0-9]*/'); [ -n "$d" ] && [ ! -d "${d#user-data-dir=}" ] && awk '/VmRSS/{print $2}' /proc/$p/status; done | awk '{s+=$1} END {print int(s/1024)}')
if [ "$checks" = 0 ]; then echo "PASS no Chrome is left running by a finished renderwright check"; exit 0; fi
echo "FAIL no Chrome is left running by a finished renderwright check — $checks orphaned browsers (at least ${mb} MB RSS on a 7.7 GiB machine), one per check run, e.g. $(echo "$all" | grep '/check-' | head -2 | tr '\n' ' ')"
exit 1
