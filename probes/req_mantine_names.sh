#!/usr/bin/env bash
# "Works great with Mantine": a mantine: block naming no Mantine export, or one Mantine component
# claimed by two spec components, is refused by renderwright-gen instead of emitting a theme that
# breaks the app's build.
set -u
cd "$(dirname "$0")/.."
RW=$PWD; SPEC=${SPEC:-$RW/../jinni/design}; MANTINE=${MANTINE:-$RW/../jinni/portal}
fails=0
pass() { echo "PASS $1"; }
fail() { echo "FAIL $1 — $2"; fails=$((fails+1)); }
gen() { cargo run -q -j2 -p renderwright-codegen -- mantine --no-components "$@"; }
T=$(mktemp -d -p "$HOME" req-mn-XXXX); trap 'rm -rf "$T"' EXIT

cp -r "$SPEC" "$T/typo"
sed -i 's/^  component: Button$/  component: Buton/' "$T/typo/components/button.yaml"
out=$(gen "$T/typo" "$T/o1" 2>&1); rc=$?
exported=$(cd "$MANTINE" && node -e "console.log('Buton' in require('@mantine/core'))")
[ $rc -ne 0 ] && pass "mantine.component: Buton is refused" || fail "a mantine.component @mantine/core does not export (Buton) is refused" "rc=$rc, @mantine/core exports Buton: $exported; emitted: $(grep -m1 -o 'Buton: Buton.extend[^)]*)' "$T/o1/theme.generated.ts")"

cp -r "$SPEC" "$T/dup"
sed -i 's/^  component: Paper$/  component: Card/' "$T/dup/components/paper.yaml"
out=$(gen "$T/dup" "$T/o2" 2>&1); rc=$?
n=$(grep -c '^    Card: Card.extend' "$T/o2/theme.generated.ts" 2>/dev/null)
[ $rc -ne 0 ] && pass "two spec components mapping to Card are refused" || fail "two spec components mapping to one Mantine component are refused" "rc=$rc; theme.generated.ts has $n 'Card:' entries (object literal keeps only the last)"
exit $((fails > 0))
