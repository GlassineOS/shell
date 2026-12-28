#!/bin/sh
# (see test.sh) the sleep picture (spec 032, SC-001): the shell's pill over an app, the
# on-screen keyboard (osk.c) and popups, against glassine-sleep-pill's own for the same
# screen (check_sleep.py); gone again; the bar still while it shows; the hook; turned
# outputs; a restarted shell. A 1404x1872 screen at scale 2
set -u
T=/r/test/shell B=/tmp/b LW=702 LH=936
export HOME=/tmp/home-sleep XDG_RUNTIME_DIR=/tmp/rt-sleep GLASSINE_SYSFS=/tmp/sys-sleep
export GLASSINE_DISPLAY_CONF=/tmp/sleep-display.conf
L=/out/shell-sleep.log S=/tmp/sleep-shots
mkdir -p -m 700 $XDG_RUNTIME_DIR $XDG_RUNTIME_DIR/glassine; mkdir -p $HOME/.config/glassine $S /tmp/sleep-run
ln -sfn $XDG_RUNTIME_DIR /tmp/sleep-run/1000
printf '2 8.943 reported HEADLESS-1\n' > $XDG_RUNTIME_DIR/glassine/output-scale
printf 'kind=epd\npanel=kernel\npanel_draw_ms=100\n' > $GLASSINE_DISPLAY_CONF
BAT=$GLASSINE_SYSFS/class/power_supply/battery
mkdir -p $BAT; echo Battery > $BAT/type; echo 80 > $BAT/capacity; echo Discharging > $BAT/status
: > $L
fail=0
ok() { echo "ok   sleep: $1"; }
bad() { echo "FAIL sleep: $1"; [ -n "${2:-}" ] && echo "     $2"; fail=1; }
expect() { if [ "$2" = "$3" ]; then ok "$1"; else bad "$1" "got: $2 | want: $3"; fi; }
ans() { cat $XDG_RUNTIME_DIR/glassine-sleep-picture.shown 2>/dev/null; }
# req MODE: the request, then its answer (within 3 s)
req() { rm -f $XDG_RUNTIME_DIR/glassine-sleep-picture.shown; $B/glassine-shell sleep-picture $1
    i=0; while [ -z "$(ans)" ] && [ $i -lt 30 ]; do sleep 0.1; i=$((i + 1)); done; }
shot() { sleep 0.5; grim -t ppm -o HEADLESS-1 $S/$1.ppm; grim -o HEADLESS-1 /out/shots/sleep-$1.png; }
same() { if cmp -s $S/$2.ppm $S/$3.ppm; then ok "$1"; else bad "$1" "$2 and $3 differ"; fi; }
# isit NAME BEFORE AFTER MODE VOICE [W H]: AFTER is BEFORE with that pill
isit() {
    $B/glassine-sleep-pill -m $4 -t $5 -r 0 -W ${6:-1404} -H ${7:-1872} $S/pill.pam >/dev/null
    if r=$(python3 $T/check_sleep.py $S/$2.ppm $S/$3.ppm $S/pill.pam 2>&1); then ok "$1"; else bad "$1" "$r"; fi
}
# no minute passes (the bar's clock) in the next few seconds, and the bar has the time of now
# (its own minute timer can be seconds late)
calm() { while [ $(date +%-S) -gt 30 ]; do sleep 1; done; $B/glassine-shell status; sleep 0.5; }
start_shell() { $B/glassine-shell -v >>$L 2>&1 & SHELLPID=$!; sleep 1.5; }
hook() { GLASSINE_USER_RUN=/tmp/sleep-run GLASSINE_SHELL=$B/glassine-shell sh /r/rootfs/usr/libexec/glassine-sleep-picture "$@"; }

printf 'output HEADLESS-1 resolution 1404x1872 scale 2 bg #ffffff solid_color\ndefault_border none\n' > /tmp/sway-sleep.conf
WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 $B/sway -c /tmp/sway-sleep.conf >/out/sway-sleep.log 2>&1 &
SWAYPID=$!
for i in $(seq 1 50); do ls $XDG_RUNTIME_DIR/sway-ipc.* >/dev/null 2>&1 && break; sleep 0.2; done
export SWAYSOCK=$(ls $XDG_RUNTIME_DIR/sway-ipc.*) WAYLAND_DISPLAY=wayland-1
start_shell
mkfifo $XDG_RUNTIME_DIR/vptr; $B/vptr $XDG_RUNTIME_DIR/vptr $LW $LH 2>/out/vptr-sleep.log &
swaymsg -q 'exec foot -a app sh -c "printf \"a page of text\n%.0s\" 1 2 3 4 5 6 7 8 9; sleep 600"'
sleep 1.5

