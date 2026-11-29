#!/bin/sh
# Settings' Accounts page (spec 014) against a real glassine-pim and test calendar servers on
# 127.0.0.1, in Alpine: the add flow in its turns, the account's page, import, the service gone
# or lacking a call, the caller check with the real glassine-settings program, no network
# connection from Settings. test.sh [OUT]
set -eu
D=$(cd "$(dirname "$0")" && pwd)
REPO=$(cd "$D/../.." && pwd)
OUT=${1:-$D/out}
mkdir -p "$OUT"
UI=$(sh "$REPO/test/ui.sh")
PIM=$(sh "$REPO/test/pim.sh")
IMG=$(docker build -q -t glassine-accountstest "$D")
docker run --rm -v "$REPO":/src:ro -v "$UI":/ui:ro -v "$PIM":/pim:ro -v "$D":/t:ro -v "$OUT":/out "$IMG" sh -euc '
    adduser -D -u 1000 tester
    chown tester /out
    exec su tester -c "sh /t/run.sh"
'
