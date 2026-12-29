#!/bin/sh
# Runs inside alpine (see test.sh).
F=0
ok() { if eval "$2"; then echo "ok   $1"; else echo "FAIL $1"; F=$((F+1)); fi; }
apk add -q python3 >/dev/null 2>&1
mkdir -p /usr/sbin /usr/bin /usr/lib/glassine /etc/glassine /run /var/log /var/lib/glassine
cp /o/usr/sbin/glassine-session-sway /usr/sbin/
mkdir -p /usr/share/glassine/sway; cp /o/usr/share/glassine/sway/input-*.conf /usr/share/glassine/sway/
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
# a stand-in render node: the cases below are a device with a graphics chip until said otherwise
mkdir -p /dev/dri; : > /dev/dri/renderD128
run() {   # run NAME: the session for 3 s, then ended
    rm -f /tmp/sway.env /tmp/sway.starts /tmp/epdd.mark /run/glassine/session-sway.pid
    GLASSINE_USER=tester GLASSINE_NO_DEFAULTS=1 sh /usr/sbin/glassine-session-sway > /tmp/$1.log 2>&1 &
    P=$!; sleep 4; kill -TERM $P 2>/dev/null; wait $P 2>/dev/null; pkill sleep 2>/dev/null; pkill python3 2>/dev/null; sleep 0.5
}
run epd
ok "no display file: the panel daemon runs" "[ -e /tmp/epdd.mark ]"
ok "no display file: sway gets the e-ink backend" "grep -q '^GLASSINE_EPD=1$' /tmp/sway.env && grep -q '^WLR_BACKENDS=libinput$' /tmp/sway.env"
ok "no display file: pixman unless sway-gpu" "grep -q '^WLR_RENDERER=pixman$' /tmp/sway.env"
I=/run/glassine-sway-input.conf
ok "no display file: touch and pen map to EPD-1 with the panel's matrices" "grep -q 'map_to_output EPD-1' $I && grep -q 'calibration_matrix 0 1 0 -1 0 1' $I && grep -q 'calibration_matrix 0 -1 1 1 0 0' $I && [ \$(grep -c '^ *map_to_output' $I) = 2 ]"
ok "no display file: that is exactly the e-ink input file" "cmp -s $I /o/usr/share/glassine/sway/input-epd.conf"
ok "the sway configs hold no input mapping themselves" "! grep -q 'map_to_output' /o/usr/share/glassine/sway/config /o/usr/share/glassine/setup/sway.config && grep -q 'include /run/glassine-sway-input.conf' /o/usr/share/glassine/sway/config /o/usr/share/glassine/setup/sway.config"
mkdir -p /etc/glassine; printf '# a PC\nkind=drm\n' > /etc/glassine/display.conf
run drm
ok "kind=drm: no panel daemon" "[ ! -e /tmp/epdd.mark ] && grep -q 'display kind drm' /tmp/drm.log"
ok "kind=drm: sway runs" "[ -e /tmp/sway.env ]"
ok "kind=drm: no e-ink output, no backend list" "! grep -q '^GLASSINE_EPD=' /tmp/sway.env && ! grep -q '^WLR_BACKENDS=' /tmp/sway.env"
ok "kind=drm: the GPU renders" "grep -q '^WLR_RENDERER=gles2$' /tmp/sway.env"
ok "kind=drm: none of the panel's Mesa flags" "! grep -q 'FD_MESA_DEBUG' /tmp/sway.env"
ok "kind=drm: the session did not end by itself (no panel daemon to wait for)" "[ \$(wc -l < /tmp/sway.starts) = 1 ]"
ok "kind=drm: no EPD-1 input mapping" "! grep -q EPD-1 $I"
ok "kind=drm: the mapping tool runs from the input file" "grep -q '^exec /usr/bin/glassine-map-input$' $I"
# an e-ink panel the kernel drives (FR-006)
printf 'kind=epd\npanel=kernel\n' > /etc/glassine/display.conf
run kernel
ok "panel=kernel: no panel daemon" "[ ! -e /tmp/epdd.mark ]"
ok "panel=kernel: sway runs once, with its own backends" "[ \$(wc -l < /tmp/sway.starts) = 1 ] && ! grep -q '^GLASSINE_EPD=' /tmp/sway.env && ! grep -q '^WLR_BACKENDS=' /tmp/sway.env"
ok "panel=kernel: drawn in software" "grep -q '^WLR_RENDERER=pixman$' /tmp/sway.env"
ok "panel=kernel: the mapping tool, no EPD-1" "grep -q '^exec /usr/bin/glassine-map-input$' $I && ! grep -q 'map_to_output EPD-1' $I"
: > /etc/glassine/sway-gpu; run kernelgpu; rm /etc/glassine/sway-gpu
ok "panel=kernel: the GPU once the person turned it on" "grep -q '^WLR_RENDERER=gles2$' /tmp/sway.env"
printf 'kind=epd\npanel=other\n' > /etc/glassine/display.conf
run other
ok "panel= with another value: the panel daemon runs" "[ -e /tmp/epdd.mark ] && grep -q '^GLASSINE_EPD=1$' /tmp/sway.env"
# a panel of another size, drawn by the daemon (FR-007); made-up numbers
rm -f /etc/glassine/display.conf
ok "no epd.conf: sway is told no panel size" "run nosize; ! grep -q '^GLASSINE_EPD_SIZE=\|^GLASSINE_EPD_MM=' /tmp/sway.env"
panel() { printf 'panel_width=800\npanel_height=600\npanel_width_mm=101.4\npanel_height_mm=75.6  # a comment\n%s\n' "$1" > /etc/glassine/epd.conf; run "$2"; }
says() { grep -qx "GLASSINE_EPD_SIZE=$1" /tmp/sway.env && grep -qx "GLASSINE_EPD_MM=$2" /tmp/sway.env; }
panel rotation=cw cw; ok "rotation=cw: the size and mm turned, rounded" "says 600x800 76x101"
panel rotation=ccw ccw; ok "rotation=ccw: turned" "says 600x800 76x101"
panel '' norot; ok "no rotation key: turned, as the panel daemon reads it" "says 600x800 76x101"
panel rotation=none none; ok "rotation=none: as the panel is" "says 800x600 101x76"
printf 'panel_width=800\nrotation=cw\npanel_width_mm=wide\n' > /etc/glassine/epd.conf; run part
ok "half a size, no mm: nothing said" "! grep -q '^GLASSINE_EPD_SIZE=\|^GLASSINE_EPD_MM=' /tmp/sway.env && grep -qx 'GLASSINE_EPD=1' /tmp/sway.env"
printf 'kind=epd\npanel=kernel\n' > /etc/glassine/display.conf
panel rotation=cw kernelsize; ok "panel=kernel: no panel size said" "! grep -q '^GLASSINE_EPD' /tmp/sway.env"
rm -f /etc/glassine/epd.conf /etc/glassine/display.conf
# the device's own touch matrices (FR-009)
printf 'input type:touch {\n    map_to_output EPD-1\n    calibration_matrix 1 0 0 0 1 0\n}\n' > /etc/glassine/input-epd.conf
run own; ok "a device's input-epd.conf takes the shell's place" "cmp -s $I /etc/glassine/input-epd.conf"
rm /etc/glassine/input-epd.conf
# no render node (FR-008)
rm /dev/dri/renderD128; : > /etc/glassine/sway-gpu
run nogpu; ok "no render node: pixman, whatever the switch says, and no fallback file" "grep -q '^WLR_RENDERER=pixman$' /tmp/sway.env && [ ! -e /run/glassine/gpu-fallback ]"
defaults() { rm -f /tmp/sway.env /run/glassine/session-sway.pid; GLASSINE_USER=tester sh /usr/sbin/glassine-session-sway > /tmp/$1.log 2>&1 &
    P=$!; sleep 4; kill -TERM $P 2>/dev/null; wait $P 2>/dev/null; pkill sleep 2>/dev/null; pkill python3 2>/dev/null; sleep 0.5; }