# ---- over an open app, per voice, both wordings -------------------------------------
for th in $THEMES; do
    $B/glassine-shell theme $th; sleep 1; calm
    shot $th-before
    req sleep; expect "$th: the answer" "$(ans)" shown; shot $th-sleep
    isit "$th: the pill over the app" $th-before $th-sleep sleep $th
    req hibernate; expect "$th: hibernate, the answer" "$(ans)" shown; shot $th-hib
    isit "$th: hibernating's words" $th-before $th-hib hibernate $th
    req off; expect "$th: off, the answer" "$(ans)" off; shot $th-after
    same "$th: the pill gone, the screen as before" $th-before $th-after
done
$B/glassine-shell theme white; sleep 1

calm; shot a
req off; expect "wake without a sleep: answered" "$(ans)" off; shot b
same "wake without a sleep: nothing changes" a b
req sleep; shot c; N=$(grep -c 'put ' $L)
req sleep; expect "sleep twice: answered again" "$(ans)" shown; shot d
same "sleep twice: the same picture" c d
expect "sleep twice: nothing drawn again" "$(grep -c 'put ' $L)" "$N"
req off

# ---- the text size ------------------------------------------------------------------
echo 130 > $HOME/.config/glassine/text-size; sleep 1; calm
shot big-before; req sleep; shot big-sleep
isit "text size 130 %" big-before big-sleep sleep white
req off; rm $HOME/.config/glassine/text-size; sleep 1

# ---- the on-screen keyboard (a surface newer than the shell's), a popup, immersive ---
$B/osk >$S/osk.log 2>&1 &
OSKPID=$!
sleep 1.5; calm
shot osk-before; req sleep; shot osk-sleep
isit "over the on-screen keyboard: the screen's bottom, nothing moved" osk-before osk-sleep sleep white
# the pill's middle: what is under it gets the tap
P=$(sed -n 's/^# at //p' $S/pill.pam); W=$(sed -n 's/^WIDTH //p' $S/pill.pam); H=$(sed -n 's/^HEIGHT //p' $S/pill.pam)
echo "tap $(( (${P% *} + W / 2) / 2 )) $(( (${P#* } + H / 2) / 2 ))" > $XDG_RUNTIME_DIR/vptr; sleep 1
expect "the pill takes no input: a tap on it reaches the keyboard under it" "$(grep -c press $S/osk.log)" 1
req off; shot osk-after
same "the pill gone, the keyboard as before" osk-before osk-after
kill $OSKPID; sleep 0.5
$B/glassine-shell toggle quick; sleep 1.5; calm
shot pop-before; req sleep; shot pop-sleep
isit "over an open popup" pop-before pop-sleep sleep white
req off; shot pop-after
same "the popup as it was" pop-before pop-after
$B/glassine-shell close; sleep 0.5
swaymsg -q '[app_id=app] fullscreen enable'; sleep 1; calm
shot full-before; req sleep; shot full-sleep
isit "over an immersive app" full-before full-sleep sleep white
req off; swaymsg -q '[app_id=app] fullscreen disable'; sleep 1

# ---- nothing repaints while it shows: a minute passes, the battery, a status request ---
calm; shot tick-before; req sleep; shot tick-shown; N=$(grep -c 'put ' $L)
echo 20 > $BAT/capacity
sleep $((62 - $(date +%-S)))
$B/glassine-shell status; $B/glassine-shell toggle quick; sleep 1; $B/glassine-shell close
shot tick-later
same "a minute, the battery, requests: the screen unchanged" tick-shown tick-later
expect "... and nothing drawn" "$(grep -c 'put ' $L)" "$N"
req off; shot tick-off
if cmp -s $S/tick-before.ppm $S/tick-off.ppm; then bad "off: the bar with the time of now" "unchanged"; else ok "off: the bar with the time of now"; fi
expect "off: drawn at once" "$([ $(grep -c 'put ' $L) -gt $N ] && echo yes)" yes

