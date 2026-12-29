#!/bin/sh
# (see test.sh) quick settings and Power on a small reader (spec 026): a 1072x1448 screen of
# 122x91 mm, one light, no warmth, no Bluetooth, no sound, no panel daemon, nothing to restart
# into. Then the same with a light whose scale is not even, on a screen that needs its light
set -u
T=/r/test/shell B=/tmp/b LW=403 LH=544
export HOME=/tmp/home-caps XDG_RUNTIME_DIR=/tmp/rt-caps GLASSINE_SYSFS=/tmp/sys-caps GLASSINE_DISPLAY_CONF=/tmp/caps-display.conf
HITS=$XDG_RUNTIME_DIR/hits L=/out/shell-caps.log
mkdir -p -m 700 $XDG_RUNTIME_DIR; mkdir -p $HITS $HOME /etc/glassine
fail=0
expect() { if [ "$2" = "$3" ]; then echo "ok   caps: $1"; else echo "FAIL caps: $1"; echo "     got: $2 | want: $3"; fail=1; fi; }
# soon NAME WANT COMMAND: what COMMAND prints becomes WANT within 15 s (a busy machine draws slowly)
soon() { for _ in $(seq 75); do got=$(eval "$3"); [ "$got" = "$2" ] && break; sleep 0.2; done; expect "$1" "$got" "$2"; }
nh() { python3 $T/hit.py --count $HITS/pop "$1" "${2:--}" -; }
sh_() { $B/glassine-shell "$@"; sleep 1; }
slide() { # FRACTION of the front light's slider
    p=$(awk -v f=$1 '/^qs-slider 0 /{ printf "%.0f %.0f", $4 + 10 + f * ($6 - 20), $5 + $7 / 2; exit }' $HITS/pop); echo "tap $p" > $XDG_RUNTIME_DIR/vptr; sleep 1; }
inside() { awk -v w=$LW -v h=$LH '$4 < 0 || $5 < 0 || $4 + $6 > w + .5 || $5 + $7 > h + .5 { print $1, $2; n = 1 } END { if (!n) print "in" }' $HITS/pop; }
lamp() { rm -rf $GLASSINE_SYSFS; mkdir -p $GLASSINE_SYSFS/class/backlight/backlight; cd $GLASSINE_SYSFS/class/backlight/backlight
    echo 3124 > max_brightness; echo "${2:-1562}" > brightness; echo raw > type; echo "$1" > scale; cd /; }
[ -e /run/glassine-epdd-desktop.ctl ] && mv /run/glassine-epdd-desktop.ctl /run/ctl.caps
[ -e /etc/glassine/power.conf ] && mv /etc/glassine/power.conf /tmp/power.caps
: > /etc/glassine/power.conf
lamp non-linear; echo kind=epd > $GLASSINE_DISPLAY_CONF
printf 'output HEADLESS-1 resolution 1072x1448 scale 2.6583 bg #ffffff solid_color\n' > /tmp/sway-caps.conf
WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 $B/sway -c /tmp/sway-caps.conf >/out/sway-caps.log 2>&1 &
SWAYPID=$!
for i in $(seq 1 50); do ls $XDG_RUNTIME_DIR/sway-ipc.* >/dev/null 2>&1 && break; sleep 0.2; done
export SWAYSOCK=$(ls $XDG_RUNTIME_DIR/sway-ipc.*) WAYLAND_DISPLAY=wayland-1
GLASSINE_SHELL_HITS=$HITS $B/glassine-shell -v >$L 2>&1 &
mkfifo $XDG_RUNTIME_DIR/vptr; $B/vptr $XDG_RUNTIME_DIR/vptr $LW $LH 2>/out/vptr-caps.log &
sleep 2
BL=$GLASSINE_SYSFS/class/backlight/backlight/brightness

