#!/bin/sh
# (see test.sh) as the person "tester": a private session bus with an unlocked secret storage
# (pim's test/session.sh), then the checks
set -eu
export XDG_RUNTIME_DIR=$(mktemp -d)
chmod 700 "$XDG_RUNTIME_DIR"
export PYTHONPATH=/ui/python HOME=$(mktemp -d)
exec dbus-run-session -- sh -euc '
    eval "$(printf test-login | gnome-keyring-daemon --unlock --components=secrets)"
    export GNOME_KEYRING_CONTROL
    exec python3 /t/pim.py /src /pim /out
'
