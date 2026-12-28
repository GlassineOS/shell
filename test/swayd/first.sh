#!/bin/sh
# (see test.sh) inside the container, with a sway that has glassine_next (GlassineOS/sway,
# glassine-first-picture; bound over /usr/bin/sway): an app opens in one repaint (spec 030).
# How often each window is told a size is read from its own protocol log.
set -u
make -s -C /ui install O=/tmp/ui-out PREFIX=/usr >/dev/null || exit 1
sh /src/wayland/build-swayd.sh /src /tmp/glassine-swayd || exit 1
export XDG_RUNTIME_DIR=/tmp/rt HOME=/tmp/home XDG_CONFIG_HOME=/tmp/home/.config
mkdir -p -m 700 $XDG_RUNTIME_DIR; mkdir -p $XDG_CONFIG_HOME/glassine
printf '8.943 HEADLESS-1\n' > $XDG_CONFIG_HOME/glassine/output-density
printf 'output HEADLESS-1 resolution 1404x1872 scale 2\ndefault_border none\ndefault_floating_border none\ngaps inner 20\ngaps outer -20\nsmart_gaps on\n' > /tmp/c
cp /usr/bin/sway /tmp/sway
WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 /tmp/sway -c /tmp/c >/tmp/sway.log 2>&1 &
for i in $(seq 1 50); do ls $XDG_RUNTIME_DIR/sway-ipc.* >/dev/null 2>&1 && break; sleep 0.2; done
export SWAYSOCK=$(ls $XDG_RUNTIME_DIR/sway-ipc.*) WAYLAND_DISPLAY=wayland-1
python3 -c '
import socket,os
s=socket.socket(socket.AF_UNIX,socket.SOCK_DGRAM); s.bind(os.environ["XDG_RUNTIME_DIR"]+"/glassine-shell")
f=open("/tmp/shell.log","a")
while True:
    m=s.recv(4096); f.write(m.replace(b"\0",b" ").decode()+"\n"); f.flush()' &
sleep 0.3
/tmp/glassine-swayd -v 2>/tmp/swayd.log &
sleep 0.7
fail=0
expect() { if [ "$2" = "$3" ]; then echo "ok   $1"; else echo "FAIL $1"; echo "     got:  $2"; echo "     want: $3"; fail=1; fi; }
cmd() { python3 -c "import socket,sys,os; socket.socket(socket.AF_UNIX,socket.SOCK_DGRAM).sendto(sys.argv[1].encode(),os.environ['XDG_RUNTIME_DIR']+'/glassine-swayd')" "$1"; }
# win NAME [ARG...]: a foot with its protocol log in /tmp/NAME.wl
win() { n=$1; shift; WAYLAND_DEBUG=client foot "$@" sleep 600 2>"/tmp/$n.wl" >/dev/null & sleep 1.2; }
ph() { win "ph-$1" -a glassine-placeholder -T "glassine-ph 0 $1"; }
# the sizes a window was told, repeats left out
told() { grep -a 'xdg_toplevel#[0-9]*\.configure(' "/tmp/$1.wl" | sed 's/.*configure(\([0-9]*\), \([0-9]*\).*/\1x\2/' | uniq | tr '\n' ' '; }
geo() { swaymsg -t get_tree -r | python3 -c '
import json,sys
def w(n,ws):
    if n.get("type")=="workspace": ws=n["name"]
    if n.get("app_id")==sys.argv[1]: r=n["rect"]; print(ws,r["x"],r["y"],"%dx%d"%(r["width"],r["height"]))
    for c in n.get("nodes",[])+n.get("floating_nodes",[]): w(c,ws)
w(json.load(sys.stdin),"")' "$1"; }
cur() { swaymsg -t get_workspaces -r | python3 -c 'import json,sys; w=json.load(sys.stdin); print(*[x["name"] for x in w], "focus", *[x["name"] for x in w if x["focused"]])'; }

win A -a A
expect "the first window: told its size once" "$(told A)" "702x936 "

cmd "next new"; sleep 0.2
expect "next: the shell is told that the place is known" "$(grep -c '^placed' /tmp/shell.log)" "1"
ph R
expect "the placeholder on a new screen: its size at once, the view follows" "$(told ph-R)$(geo glassine-placeholder) | $(cur)" "702x936 2 0 0 702x936 | 1 2 focus 2"
win R -a R
expect "the app takes its place, told its size once" "$(told R)$(geo R) | $(geo glassine-placeholder)" "702x936 2 0 0 702x936 | "
expect "... the app on the other screen is told no other size" "$(told A)" "702x936 "

swaymsg -q 'workspace 1'; sleep 0.4
cmd "next new"; sleep 1.5
expect "the later screens move up before the window is there, and wait" "$(geo R)" "3 0 0 702x936"
win M -a M
expect "... the window opens between them" "$(geo A) | $(geo M) | $(geo R) | $(cur)" "1 0 0 702x936 | 2 0 0 702x936 | 3 0 0 702x936 | 1 2 3 focus 2"

# beside another app: glassine-swayd's order keeps the placeholder's slot
swaymsg -q 'workspace 1'; sleep 0.4
ph S
P=$(geo glassine-placeholder); N=$(told A)
win S -a S
expect "beside another: the app in the placeholder's tile" "$(told S)$(geo S)" "${P##* } $P"
expect "... the other app is told nothing more" "$(told A)" "$N"
win T -a T
expect "... and the order is kept when a third opens" "$(geo S | cut -d' ' -f1) $(geo T | cut -d' ' -f1) $(geo glassine-placeholder)" "1 1 "

swaymsg -q '[app_id=M] kill'; sleep 1.2
expect "a screen closed: the numbers close up again" "$(cur)" "1 2 focus 1"
cmd "next new"; sleep 10.5
swaymsg -q '[app_id=T] kill'; sleep 1.2
expect "nothing opened within 10 s: the held screen is given up" "$(cur)" "1 2 focus 1"
[ $fail = 0 ] || { echo "--- swayd.log"; tail -40 /tmp/swayd.log; }
exit $fail
