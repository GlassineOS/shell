#!/bin/sh
# Runs inside alpine (see test.sh).
F=0
ok() { if eval "$2"; then echo "ok   $1"; else echo "FAIL $1"; F=$((F+1)); fi; }
apk add -q python3 >/dev/null 2>&1
mkdir -p /usr/sbin /usr/bin /usr/lib/glassine /etc/glassine /run /var/log /var/lib/glassine
cp /o/usr/sbin/glassine-session-sway /usr/sbin/
adduser -D -s /bin/sh tester
# stand-ins: the compositor writes its environment and stays; the panel daemon leaves a mark
cat > /usr/bin/sway-glassine <<'S'
#!/bin/sh
env > /tmp/sway.env
echo started >> /tmp/sway.starts
exec sleep 600
S
cat > /usr/sbin/glassine-epdd-desktop <<'S'
#!/bin/sh
echo started > /tmp/epdd.mark
exec sleep 600
S
printf '#!/usr/bin/python3\nimport socket,time\ns=socket.socket(socket.AF_UNIX);s.bind("/run/seatd.sock");s.listen(1);time.sleep(600)\n' > /usr/bin/seatd
printf '#!/bin/sh\nexec "$@"\n' > /usr/bin/dbus-run-session
printf '#!/bin/sh\nexec "$@"\n' > /usr/lib/glassine/login-keyring
chmod +x /usr/bin/sway-glassine /usr/sbin/glassine-epdd-desktop /usr/bin/seatd /usr/bin/dbus-run-session /usr/lib/glassine/login-keyring
run() {   # run NAME: the session for 3 s, then ended
    rm -f /tmp/sway.env /tmp/sway.starts /tmp/epdd.mark /run/glassine/session-sway.pid
    GLASSINE_USER=tester GLASSINE_NO_DEFAULTS=1 sh /usr/sbin/glassine-session-sway > /tmp/$1.log 2>&1 &
    P=$!; sleep 4; kill -TERM $P 2>/dev/null; wait $P 2>/dev/null; pkill sleep 2>/dev/null; pkill python3 2>/dev/null; sleep 0.5
}
run epd
ok "no display file: the panel daemon runs" "[ -e /tmp/epdd.mark ]"
ok "no display file: sway gets the e-ink backend" "grep -q '^GLASSINE_EPD=1$' /tmp/sway.env && grep -q '^WLR_BACKENDS=libinput$' /tmp/sway.env"
ok "no display file: pixman unless sway-gpu" "grep -q '^WLR_RENDERER=pixman$' /tmp/sway.env"
mkdir -p /etc/glassine; printf '# a PC\nkind=drm\n' > /etc/glassine/display.conf
run drm
ok "kind=drm: no panel daemon" "[ ! -e /tmp/epdd.mark ] && grep -q 'display kind drm' /tmp/drm.log"
ok "kind=drm: sway runs" "[ -e /tmp/sway.env ]"
ok "kind=drm: no e-ink output, no backend list" "! grep -q '^GLASSINE_EPD=' /tmp/sway.env && ! grep -q '^WLR_BACKENDS=' /tmp/sway.env"
ok "kind=drm: the GPU renders" "grep -q '^WLR_RENDERER=gles2$' /tmp/sway.env"
ok "kind=drm: none of the panel's Mesa flags" "! grep -q 'FD_MESA_DEBUG' /tmp/sway.env"
ok "kind=drm: the session did not end by itself (no panel daemon to wait for)" "[ \$(wc -l < /tmp/sway.starts) = 1 ]"
echo "$F failed"; [ $F = 0 ]
