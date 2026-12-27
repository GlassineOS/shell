#!/bin/sh
# Settings' Accounts page against a real glassine-pim and test calendar servers, in
# a container of their own.   test.sh DRIVER PROGRAM [PART...]
#   DRIVER   the settings crate's test program, PROGRAM glassine-settings: both under rust/target
set -eu
REPO=$(cd "$(dirname "$0")/../.." && pwd)
driver=/src/${1#"$REPO/"} program=/src/${2#"$REPO/"}
shift 2
[ $# -gt 0 ] || set -- account versions flow gone
N=$REPO/rust/target/test
mkdir -p "$N/pim"
PIM=$(sh "$REPO/test/pim.sh")
IMG=$(docker build -q "$REPO/test/accounts")
one() {
    docker run --rm -v "$REPO":/src:ro -v "$PIM":/pim:ro -v "$N/pim":/out -v "$N/stage":/s/stage:ro -e LD_LIBRARY_PATH=/s/stage/lib "$IMG" sh -euc '
        adduser -D -u '"$(id -u)"' tester
        exec su tester -c "sh /src/test/accounts/run.sh '"$driver $program $1"'"' > "$N/pim/$1.log" 2>&1
}
fail=0 pids=
for part; do one "$part" & pids="$pids $!"; done
for p in $pids; do wait "$p" || fail=1; done
for part; do cat "$N/pim/$part.log"; done
exit $fail
