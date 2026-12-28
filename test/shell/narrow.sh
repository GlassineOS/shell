#!/bin/sh
# (see test.sh) a small, narrow screen: 1072x1448 at 300 dpi, scale 2.65, so 404x546 logical
# px, with glassine-swayd. The bar keeps the focused window's close button; no target of the bar
# or of Overview overlaps another or leaves the screen; every Overview action is reachable and
# does what it says (the checks read sway's tree).
#   narrow.sh [LOCALE]    in another language, with this tree's catalogues (specs/028-languages)
set -u
SAY=${1:-} N=narrow${1:+-${1%%_*}}
T=/r/test/shell B=/tmp/b LW=404 LH=546
export HOME=/tmp/home-$N XDG_RUNTIME_DIR=/tmp/rt-$N GLASSINE_SYSFS=/tmp/sys-$N
HITS=$XDG_RUNTIME_DIR/hits L=/out/shell-$N.log
if [ -n "$SAY" ]; then
    export GLASSINE_LOCALEDIR=/tmp/loc-$N GLASSINE_LOCALE_FILE=/tmp/$N-locale.sh
    python3 /r/tools/i18n compile $GLASSINE_LOCALEDIR || exit 1
    printf 'export LANG=%s\n' "$SAY" > $GLASSINE_LOCALE_FILE