rm -f /etc/glassine/sway-gpu /etc/glassine/eink.conf
defaults nodefaults; ok "no render node: none of the fast defaults, no marker" "[ -e /tmp/sway.env ] && [ ! -e /etc/glassine/eink.conf ] && [ ! -e /etc/glassine/defaults-15 ] && [ ! -e /etc/glassine/sway-gpu ]"
: > /dev/dri/renderD128
defaults withdefaults; ok "with one: the fast defaults are set" "[ -e /etc/glassine/defaults-15 ] && grep -qx '@debounce_ms=150' /etc/glassine/eink.conf"
printf 'kind=drm\n' > /etc/glassine/display.conf
# the mapping tool against a stand-in swaymsg: the built-in screen is picked beside an external one
cat > /usr/bin/swaymsg <<'S'
#!/bin/sh
if [ "$1" = -m ]; then exit 0; fi
if [ "$1" = -r ] && [ "$3" = get_outputs ]; then printf '[\n  {\n    "name": "HDMI-A-1",\n    "active": true\n  },\n  {\n    "name": "eDP-1",\n    "active": true\n  }\n]\n'; exit 0; fi
echo "$@" >> /tmp/swaymsg.log
S
chmod +x /usr/bin/swaymsg; rm -f /tmp/swaymsg.log
sh /o/usr/bin/glassine-map-input
ok "map-input: touch and pen to eDP-1, not the external screen" "grep -qx 'input type:touch map_to_output eDP-1' /tmp/swaymsg.log && grep -qx 'input type:tablet_tool map_to_output eDP-1' /tmp/swaymsg.log && ! grep -q HDMI /tmp/swaymsg.log"
ok "map-input: identity calibration" "grep -qx 'input type:touch calibration_matrix 1 0 0 0 1 0' /tmp/swaymsg.log"
sed -i 's/eDP-1/HDMI-A-2/' /usr/bin/swaymsg; sed -i 's/"HDMI-A-1"/"DP-1"/' /usr/bin/swaymsg; rm -f /tmp/swaymsg.log
sh /o/usr/bin/glassine-map-input
ok "map-input: no built-in screen, nothing mapped" "[ ! -s /tmp/swaymsg.log ]"
one() { printf '#!/bin/sh\n[ "$1" = -m ] && exit 0\nif [ "$1" = -r ]; then printf "%s\\n"; exit 0; fi\necho "$@" >> /tmp/swaymsg.log\n' "$1" > /usr/bin/swaymsg; rm -f /tmp/swaymsg.log; sh /o/usr/bin/glassine-map-input; }
U='\"name\": \"Unknown-1\"' E='\"name\": \"HDMI-A-1\"'
one "$U"; ok "map-input: a PC's only screen without a built-in name stays unmapped" "[ ! -s /tmp/swaymsg.log ]"
printf 'kind=epd\npanel=kernel\n' > /etc/glassine/display.conf
one "$U"; ok "map-input: panel=kernel, the only output is the panel" "grep -qx 'input type:touch map_to_output Unknown-1' /tmp/swaymsg.log"
one "$U\\n$E"; ok "map-input: panel=kernel with a second screen and no built-in name: nothing mapped" "[ ! -s /tmp/swaymsg.log ]"
echo "$F failed"; [ $F = 0 ]
