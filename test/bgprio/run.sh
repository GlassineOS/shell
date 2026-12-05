#!/bin/sh
# (see test.sh) inside the container, as root: /src = src, /rootfs = rootfs, /t = this dir
set -u
C=/sys/fs/cgroup
# the container's cgroup as a root of its own: processes out of it, the cpu
# controller on for children (as on a device's real root)
mkdir -p $C/init
for p in $(cat $C/cgroup.procs); do echo $p > $C/init/cgroup.procs 2>/dev/null; done
echo +cpu > $C/cgroup.subtree_control || { echo "FAIL no cpu controller"; exit 1; }
B=/tmp/glassine-bgprio
gcc -O2 -Wall -Werror -o $B /src/glassine-bgprio.c /src/wayland/sway-ipc.c $(pkg-config --cflags --libs json-c) -lpthread || exit 1
gcc -O2 -Wall -Werror -o /tmp/glassine-zpark /src/glassine-zpark.c || exit 1
fail=0
expect() { if [ "$2" = "$3" ]; then echo "ok   $1"; else echo "FAIL $1"; echo "     got:  $2"; echo "     want: $3"; fail=1; fi; }

$B -x 2>/dev/null; expect "an unknown argument: usage (exit 2)" "$?" 2

mkdir -p /etc/glassine && printf 'freeze_after 2\nreclaim always\nwriteback_after 5\npark_after 5\nfreeze footc\n' > /etc/glassine/bgprio.conf
cp /usr/bin/foot /tmp/footc                 # its own process name for the "freeze" rule
cp /usr/bin/foot /tmp/glassine-epdd-desktop # a desktop name longer than comm keeps (15)
# glassine-zram stub: records the calls; a park takes 61 s (to be stopped by a thaw)
mkdir -p /usr/sbin && printf '#!/bin/sh\necho "$*" >> /tmp/zram.calls\n[ "$1" = park ] && exec sleep 61\nexit 0\n' > /usr/sbin/glassine-zram && chmod 755 /usr/sbin/glassine-zram
# sway and its apps run as a desktop user, as in the session (bgprio only touches that user's processes)
# (in the group desktop, as an image's desktop user: the doas rules are that group's)
adduser -D -u 1000 desk; addgroup desktop; addgroup desk desktop
printf '#!/usr/bin/python3\nimport grp, os, sys\nos.setgroups([grp.getgrnam("desktop").gr_gid]); os.setgid(1000); os.setuid(1000)\nos.environ.update(HOME="/home/desk", USER="desk")\nos.execvp(sys.argv[1], sys.argv[1:])\n' > /tmp/asuser; chmod 755 /tmp/asuser
# a setuid-root runner, as doas: what it starts has every uid 0
printf '#include <unistd.h>\nint main(int c, char **v) { (void)c; if (setgid(0) || setuid(0)) return 1; execvp(v[1], v + 1); return 127; }\n' > /tmp/asroot.c
gcc -o /tmp/asroot /tmp/asroot.c && chmod 4755 /tmp/asroot || exit 1
export XDG_RUNTIME_DIR=/run/user/1000; mkdir -p -m 700 $XDG_RUNTIME_DIR; chown desk $XDG_RUNTIME_DIR
printf 'output HEADLESS-1 resolution 1404x1872 scale 2\n' > /tmp/c
cp /usr/bin/sway /tmp/sway          # the package has cap_sys_nice: no exec in a container
WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 /tmp/asuser /tmp/sway -c /tmp/c >/tmp/sway.log 2>&1 &
SW=$!
for i in $(seq 1 50); do ls $XDG_RUNTIME_DIR/sway-ipc.* >/dev/null 2>&1 && break; sleep 0.2; done
export SWAYSOCK=$(ls $XDG_RUNTIME_DIR/sway-ipc.*) WAYLAND_DISPLAY=wayland-1
pid_of() { swaymsg -t get_tree -r | python3 -c '
import json,sys
def w(n):
    if n.get("app_id")==sys.argv[1]: print(n["pid"], n["id"])
    for c in n.get("nodes",[])+n.get("floating_nodes",[]): w(c)
w(json.load(sys.stdin))' $1; }
# the cgroup a process is in (its path, without the first "/")
where() { sed -n 's|^0::/||p' /proc/$1/cgroup 2>/dev/null | grep . || echo "?"; }

# the app groups' helpers and the doas rules, installed as in an image
install -m 755 /rootfs/usr/sbin/glassine-app-scope /usr/sbin/glassine-app-scope
install -m 755 /rootfs/usr/bin/glassine-app-run /usr/bin/glassine-app-run
install -D -m 644 /rootfs/etc/doas.d/glassine.conf /etc/doas.d/glassine.conf
DH=$(awk -F: '$1 == "desk" { print $6 }' /etc/passwd)
mkdir -p /usr/share/applications "$DH/.local/share/applications"
printf '[Desktop Entry]\nType=Application\nName=Notes\nExec=footc\n' > /usr/share/applications/org.example.my-notes.desktop
printf '[Desktop Entry]\nType=Application\nName=Mine\nExec=footc\n' > "$DH/.local/share/applications/org.example.Mine.desktop"
S=/usr/sbin/glassine-app-scope
sleep 600 & PX=$!
$S 2>/dev/null; expect "app-scope without arguments: usage (exit 2)" "$?" 2
$S 'org.example/x' $PX 2>/dev/null; expect "app-scope: an id with a slash: refused" "$?" 1
$S '.hidden' $PX 2>/dev/null; expect "app-scope: an id starting with a dot: refused" "$?" 1
$S org.example.Nope $PX 2>/dev/null; expect "app-scope: no installed entry of that id: refused" "$?" 1
$S org.example.Mine $PX 2>/dev/null; expect "app-scope: an entry in a user's own folder only: refused" "$?" 1
$S org.example.my-notes abc 2>/dev/null; expect "app-scope: not a process id: refused" "$?" 1
DOAS_USER=desk $S org.example.my-notes $PX 2>/dev/null; expect "app-scope through doas: another user's process: refused" "$?" 1
expect "app-scope: a refused process stays where it was" "$(where $PX)" "init"
LX='app-glassine-org.example.my\x2dnotes'
$S org.example.my-notes $PX; expect "app-scope as root: any process (exit 0)" "$?" 0
expect "app-scope: the group is inside the process's group, named after the id (- as \\x2d) and the pid" "$(where $PX)" "init/$LX-$PX.scope"
sleep 600 & PY=$!
$S org.example.my-notes $PY
expect "app-scope from an app group: the new group beside it, not inside" "$(where $PY)" "init/$LX-$PY.scope"
kill $PX $PY; wait $PX $PY 2>/dev/null
# through doas, as glassine-app-run asks: a desktop user's own process goes, root's doesn't;
# a user outside the group desktop gets no group, and the command runs all the same
expect "app-run by a desktop user: the command runs in the app's group" \
    "$(/tmp/asuser glassine-app-run org.example.my-notes sh -c 'sed "s/[0-9]*.scope$/N.scope/" /proc/self/cgroup')" "0::/init/$LX-N.scope"
expect "doas by a desktop user for root's process: refused" \
    "$(/tmp/asuser doas -n $S org.example.my-notes $$ 2>&1 | sed 's/[0-9][0-9]*/N/')" "glassine-app-scope: process N is not desk's"
expect "app-run by a user outside the group desktop: no group, the command runs" "$(python3 -c '
import os
os.setgroups([]); os.setgid(1001); os.setuid(1001)
os.execvp("glassine-app-run", ["glassine-app-run", "org.example.my-notes", "cat", "/proc/self/cgroup"])')" "0::/init"
swaymsg -q "workspace number 1; exec foot -a A sleep 600"; sleep 1.2
swaymsg -q "workspace number 4; exec /tmp/glassine-epdd-desktop -a D sleep 600"; sleep 1.2
printf 'import os, time\nx = os.urandom(64 << 20)    # 64 MiB of anon memory, not zero pages\ntime.sleep(600)\n' > /tmp/hog.py
swaymsg -q "workspace number 2; exec foot -a B python3 /tmp/hog.py"; sleep 1.2
set -- $(pid_of A); PA=$1
set -- $(pid_of D); PD=$1
set -- $(pid_of B); PB=$1 IB=$2
expect "A runs as the desktop user" "$(awk '/^Uid:/ { print $2 }' /proc/$PA/status)" "1000"
SL0=$(cat /proc/$PA/timerslack_ns)  # this kernel's default for A
expect "D's comm is cut to 15 characters" "$(cat /proc/$PD/comm)" "glassine-epdd-d"
unset SWAYSOCK                      # bgprio finds the socket itself, as in the session
$B 2>/tmp/bgprio.log &
BG=$!
export SWAYSOCK=$(ls $XDG_RUNTIME_DIR/sway-ipc.*)
sleep 1
expect "started: all in front (on ws 2: B)" "$(where $PA) $(where $PB)" "init init"
[ -e $C/glassine-bg/cpu.uclamp.max ] && expect "background cap: bg_uclamp_max default 79" "$(cat $C/glassine-bg/cpu.uclamp.max)" "79.00" ||
    echo "skipped: no cpu.uclamp.max in this kernel"
expect "background group: cpu.weight 1" "$(cat $C/glassine-bg/cpu.weight)" "1"
sleep 4
expect "A hidden (ws 1): demoted after 3 s" "$(where $PA) $(where $PB)" "glassine-bg init"
expect "A demoted: 50 ms timer slack" "$(cat /proc/$PA/timerslack_ns)" "50000000"
swaymsg -q "workspace number 1"; sleep 0.5
expect "switch to 1: A in front at once" "$(where $PA)" "init"
expect "A in front: timer slack back to its default" "$(cat /proc/$PA/timerslack_ns)" "$SL0"
echo "     (waiting for the 30 s rescan: freeze after 2 s hidden)"
sleep 36
expect "B hidden 30 s+: frozen" "$(where $PB)" "glassine-bg/frozen"
expect "frozen: oom_score_adj 1000" "$(cat /proc/$PB/oom_score_adj)" "1000"
grep -q "^1$" $C/glassine-bg/frozen/cgroup.freeze && echo "ok   frozen group: cgroup.freeze 1" || { echo "FAIL frozen group not frozen"; fail=1; }
expect "D (comm glassine-epdd-d, a desktop name) hidden 30 s+: background, never frozen" "$(where $PD)" "glassine-bg"
sleep 1
if [ "$(wc -l < /proc/swaps)" -gt 1 ]; then
    po=$(grep -o 'paged out [0-9]* frozen process(es): anon [0-9]* -> [0-9]*' /tmp/bgprio.log | head -1)
    set -- $po; [ -n "$po" ] && [ "$7" -ge 60 ] && [ "$9" -lt 8 ] && echo "ok   64 MiB in B paged out: $po" || { echo "FAIL page-out of B's 64 MiB: '$po'"; fail=1; }
else
    echo "skipped: page-out of B (the host has no swap)"
fi
grep -q "paged out" /tmp/bgprio.log && echo "ok   page-out tried after the freeze: $(grep -o 'paged out.*' /tmp/bgprio.log | tail -1)" || { echo "FAIL no reclaim logged"; fail=1; }
expect "thaw socket: sway's user's, mode 600" "$(stat -c '%u %a' /run/glassine-bgprio.sock)" "1000 600"
expect "thaw socket: another user can't send" "$(python3 -c '
import os, socket
os.setgroups([]); os.setgid(1001); os.setuid(1001)
try: socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM).sendto(b"thaw 1", "/run/glassine-bgprio.sock"); print("sent")
except PermissionError: print("refused")')" "refused"
# as the shell sends it: from the desktop user
/tmp/asuser python3 -c 'import socket,sys; s=socket.socket(socket.AF_UNIX,socket.SOCK_DGRAM); s.sendto(("thaw %s" % sys.argv[1]).encode(), "/run/glassine-bgprio.sock")' $IB
sleep 0.5
expect "thaw CON_ID (the shell before a close): B thawed, still background" "$(where $PB)" "glassine-bg"
expect "thawed: oom_score_adj back" "$(cat /proc/$PB/oom_score_adj)" "0"
swaymsg -q "workspace number 2"; sleep 0.5
expect "switch to 2: B in front" "$(where $PB)" "init"
echo "bg_uclamp_max 50" >> /etc/glassine/bgprio.conf
swaymsg -q "workspace number 1"; echo "     (again: B hidden until frozen)"; sleep 36
expect "B frozen again" "$(where $PB)" "glassine-bg/frozen"
[ -e $C/glassine-bg/cpu.uclamp.max ] && expect "bg_uclamp_max 50 in the conf: read on the rescan" "$(cat $C/glassine-bg/cpu.uclamp.max)" "50.00"
expect "writeback_after 5: one glassine-zram writeback on a later rescan" "$(head -1 /tmp/zram.calls 2>/dev/null)" "writeback 1800"
expect "thawed within park_after: no park yet" "$(grep -c '^park' /tmp/zram.calls)" "0"
echo "     (park_after 5: the next rescan parks B)"; sleep 31
pk=$(grep '^park' /tmp/zram.calls | head -1)
case " $pk " in *" $PB "*) echo "ok   park of B's processes: $pk" ;; *) echo "FAIL no park of B ($PB): '$pk'"; fail=1 ;; esac
case " $pk " in *" $PD "*) echo "FAIL D (never frozen) parked: '$pk'"; fail=1 ;; *) echo "ok   D not parked" ;; esac
expect "park running" "$(pgrep -fx 'sleep 61' >/dev/null && echo yes || echo no)" "yes"
swaymsg -q "output HEADLESS-1 scale 1"; sleep 0.5
expect "an output change: every frozen app thawed" "$(where $PB)" "glassine-bg"
expect "thaw stops the running park" "$(pgrep -fx 'sleep 61' >/dev/null && echo running || echo stopped)" "stopped"
grep -q "park of .* stopped: it thawed" /tmp/bgprio.log && echo "ok   log: park stopped" || { echo "FAIL no park-stop log"; fail=1; }
swaymsg -q "workspace number 3; exec /tmp/footc -a C sleep 600"; sleep 1.2
set -- $(pid_of C); PC=$1
expect "C (freeze footc) in front on ws 3" "$(where $PC)" "init"
swaymsg -q "workspace number 2"; sleep 5
expect "freeze footc: C frozen once demoted (no freeze_after wait)" "$(where $PC)" "glassine-bg/frozen"
swaymsg -q "workspace number 3"; sleep 0.5
expect "C back in front: thawed" "$(where $PC)" "init"
grep -q "frozen glassine-epdd-d" /tmp/bgprio.log && { echo "FAIL a desktop name was frozen"; fail=1; } || echo "ok   log: the desktop name never frozen"
# F: started as an app (glassine-app-run, by the desktop user through doas): in a group
# of its own, whose name goes with it into the background, the freezer and back
mkdir "$C/init/$LX-99999.scope"       # a group an earlier run of the app left empty
swaymsg -q "workspace number 6; exec glassine-app-run org.example.my-notes /tmp/footc -a F sleep 600"; sleep 1.5
set -- $(pid_of F); PF=$1
LF="$LX-$PF.scope"
expect "F (glassine-app-run): in its app's group, in front" "$(where $PF)" "init/$LF"
expect "F runs as the desktop user" "$(awk '/^Uid:/ { print $2 }' /proc/$PF/status)" "1000"
PFC=$(pgrep -P $PF | head -1)
expect "F's child: in F's group (inherited)" "$(where $PFC)" "init/$LF"
expect "app-scope: the empty groups of earlier runs of the app are removed" "$(ls -d $C/init/app-*.scope | wc -l)" "1"
swaymsg -q "workspace number 2"; sleep 5
expect "F hidden (freeze footc): frozen, in a group of the same name" "$(where $PF) $(where $PFC)" "glassine-bg/frozen/$LF glassine-bg/frozen/$LF"
swaymsg -q "workspace number 6"; sleep 0.5
expect "F back in front: thawed, its group's name kept" "$(where $PF) $(where $PFC)" "init/$LF init/$LF"
swaymsg -q "workspace number 2"
# E: a terminal with a root child (doas apk from the settings app), and one more
# started once E is demoted (it inherits E's group: it records where it started)
printf '%s\n' '/tmp/asroot sleep 601 &' 'while [ ! -e /tmp/go ]; do sleep 0.2; done' \
    "/tmp/asroot sh -c 'cat /proc/self/cgroup > /tmp/e.cg; exec sleep 603' &" 'exec sleep 602' > /tmp/e.sh
