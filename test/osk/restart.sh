#!/bin/sh
# Host test of the keyboard's start script: a changed theme or layer file restarts the
# keyboard, other files don't, and nothing is left
# behind. In Alpine (busybox inotifyd), and once without inotifyd.
#   restart.sh            exit 1 on a failed check; needs Docker
set -eu
P=$(cd "$(dirname "$0")/../.." && pwd)
[ "${1:-}" = inner ] || exec docker run --rm -v "$P:/p:ro" alpine:3.24 sh /p/test/osk/restart.sh inner
W=/w; mkdir -p $W/bin $W/run $W/home; fail=0
ok() { if eval "$2"; then echo "ok   $1"; else echo "FAIL $1"; fail=1; fi; }
printf '#!/bin/sh\n[ -e /w/sway ]\n' > $W/bin/swaymsg
cat > $W/bin/wvkbd-glassine <<'K'
#!/bin/sh
[ "$1" = --help ] && exit
echo start >> /w/starts
exec sleep 1000
K
chmod 755 $W/bin/*
starts() { wc -l < $W/starts; }
await() { i=0; while [ "$(starts)" != "$1" ] && [ $i -lt 60 ]; do usleep 100000; i=$((i + 1)); done; [ "$(starts)" = "$1" ]; }
round() {   # round NAME PATH
    : > $W/starts; : > $W/sway; echo white > $W/run/glassine-shell.theme
    PATH=$2 HOME=$W/home XDG_RUNTIME_DIR=$W/run sh /p/rootfs/usr/bin/glassine-wvkbd > /dev/null 2>&1 & s=$!
    ok "$1: starts" "await 1"
    sleep 2
    echo x > $W/run/other; sleep 3
    ok "$1: another file changes nothing" "[ \$(starts) = 1 ]"
    echo editorial > $W/run/t.new; mv $W/run/t.new $W/run/glassine-shell.theme
    ok "$1: a new theme restarts it" "await 2"
    sleep 2
    mkdir -p $W/home/.config/glassine; echo german > $W/home/.config/glassine/osk-layers
    ok "$1: new layers restart it" "await 3"
    pkill -f 'sleep 1000'
    ok "$1: a keyboard that ended is started again" "await 4"
    sleep 2; kill $s; wait $s 2>/dev/null || :; usleep 300000
    ok "$1: ended, nothing is left" "! pgrep -f 'inotifyd|sleep 1000' > /dev/null && ! ls $W/run | grep -q 'wvkbd\\.'"
    rm -rf $W/home/.config
}
round "inotifyd" "$W/bin:$PATH"
# without it: every applet but inotifyd
mkdir $W/bb; for a in $(busybox --list); do [ "$a" = inotifyd ] || ln -s /bin/busybox $W/bb/$a; done
round "no inotifyd" "$W/bin:$W/bb"
exit $fail
