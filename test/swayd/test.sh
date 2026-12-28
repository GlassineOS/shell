#!/bin/sh
# Host test of glassine-swayd : stock sway 1.10.1 headless (the
# device's version, without the glassine patches: glassine-swayd only talks IPC) at the
# panel's logical size, foot windows opened and closed, the shell's commands;
# checks the tiling (1-4 windows), the 4-apps rule, renumbering, swap/orient,
# a floating dialog, the hints glassine-epdd-desktop gets (a FIFO stand-in), swapdir, the
# physical-keyboard rule (fixtures) and sway's bare-Super release binding (wtype);
# the window model of spec 001: a position per line (a test-only drag,
# GLASSINE_SWAYD_TEST), swapin/cross/direction, full (immersive: sway's fullscreen; Home
# ends it, an old session's mark is migrated, an app's dialog sway hides ends it, app-modes
# opens an app immersive), place on the own screen,
# scrmove/scrclose, next, Home (a foot stand-in) and the empty screen, with the
# dividers and home requests a stand-in glassine-shell socket gets;
# dialogs (one pid, another app_id) following their app's window across screens and placed
# in the work area under a top bar (swaybar) on their map;
# the device's sway config + keys.conf pass `sway -C`, the key scripts shellcheck;
# glassine-home-start: the home app's command, and its restarts while the session runs;
# size.sh: the size of the interface (each output's factor as its scale, output-scale).
# test.sh exit 1 on a failed check
set -eu
D=$(cd "$(dirname "$0")" && pwd)
SRC=$(cd "$D/../../src" && pwd)
UI=$(sh "$D/../ui.sh")             # GlassineOS/ui: the drag handles' look (test/ui.sh)
# the image by its id: the tag is shared with other checkouts, which may rebuild it meanwhile
IMG=$(docker build -q --target stock -t glassine-swaydtest "$D")
docker run --rm -v "$SRC":/src:ro -v "$UI":/ui:ro -v "$D/../../rootfs":/o:ro -v "$D":/t:ro "$IMG" sh /t/run.sh
# the size of the interface (spec 012): two outputs, steps, a display gone and back (size.sh)
docker run --rm -v "$SRC":/src:ro -v "$UI":/ui:ro -v "$D/../../rootfs":/o:ro -v "$D":/t:ro "$IMG" sh /t/size.sh
# an app opens in one repaint (spec 030): only with a sway that has glassine_next. SWAY: a
# sway-glassine for this machine (GlassineOS/sway, build-glassine.sh); run.sh passes with it too
if [ -n "${SWAY:-}" ]; then
    IMG=$(docker build -q --target glassine "$D")
    docker run --rm -v "$SWAY":/usr/bin/sway:ro -v "$SRC":/src:ro -v "$UI":/ui:ro -v "$D/../../rootfs":/o:ro -v "$D":/t:ro "$IMG" sh /t/first.sh
else echo "skipped: first.sh (no SWAY: a sway-glassine of this machine)"; fi
