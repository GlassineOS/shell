#!/bin/sh
# glassine-session-sway on a display the kernel drives (spec 016): with kind=drm in
# /etc/glassine/display.conf the session starts no panel daemon and gives sway its own
# DRM and libinput backends; without the file it is the e-ink session as before. The real
# script runs in an Alpine container with stand-ins for sway, seatd and the panel daemon.
set -eu
D=$(cd "$(dirname "$0")" && pwd)
docker run --rm -v "$D/../../rootfs":/o:ro -v "$D":/t:ro alpine:3.24 sh /t/inner.sh