fi
mkdir -p -m 700 $XDG_RUNTIME_DIR; mkdir -p $HITS $HOME/.local/share/applications $HOME/.config/glassine $HOME/.config/glassine-shell
printf '11.83 HEADLESS-1\n' > $HOME/.config/glassine/output-density
mkdir -p $GLASSINE_SYSFS/class/power_supply/battery $GLASSINE_SYSFS/class/backlight/backlight
echo Battery > $GLASSINE_SYSFS/class/power_supply/battery/type
echo 100 > $GLASSINE_SYSFS/class/power_supply/battery/capacity
echo Charging > $GLASSINE_SYSFS/class/power_supply/battery/status
echo 100 > $GLASSINE_SYSFS/class/backlight/backlight/max_brightness
echo 50 > $GLASSINE_SYSFS/class/backlight/backlight/brightness
fail=0
expect() { if [ "$2" = "$3" ]; then echo "ok   $N: $1"; else echo "FAIL $N: $1"; echo "     got: $2 | want: $3"; fail=1; fi; }
sm() { swaymsg "$@"; }
tree() { swaymsg -t get_tree -r | python3 $T/tree.py "$@"; }
nh() { python3 $T/hit.py --count $HITS/$1 "$2" "${3:--}" "${4:--}"; }
ptr() { echo "$*" > $XDG_RUNTIME_DIR/vptr; }
tap() {
    p=$(python3 $T/hit.py $HITS/$1 "$2" "${3:--}" "${4:--}" 0) || { expect "a target $*" "none" "one"; return 1; }
    ptr tap $p; sleep 1
}
shot() { sleep 0.8; grim -o HEADLESS-1 /out/shots/$N-$1.png; }
view() { grep -o 'view [0-9]' $L | tail -1 | cut -d' ' -f2; }
clean() { expect "$2: no target over another, all on the screen" "$(python3 $T/overlap.py $HITS/$1.tap $LW $LH)" "clean"; }
# Overview's page that has the target: page_to NAME [ARG] [WIN]
page_to() {
    for _ in $(seq 16); do [ "$(nh pop ov-prev)" = 0 ] && break; tap pop ov-prev; done
    for _ in $(seq 16); do [ "$(nh pop "$1" "${2:--}" "${3:--}")" != 0 ] && return 0; [ "$(nh pop ov-next)" = 0 ] && break; tap pop ov-next; done
    return 1
}
# every page of Overview as it is now: pages LABEL
pages() {
    for _ in $(seq 16); do [ "$(nh pop ov-prev)" = 0 ] && break; tap pop ov-prev; done
    n=1
    while :; do
        clean pop "$1, page $n"; shot "$(echo "$1" | tr ' :,' '---')-$n"
        [ "$(nh pop ov-next)" = 0 ] && break; tap pop ov-next; n=$((n + 1)); [ $n -gt 16 ] && break
    done
}
for a in terminal:Terminal:utilities-terminal-symbolic notes:Notes:accessories-text-editor-symbolic \
         files:Files:system-file-manager-symbolic reader:Reader:accessories-dictionary-symbolic \
         calendar:Calendar:x-office-calendar-symbolic mail:Mail:mail-unread-symbolic \
         browser:Browser:web-browser-symbolic stars:Stars:applications-science-symbolic; do
    id=${a%%:*} r=${a#*:}
    printf '[Desktop Entry]\nType=Application\nName=%s\nExec=foot -a %s sleep 600\nIcon=%s\n' "${r%%:*}" "$id" "${r#*:}" \
        > $HOME/.local/share/applications/$id.desktop
done
cat > /tmp/sway-$N.conf <<C
output HEADLESS-1 resolution 1072x1448 scale 2.65 bg #ffffff solid_color
default_border none
default_floating_border none
gaps inner 20
gaps outer -20
smart_gaps on
C
WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 $B/sway -c /tmp/sway-$N.conf >/out/sway-$N.log 2>&1 &
SWAYPID=$!
for i in $(seq 1 50); do ls $XDG_RUNTIME_DIR/sway-ipc.* >/dev/null 2>&1 && break; sleep 0.2; done
export SWAYSOCK=$(ls $XDG_RUNTIME_DIR/sway-ipc.*) WAYLAND_DISPLAY=wayland-1
export GLASSINE_HOME_APP_ID=test-home
$B/glassine-swayd -v 2>/out/swayd-$N.log &
GLASSINE_SHELL_HITS=$HITS $B/glassine-shell -v >$L 2>&1 &
mkfifo $XDG_RUNTIME_DIR/vptr; $B/vptr $XDG_RUNTIME_DIR/vptr $LW $LH 2>/out/vptr-$N.log &
sleep 2
open() { sm -q "workspace number $1; exec foot -a $2 sleep 600"; sleep 1.2; }

# ---- the bar ----------------------------------------------------------------------
open 1 terminal
TE=$(tree id terminal)
shot bar
expect "the bar: a close button for the focused window" "$(nh bar close - $TE)" "1"
expect "the bar: what stays" "$(nh bar home) $(nh bar screen) $(nh bar qs)" "1 1 1"
clean bar "the bar"
sm -q "[app_id=terminal] fullscreen enable"; sleep 0.5; $B/glassine-shell bar show; sleep 1
expect "... over an immersive app too" "$(nh bar close - $TE)" "1"
sm -q "[app_id=terminal] fullscreen disable"; sleep 1
printf '150\n' > $HOME/.config/glassine/text-size; sleep 2
shot bar-text150
expect "the bar at 150 % text: the close button" "$(nh bar close - $TE)" "1"
clean bar "the bar at 150 % text"
rm $HOME/.config/glassine/text-size; sleep 2
mkdir -p /run/glassine; echo usb > /run/glassine/devmode; $B/glassine-shell devmode; sleep 1; shot bar-developer
expect "the bar: a sign while developer access is on, and still a close button" "$(nh bar developer) $(nh bar close - $TE)" "1 1"
clean bar "the bar with developer access"
rm /run/glassine/devmode; $B/glassine-shell devmode; sleep 1
expect "the bar: no sign when it is off" "$(nh bar developer)" "0"
open 1 extra
tap bar close
expect "the bar: the close button closes the window" "$(tree count)" "1"

# ---- Overview, one screen --------------------------------------------------------
tap bar screen
clean pop "Overview, 1 screen"; shot overview-1
tap pop ov-pick - $TE
clean pop "move, 1 screen"; shot actions-1
expect "its actions: close, immersive" "$(nh pop ov-closeapp) $(nh pop ov-full)" "1 1"
tap pop ov-cancel; tap pop ov-close

# ---- three screens ---------------------------------------------------------------
open 2 files; open 2 notes; open 3 mail
NO=$(tree id notes) FI=$(tree id files) MA=$(tree id mail)
sm -q "workspace number 1"; sleep 1
expect "three screens" "$(tree count)" "1 2 1"
tap bar screen
pages "Overview, 3 screens"
page_to scr-next 0; tap pop scr-next 0
expect "a screen moves later" "$(tree count)" "2 1 1"
page_to scr-prev 1; tap pop scr-prev 1
expect "a screen moves earlier" "$(tree count)" "1 2 1"
page_to scr-close 2
expect "a screen can be closed" "$(nh pop scr-close 2)" "1"

# every app's move, every page of it
for w in $TE $NO; do
    page_to ov-pick - $w; tap pop ov-pick - $w
    pages "move $w"
    tap pop ov-cancel
done
page_to ov-pick - $NO; tap pop ov-pick - $NO
expect "Notes' actions: close, immersive, new screen" "$(nh pop ov-closeapp) $(nh pop ov-full) $(nh pop ov-new)" "1 1 1"
shot actions-3
page_to ov-put - $MA; tap pop ov-put - $MA
expect "move: an app goes to another screen" "$(tree count)" "1 1 2"
page_to ov-pick - $NO; tap pop ov-pick - $NO; tap pop ov-new
expect "move: an app goes to a new screen" "$(tree count)" "1 1 1 1"

# a full screen: four apps
open 9 calendar
for a in reader browser stars; do sm -q "exec foot -a $a sleep 600"; sleep 1.2; done
expect "a screen with four apps is there" "$(tree count | grep -cw 4)" "1"
RD=$(tree id reader)
tap bar screen; [ "$(view)" = 2 ] || tap bar screen
page_to ov-pick - $RD; clean pop "a screen with four apps"; shot four
tap pop ov-pick - $RD
pages "move from a screen with four apps"
tap pop ov-cancel
page_to ov-pick - $NO; tap pop ov-pick - $NO
pages "move to a screen with no room"
tap pop ov-cancel; tap pop ov-close

# minimized apps
sm -q "workspace number 1; exec foot -a extra sleep 600"; sleep 1.2
sm -q "[app_id=extra] move scratchpad"; sleep 0.5
sm -q "[app_id=notes] move scratchpad"; sleep 1
tap bar screen; [ "$(view)" = 2 ] || tap bar screen
pages "Overview with minimized apps"
EX=$(tree id extra)
page_to ov-restore - $EX; expect "a minimized app is listed" "$(nh pop ov-restore - $EX)" "1"
tap pop ov-restore - $EX
expect "... a tap brings it back" "$(swaymsg -t get_tree -r | python3 -c 'import json,sys
def w(n, s=False):
    s = s or n.get("name") == "__i3_scratch"
    if n.get("app_id") == "extra": print("scratch" if s else "back")
    for c in n.get("nodes", []) + n.get("floating_nodes", []): w(c, s)
w(json.load(sys.stdin))')" "back"

# many minimized apps: all still reachable
for a in calendar reader browser stars files mail terminal; do sm -q "[app_id=$a] move scratchpad"; sleep 0.2; done
# (more than one page of chips holds)
for a in calendar reader browser stars calendar reader browser stars files mail notes terminal calendar reader browser stars; do
    sm -q "exec foot -a $a sleep 600"; sleep 0.7; sm -q "[app_id=$a] move scratchpad"
done
sleep 1
tap bar screen; [ "$(view)" = 2 ] || tap bar screen
NM=$(swaymsg -t get_tree -r | python3 -c 'import json,sys
def w(n):
    if n.get("name") == "__i3_scratch": print(len(n.get("floating_nodes", [])))
    for c in n.get("nodes", []): w(c)
w(json.load(sys.stdin))')
pages "Overview with $NM minimized"
: > /tmp/seen
for _ in $(seq 16); do [ "$(nh pop ov-prev)" = 0 ] && break; tap pop ov-prev; done
for _ in $(seq 16); do python3 $T/hit.py --all $HITS/pop ov-restore | cut -d' ' -f2 >> /tmp/seen; [ "$(nh pop ov-next)" = 0 ] && break; tap pop ov-next; done
expect "every minimized app has its target ($NM of them)" "$(sort -u /tmp/seen | grep -c .)" "$NM"
pkill -f 'sleep 600'
kill $SWAYPID; sleep 0.5
pkill -x glassine-swayd; pkill -x glassine-shell
exit $fail
