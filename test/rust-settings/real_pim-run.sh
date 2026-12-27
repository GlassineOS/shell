#!/bin/sh
# (see real_pim.sh) a private session bus with an unlocked secret storage, then the checks
set -eu
export XDG_RUNTIME_DIR=$(mktemp -d) HOME=$(mktemp -d) PYTHONDONTWRITEBYTECODE=1
chmod 700 "$XDG_RUNTIME_DIR"
export DRIVER=$1 PROGRAM=$2 PART=$3
exec dbus-run-session -- sh -euc '
    eval "$(printf test-login | gnome-keyring-daemon --unlock --components=secrets)"
    export GNOME_KEYRING_CONTROL
    exec python3 /src/test/rust-settings/real_pim.py "$DRIVER" "$PROGRAM" /pim /out "$PART"
'
