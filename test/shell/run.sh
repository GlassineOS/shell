#!/bin/sh
# (see test.sh) inside the container: /r = the repository (ro), /out = results
set -u
T=/r/test/shell B=/tmp/b
mkdir -p $B /out/shots /out/fonts
rm -f /out/shots/*.png /out/*.log
[ "$(ls /out/fonts | wc -l)" -ge 8 ] || sh /r/fonts/fetch-fonts.sh /out/fonts >/dev/null 2>&1 ||
    echo "note: the voices' fonts could not be fetched (offline?): the shots use fallback fonts"
mkdir -p /usr/share/fonts/glassine && cp /out/fonts/*.ttf /usr/share/fonts/glassine/ 2>/dev/null; fc-cache -f >/dev/null
cp -a /r/rootfs/usr/share/icons/glassine-mono /usr/share/icons/
# GlassineOS/ui (/ui, ro): the voices and the drawing, installed into the container
make -s -C /ui install O=/tmp/ui-out PREFIX=/usr >/dev/null || exit 1   # (its own out: never the checkout's)
sh /r/src/wayland/build-shell.sh /r/src $B/glassine-shell || exit 1
sh /r/src/wayland/build-picture.sh /r/src $B/glassine-screen-picture || exit 1
make -s -C /r OUT=$B $B/glassine-sleep-pill || exit 1       # the start picture's notice
if [ "$SWAYD" != head ] && sh /r/src/wayland/build-swayd.sh /r/src $B/glassine-swayd 2>/out/swayd-build.log; then
    echo "glassine-swayd: this tree's"
else
    echo "glassine-swayd: the last commit's (this tree's: ${SWAYD:-live}, see swayd-build.log)"
    sh /out/head/src/wayland/build-swayd.sh /out/head/src $B/glassine-swayd || exit 1
fi
X=/usr/share/wlr-protocols/unstable/wlr-virtual-pointer-unstable-v1.xml G=/tmp/g
mkdir -p $G
wayland-scanner client-header $X $G/wlr-virtual-pointer-unstable-v1-client-protocol.h &&
    wayland-scanner private-code $X $G/wlr-virtual-pointer-unstable-v1-protocol.c &&
    gcc -O2 -Wall -I$G -o $B/vptr $T/vptr.c $G/wlr-virtual-pointer-unstable-v1-protocol.c $(pkg-config --cflags --libs wayland-client) || exit 1
# the sleep test's stand-in keyboard
for x in /r/src/wayland/protocols/wlr-layer-shell-unstable-v1.xml /usr/share/wayland-protocols/stable/xdg-shell/xdg-shell.xml; do
    n=$(basename $x .xml)
    wayland-scanner client-header $x $G/$n-client-protocol.h && wayland-scanner private-code $x $G/$n-protocol.c || exit 1
done
gcc -O2 -Wall -I$G -o $B/osk $T/osk.c $G/wlr-layer-shell-unstable-v1-protocol.c $G/xdg-shell-protocol.c $(pkg-config --cflags --libs wayland-client) || exit 1
cp /usr/bin/sway $B/sway             # the package has cap_sys_nice: no exec in a container
# the panel daemon's control FIFO: the hints of glassine-swayd and the shell, and the shutdown
# screen's hold; every read logged, "--" after each
mkfifo /run/glassine-epdd-desktop.ctl
: > /out/epdd-ctl.log
# (open for writing too, as the panel daemon has it: never without a reader, so no hint is lost;
# and opened here, before caps.sh moves the FIFO away for its own checks)
exec 9<>/run/glassine-epdd-desktop.ctl
python3 -c 'import os
o = os.open("/out/epdd-ctl.log", os.O_WRONLY | os.O_APPEND)
while True: os.write(o, os.read(9, 65536).rstrip(b"\n") + b"\n--\n")' 2>/out/epdd-ctl.err &
exec 9>&-
fail=0
[ -n "${NOCAPS:-}" ] || sh $T/caps.sh || fail=1
[ -n "${NOCAPS:-}" ] || sh $T/lang.sh || fail=1
[ -n "${NONARROW:-}" ] || sh $T/narrow.sh || fail=1
[ -n "${NONARROW:-}" ] || sh $T/narrow.sh de_DE.UTF-8 || fail=1
[ -n "${NOSLEEP:-}" ] || sh $T/sleep.sh || fail=1
[ -n "${NOVOLUME:-}" ] || sh $T/volume.sh || fail=1
for o in $ORIENTS; do ORIENT=$o sh $T/session.sh || fail=1; done
n=$(ls /out/shots/*.png 2>/dev/null | wc -l)
[ $fail = 0 ] && echo "shell test: all checks passed, $n shots in out/shots" || echo "shell test: FAILED (see above), $n shots in out/shots"
exit $fail