# ---- the hook against this shell ------------------------------------------------------
calm; shot h-before
t0=$(date +%s); hook sleep; r=$?; t1=$(date +%s)
expect "hook sleep: exit 0 within 3 s" "$r $((t1 - t0 <= 3))" "0 1"
shot h-sleep; isit "hook sleep: the pill" h-before h-sleep sleep white
hook wake; expect "hook wake: exit 0" "$?" 0; shot h-wake
same "hook wake: gone" h-before h-wake
hook hibernate; shot h-hib; isit "hook hibernate: its words" h-before h-hib hibernate white
hook wake; sleep 0.5

# ---- a shell started again while asleep ------------------------------------------------
calm; shot r-before; req sleep
kill $SHELLPID; sleep 0.5; start_shell
shot r-after
same "a restarted shell shows no pill" r-before r-after
hook wake; expect "... wake: exit 0" "$?" 0; shot r-wake
same "... and changes nothing" r-before r-wake

# ---- a wake that never comes (FR-015): 4 s awake here instead of 90, sleeps simulated -----
kill $SHELLPID; sleep 0.5
echo 0 > /tmp/sleep-slept
export GLASSINE_SLEEP_AWAKE_MS=4000 GLASSINE_SLEPT_FILE=/tmp/sleep-slept
start_shell
gone() { grep -c 'sleep picture: no wake' $L; }
slept=0
asleep() { slept=$((slept + 60000)); echo $slept > /tmp/sleep-slept; }      # a minute in suspend
calm; shot w-before; req sleep; shot w-shown
sleep 1; shot w-early
same "no wake, no sleep: still there within the time" w-shown w-early
sleep 4; shot w-gone
expect "no wake, no sleep: taken away after the time awake" "$(gone)" 1
same "... the screen as before" w-before w-gone
calm; shot s-before; req sleep; shot s-shown; asleep; sleep 3; asleep; sleep 3; shot s-mid
same "a sleep starts the time again: there 6 s after the request" s-shown s-mid
expect "... not taken away" "$(gone)" 1
sleep 3; shot s-gone
expect "no wake after a sleep: taken away" "$(gone)" 2
same "... the screen as before" s-before s-gone
calm; req sleep; shot r-shown
for i in 1 2 3 4 5 6; do sleep 2; asleep; done
shot r-still
same "short wake-ups between sleeps, 12 s awake in all: the pill stays" r-shown r-still
expect "... not taken away" "$(gone)" 2
req off; N=$(grep -c 'put ' $L); sleep 6
expect "off: no timer left (nothing taken away, nothing drawn later)" "$(gone) $(grep -c 'put ' $L)" "2 $N"
kill $SHELLPID; sleep 0.5
unset GLASSINE_SLEEP_AWAKE_MS GLASSINE_SLEPT_FILE; rm /tmp/sleep-slept
start_shell

# ---- turned outputs ---------------------------------------------------------------------
for tr in 90 180 270; do
    kill $SHELLPID; sleep 0.3
    swaymsg -q output HEADLESS-1 transform $tr; sleep 1; start_shell; sleep 1; calm
    shot t$tr-before; req sleep; expect "turned $tr: the answer" "$(ans)" shown; shot t$tr-sleep
    set -- $(sed -n 2p $S/t$tr-before.ppm)
    isit "turned $tr: the pill at the bottom of what the person sees" t$tr-before t$tr-sleep sleep white $1 $2
    req off; shot t$tr-after
    same "turned $tr: gone" t$tr-before t$tr-after
done
kill $SHELLPID; sleep 0.3; swaymsg -q output HEADLESS-1 transform 0; sleep 1; start_shell

# ---- the shutdown screen takes its place (last: the shell takes nothing after it) -------
req sleep
$B/glassine-shell shutdown-screen "Powered off"; sleep 2
shot shutdown
if r=$(python3 $T/check_shutdown.py $S/shutdown.ppm 2>&1); then ok "the shutdown screen over the sleep picture"
else bad "the shutdown screen over the sleep picture" "$r"; fi

kill $SHELLPID $SWAYPID 2>/dev/null
sleep 0.5
rm -rf /tmp/sleep-run $S
exit $fail