swaymsg -q "workspace number 5; exec foot -a E sh /tmp/e.sh"; sleep 1.2
set -- $(pid_of E); PE=$1
PR=$(pgrep -fx 'sleep 601')
expect "E's child runs as root (every uid)" "$(awk '/^Uid:/ { print $2 $3 $4 $5 }' /proc/$PR/status)" "0000"
swaymsg -q "workspace number 2"; sleep 4
expect "E hidden: demoted, its root child left where it was" "$(where $PE) $(where $PR)" "glassine-bg init"
touch /tmp/go
for i in $(seq 1 20); do PR3=$(pgrep -fx 'sleep 603') && break; sleep 0.1; done
PU=$(pgrep -fx 'sleep 602')
expect "a root child started by demoted E: starts in glassine-bg (inherited)" "$(cat /tmp/e.cg)" "0::/glassine-bg"
echo "     (waiting for the rescan: E frozen)"
for i in $(seq 1 70); do [ "$(where $PE)" = glassine-bg/frozen ] && break; sleep 0.5; done
expect "E and its user child hidden: frozen" "$(where $PE) $(where $PU)" "glassine-bg/frozen glassine-bg/frozen"
expect "E's root children: never frozen, the inherited one moved home" "$(where $PR) $(where $PR3)" "init init"
expect "E's root child: oom_score_adj untouched" "$(cat /proc/$PR/oom_score_adj)" "0"
swaymsg -q "workspace number 2"; sleep 4
hidden() { case $(where $1) in glassine-bg*) echo hidden ;; *) where $1 ;; esac; }
expect "before the stop: A, C, D in the background (or frozen)" "$(hidden $PA) $(hidden $PC) $(hidden $PD)" "hidden hidden hidden"
kill $BG; sleep 0.5
expect "SIGTERM: bgprio exited" "$(kill -0 $BG 2>/dev/null && echo running || echo exited)" "exited"
expect "SIGTERM: everything back in front" "$(where $PA) $(where $PC) $(where $PD) $(where $PE)" "init init init init"
expect "SIGTERM: F back in front in its app's group" "$(where $PF)" "init/$LF"
expect "SIGTERM: no empty app group left behind" "$(ls -d $C/init/app-*.scope $C/glassine-bg/app-*.scope $C/glassine-bg/frozen/app-*.scope $C/glassine-fg/app-*.scope 2>/dev/null | tr '\n' ' ')" "$C/init/$LF "
grep -q "stopped, everything back in front" /tmp/bgprio.log && echo "ok   log: stopped" || { echo "FAIL no stop log"; fail=1; }
expect "SIGTERM: the thaw socket removed" "$([ -e /run/glassine-bgprio.sock ] && echo there || echo gone)" "gone"
$B 2>/tmp/bgprio2.log &
BG=$!
sleep 1
kill $SW; sleep 1.5
expect "sway gone: bgprio exited" "$(kill -0 $BG 2>/dev/null && echo running || echo exited)" "exited"
grep -q "sway gone, exiting" /tmp/bgprio2.log && echo "ok   log: sway gone" || { echo "FAIL log"; cat /tmp/bgprio2.log; fail=1; }
expect "sway gone: the thaw socket removed" "$([ -e /run/glassine-bgprio.sock ] && echo there || echo gone)" "gone"