sh_ toggle quick; grim /out/shots/caps-quick.png
soon "quick settings: one slider, the front light's" "1 1" 'echo "$(nh qs-slider) $(nh qs-slider 0)"'
soon "quick settings: Wi-Fi and Refresh, no Bluetooth, no Mute" "2 1 1" 'echo "$(nh qs-toggle) $(nh qs-toggle 0) $(nh qs-toggle 3)"'
soon "quick settings: no ink fluidity" "0" 'echo "$(nh qs-fluid)"'
soon "quick settings: the four orientations, no Auto without a sensor" "4 0" 'echo "$(nh qs-rot) $(nh qs-rot 4)"'
soon "quick settings: every control on the screen" "in" 'echo "$(inside)"'
slide 1; soon "the light follows the slider: full" "3124" 'echo "$(cat $BL)"'
slide 0.5; soon "... half, a scale that is even already" "1562 0" 'echo "$(cat $BL) $(grep -c '\''^light_ct'\'' /etc/glassine/power.conf)"'
slide 0; soon "... off" "0 light_br=0" 'echo "$(cat $BL) $(grep ^light_br= /etc/glassine/power.conf)"'
sh_ light up; soon "the brighter key: one step" "335" 'echo "$(cat $BL)"'
sh_ light warmer; soon "the warmer key: nothing" "335 1" 'echo "$(cat $BL) $(grep -c '\''light warmer: not on this device'\'' $L)"'
sh_ toggle power; grim /out/shots/caps-power.png
soon "Power: 4 rows, nothing to restart into, on the screen" "4 1 in" 'echo "$(nh pwr-act) $(nh pwr-cancel) $(inside)"'
sh_ close
# nothing saved: as the light is
: > /etc/glassine/power.conf; echo 937 > $BL
sh_ light up; soon "nothing saved: a step from what the light is at" "1227" 'echo "$(cat $BL)"'
# an uneven scale, a screen that needs its light
lamp linear; echo kind=drm > $GLASSINE_DISPLAY_CONF
sh_ toggle quick; grim /out/shots/caps-selflit.png
slide 0.5; soon "a linear scale: half on the slider is a quarter of the steps" "781" 'echo "$(cat $BL)"'
slide 0; soon "a screen that needs its light: never off" "1" 'echo "$(awk '\''{ print ($1 > 0 && $1 < 781) }'\'' $BL)"'
sh_ close
rm -rf $GLASSINE_SYSFS/class
mkdir -p $GLASSINE_SYSFS/bus/iio/devices/iio:device0; echo 0 > $GLASSINE_SYSFS/bus/iio/devices/iio:device0/in_accel_x_raw
sh_ toggle quick; grim /out/shots/caps-none.png
soon "an accelerometer: Auto beside the four orientations" "5 1" 'echo "$(nh qs-rot) $(nh qs-rot 4)"'
soon "no light at all: no slider" "0 in" 'echo "$(nh qs-slider) $(inside)"'
sh_ close
# a panel program: its steps, unless it says that they have no effect
CAPS=/run/glassine-epdd-desktop.caps; [ -e $CAPS ] && mv $CAPS /run/caps.caps
: > /run/glassine-epdd-desktop.ctl
sh_ toggle quick; soon "a panel program that lists nothing: ink fluidity" "4 in" 'echo "$(nh qs-fluid) $(inside)"'; sh_ close
printf 'backend=x\npaint=\n@dither=on\n' > $CAPS
sh_ toggle quick; soon "a panel program without @mmax: no ink fluidity" "0 5" 'echo "$(nh qs-fluid) $(nh qs-rot)"'; sh_ close
printf 'backend=x\n@dither=on\n@mmax=a2_2\n' > $CAPS
sh_ toggle quick; soon "... with @mmax: ink fluidity" "4" 'echo "$(nh qs-fluid)"'
rm -f $CAPS /run/glassine-epdd-desktop.ctl; [ -e /run/caps.caps ] && mv /run/caps.caps $CAPS
kill $SWAYPID; sleep 0.5
rm -f /etc/glassine/power.conf; [ -e /tmp/power.caps ] && mv /tmp/power.caps /etc/glassine/power.conf
[ -e /run/ctl.caps ] && mv /run/ctl.caps /run/glassine-epdd-desktop.ctl
exit $fail
