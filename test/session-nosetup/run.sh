#!/bin/sh
# Host test of spec 017: the session with /run/glassine/no-setup starts the desktop for the
# existing account and never the setup; without the marker and with the setup account it runs
# the setup first. Stubs: glassine-setup (--needs), getent, pkill, the sway session.
set -eu
D=$(cd "$(dirname "$0")" && pwd)
O=$(cd "$D/../../rootfs" && pwd)
docker run --rm -v "$O":/o:ro alpine:3.24 sh -c '
set -u
fail=0
run() {   # $1: marker yes|no
    rm -rf /t /run/glassine /run/glassine-setup.needs; mkdir -p /t/bin /t/sbin /run/glassine
    [ "$1" = yes ] && : > /run/glassine/no-setup
    echo "live:x:1000:1000::/home/live:/bin/sh" >> /etc/passwd
    printf "#!/bin/sh\n[ \"\$2\" = glassine-setup ] && exit 0\nexit 2\n" > /t/bin/getent
    printf "#!/bin/sh\ncat /t/needs 2>/dev/null; exit 0\n" > /t/bin/glassine-setup
    echo account > /t/needs
    printf "#!/bin/sh\nexit 0\n" > /t/bin/pkill
    cat > /t/sbin/glassine-session-sway <<"S"
#!/bin/sh
echo "sway user=$GLASSINE_USER session=${GLASSINE_SESSION:-desktop}" >> /t/log
[ "${GLASSINE_SESSION:-}" = setup ] && { : > /t/needs; exit 0; }
kill -9 $(cat /t/main); exit 0
S
    chmod +x /t/bin/* /t/sbin/*; : > /t/log
    sed "s|/usr/sbin/glassine-session-|/t/sbin/glassine-session-|g; s|/usr/bin/glassine-setup|/t/bin/glassine-setup|g" /o/usr/sbin/glassine-session > /t/glassine-session
    PATH=/t/bin:$PATH sh /t/glassine-session > /t/out 2>&1 &
    echo $! > /t/main
    wait 2>/dev/null || true
}
is() { if [ "$2" = "$3" ]; then echo "ok   $1"; else echo "FAIL $1 (\"$2\", want \"$3\")"; cat /t/log /t/out; fail=1; fi; }
run yes
is "marker: the desktop for the existing account, no setup" "$(cat /t/log)" "sway user=live session=desktop"
run no
is "no marker, setup account: the setup first, then the desktop" "$(tr "\n" "|" < /t/log)" "sway user=glassine-setup session=setup|sway user=live session=desktop|"
exit $fail
'