# glassine-zpark: usage and a dry run (finding real zram slots needs a zram swap device),
# against a /proc/swaps of our own (bind-mounted in this container only)
printf 'Filename\t\t\t\tType\t\tSize\t\tUsed\t\tPriority\n/dev/zram0\t\t\t\tpartition\t1000\t\t0\t\t100\n' > /tmp/swaps1
cp /tmp/swaps1 /tmp/swaps2; printf '/swapfile\t\t\t\tfile\t\t1000\t\t0\t\t-2\n' >> /tmp/swaps2
mount --bind /tmp/swaps1 /proc/swaps || { echo "FAIL can't bind a /proc/swaps"; fail=1; }
/tmp/glassine-zpark 2>/dev/null; expect "zpark without PID: usage (exit 2)" "$?" 2
/tmp/glassine-zpark -x 2>/dev/null; expect "zpark bad option: usage (exit 2)" "$?" 2
out=$(/tmp/glassine-zpark -n $$); expect "zpark -n PID: exit 0" "$?" 0
case "$out" in "glassine-zpark: 1 process(es), "*" swapped slot(s) on swap type "*) echo "ok   zpark -n: $out" ;; *) echo "FAIL zpark -n: '$out'"; fail=1 ;; esac
out=$(/tmp/glassine-zpark -n -c $C/init); expect "zpark -n -c CGROUP: exit 0" "$?" 0
/tmp/glassine-zpark -n -c /nonexistent 2>/dev/null; expect "zpark -c missing cgroup: exit 1" "$?" 1
umount /proc/swaps; mount --bind /tmp/swaps2 /proc/swaps
/tmp/glassine-zpark -n $$ 2>/tmp/zpark.err; expect "zpark with two swap devices on: refuses (exit 1)" "$?" 1
grep -q "2 swap devices on .*: refusing" /tmp/zpark.err && echo "ok   zpark: says why" || { echo "FAIL zpark refusal: $(cat /tmp/zpark.err)"; fail=1; }
umount /proc/swaps

[ $fail = 0 ] || { echo "--- bgprio.log"; cat /tmp/bgprio.log; }
exit $fail
