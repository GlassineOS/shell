#!/bin/sh
# The login keyring (login-keyring) against Alpine's gnome-keyring, in a container: each
# "login" is a fresh session bus, as glassine-session-sway's dbus-run-session.
set -eu
D=$(cd "$(dirname "$0")" && pwd)
docker run --rm -v "$D/../../rootfs":/o:ro -v "$D":/t:ro alpine:3.24 sh -c \
    'apk add -q gnome-keyring libsecret dbus py3-gobject3 >/dev/null 2>&1; adduser -D u >/dev/null; su u -c "sh /t/inner.sh"'
