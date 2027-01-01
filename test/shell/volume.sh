#!/bin/sh
# (see test.sh) the volume after a volume key (spec 034): shown on a display the kernel
# drives and gone again, over an immersive app too, never on e-ink or over quick settings.
# pactl is a stand-in that counts how often it is asked. A 1280x800 screen at scale 1
set -u
B=/tmp/b
export HOME=/tmp/home-vol XDG_RUNTIME_DIR=/tmp/rt-vol GLASSINE_SYSFS=/tmp/sys-vol
export GLASSINE_DISPLAY_CONF=/tmp/vol-display.conf PATH=/tmp/vol-bin:$PATH
L=/out/shell-volume.log S=/tmp/vol-shots
mkdir -p -m 700 $XDG_RUNTIME_DIR $XDG_RUNTIME_DIR/glassine; mkdir -p $HOME/.config/glassine $S /tmp/vol-bin $GLASSINE_SYSFS/class/sound/card0
printf '1 5 reported HEADLESS-1\n' > $XDG_RUNTIME_DIR/glassine/output-scale
cat > /tmp/vol-bin/pactl <<'P'
#!/bin/sh
case $1 in
get-sink-volume) echo x >> /tmp/vol-asked; sleep 0.2; cat /tmp/vol-now ;;
get-sink-mute) cat /tmp/vol-mute ;;
esac
P
chmod +x /tmp/vol-bin/pactl
vol() { echo "Volume: front-left: 1 / $1% / 0 dB" > /tmp/vol-now; echo "Mute: ${2:-no}" > /tmp/vol-mute; }
fail=0
ok() { echo "ok   volume: $1"; }
bad() { echo "FAIL volume: $1"; fail=1; }
shot() { grim -t ppm -o HEADLESS-1 $S/$1.ppm; grim -o HEADLESS-1 /out/shots/volume-$1.png; }
same() { if cmp -s $S/$2.ppm $S/$3.ppm; then ok "$1"; else bad "$1 ($2, $3)"; fi; }
differ() { if cmp -s $S/$2.ppm $S/$3.ppm; then bad "$1 ($2, $3)"; else ok "$1"; fi; }
calm() { while [ $(date +%-S) -gt 45 ]; do sleep 1; done; $B/glassine-shell status; sleep 0.5; }
key() { $B/glassine-shell volume; sleep 0.8; }
start_shell() { printf 'kind=%s\n' $1 > $GLASSINE_DISPLAY_CONF; $B/glassine-shell -v >>$L 2>&1 & SHELLPID=$!; sleep 1.5; }

: > $L; vol 40
printf 'output HEADLESS-1 resolution 1280x800 scale 1 bg #ffffff solid_color\ndefault_border none\n' > /tmp/sway-vol.conf
WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 $B/sway -c /tmp/sway-vol.conf >/out/sway-volume.log 2>&1 &
SWAYPID=$!
for i in $(seq 1 50); do ls $XDG_RUNTIME_DIR/sway-ipc.* >/dev/null 2>&1 && break; sleep 0.2; done
export SWAYSOCK=$(ls $XDG_RUNTIME_DIR/sway-ipc.*) WAYLAND_DISPLAY=wayland-1
start_shell drm
swaymsg -q 'exec foot -a app sh -c "echo a page of text; sleep 600"'; sleep 1.5

calm; shot before; key; shot 40; differ "a key shows it" before 40
vol 45; key; shot 45; differ "the next key: the new value" 40 45
vol 45 yes; key; shot muted; differ "muted looks different" 45 muted
sleep 2; shot after; same "it goes by itself" before after
: > /tmp/vol-asked; for i in $(seq 1 20); do $B/glassine-shell volume; done; sleep 1
n=$(wc -l < /tmp/vol-asked)
if [ $n -ge 1 ] && [ $n -le 4 ]; then ok "20 repeats ask $n times"; else bad "20 repeats ask $n times"; fi
sleep 2
swaymsg -q '[app_id=app] fullscreen enable'; sleep 1; shot full
key; shot full-vol; differ "over an immersive app" full full-vol
sleep 2; shot full-after; same "... and gone" full full-after
swaymsg -q '[app_id=app] fullscreen disable'; sleep 1
calm; vol 45; $B/glassine-shell toggle quick; sleep 1.5; shot quick
key; shot quick-vol; same "quick settings open: nothing over them" quick quick-vol
kill $SHELLPID; sleep 0.5; start_shell epd
calm; shot eink; key; shot eink-vol; same "e-ink: nothing drawn" eink eink-vol
kill -0 $SHELLPID 2>/dev/null && ok "the shell runs on" || bad "the shell is gone"
kill $SHELLPID $SWAYPID
exit $fail
