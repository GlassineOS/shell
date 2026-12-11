#!/bin/sh
# Host test: what a dead GLES sway's log says about the GPU (gles_exit_kind in glassine-session-sway),
# which decides between pixman for the boot and GLES again. busybox awk, as on the device.
set -eu
D=$(cd "$(dirname "$0")" && pwd)
O=$(cd "$D/../../rootfs" && pwd)
docker run --rm -v "$O":/o:ro alpine:3.24 sh -c '
set -u
fail=0
# the function and its window, cut out of the script
sed -n "/^GLES_RESET_S=/,/^}/p" /o/usr/sbin/glassine-session-sway > /f.sh
grep -q gles_exit_kind /f.sh || { echo "FAIL: gles_exit_kind not found"; exit 1; }
. /f.sh
sed -n "/^sway_ended_on_purpose()/,/^}/p" /o/usr/sbin/glassine-session-sway > /g.sh
grep -q sway_ended_on_purpose /g.sh || { echo "FAIL: sway_ended_on_purpose not found"; exit 1; }
. /g.sh
is() { if [ "$2" = "$3" ]; then echo "ok   $1"; else echo "FAIL $1 (\"$2\", want \"$3\")"; fail=1; fi; }
L=/sway.log
q="00:00:00.269 [ERROR] [sway/config/output.c:1236] failed to execute swaybg"

printf "%s\nglassine-swayd: output EPD-1\n" "$q" > $L
is "no GPU line" "$(gles_exit_kind $L 570)" none

# the 2026-12-08 case: an innocent reset at +6:21, the exit at 570 s
printf "%s\n00:06:21.402 [ERROR] [wlr] [render/gles2/renderer.c:1021] GPU reset (innocent)\n00:06:21.403 [INFO] [sway/server.c:183] Re-creating renderer after GPU reset\n" "$q" > $L
is "innocent reset 189 s before the exit (survived)" "$(gles_exit_kind $L 570)" survived
is "innocent reset, the exit 20 s after it" "$(gles_exit_kind $L 401)" near
is "innocent reset, the exit exactly at the window" "$(gles_exit_kind $L 441)" near
is "innocent reset, the exit one second past the window" "$(gles_exit_kind $L 442)" survived

printf "%s\n00:06:21.402 [ERROR] [wlr] [render/gles2/renderer.c:1021] GPU reset (guilty)\n" "$q" > $L
is "a guilty reset, any time before" "$(gles_exit_kind $L 570)" guilty
printf "%s\n00:06:21.402 [ERROR] [wlr] [render/gles2/renderer.c:1021] GPU reset (unknown)\n" "$q" > $L
is "an unknown reset" "$(gles_exit_kind $L 570)" guilty
printf "%s\n00:00:12.000 [ERROR] [wlr] [render/gles2/renderer.c:900] context lost\n" "$q" > $L
is "a lost context" "$(gles_exit_kind $L 570)" guilty

# an innocent one early, a later one near the exit: the near one counts
printf "%s\n00:01:00.000 [ERROR] [wlr] GPU reset (innocent)\n00:09:30.000 [ERROR] [wlr] GPU reset (innocent)\n" "$q" > $L
is "two resets, the last near the exit" "$(gles_exit_kind $L 570)" near
# a line without the time prefix is taken as at the exit
printf "GPU reset (innocent)\n" > $L
is "a line without a time" "$(gles_exit_kind $L 570)" near
is "no log" "$(gles_exit_kind /nonexistent 570)" none
# an hour-long run: the prefix is hh:mm:ss
printf "01:02:03.000 [ERROR] [wlr] GPU reset (innocent)\n" > $L
is "an hour into the run, the exit 100 s later" "$(gles_exit_kind $L 3823)" survived
is "an hour into the run, the exit 20 s later" "$(gles_exit_kind $L 3743)" near

# a deliberate end of sway (the setup session finishing, swaymsg exit, a logout) is not a GPU death:
# status 0 from the su wrapper, no GPU line that belongs to the exit
R=/sway.rc
echo 0 > $R
sway_ended_on_purpose $R none; is "status 0, no GPU line: on purpose" $? 0
sway_ended_on_purpose $R survived; is "status 0, an old survived reset: on purpose" $? 0
sway_ended_on_purpose $R near; is "status 0 right after a GPU reset: of the GPU" $? 1
sway_ended_on_purpose $R guilty; is "status 0 with a lost context: of the GPU" $? 1
echo 1 > $R
sway_ended_on_purpose $R none; is "status 1 (an error exit): not on purpose" $? 1
echo 139 > $R
sway_ended_on_purpose $R none; is "status 139 (SIGSEGV): not on purpose" $? 1
: > $R
sway_ended_on_purpose $R none; is "empty status: not on purpose" $? 1
rm -f $R
sway_ended_on_purpose $R none; is "no status file (wrapper killed): not on purpose" $? 1
# the wrapper that writes the status, and the check before the fallback, are in the script
grep -q "rc > .SWAYRC; exit" /o/usr/sbin/glassine-session-sway; is "su wrapper writes sway status" $? 0
awk "/sway_ended_on_purpose \\\$SWAYRC/ {a=NR} /^    gpu_fallback \"\\\$why\"/ {b=NR} END {exit !(a && b && a < b)}" /o/usr/sbin/glassine-session-sway; is "purpose check precedes gpu_fallback" $? 0
exit $fail
'
