#!/bin/sh
# In the container (test.sh): /r this repository.
S=/r/rootfs/usr/libexec/glassine-sleep-picture
F=0
ok() { if eval "$2"; then echo "ok   $1"; else echo "FAIL $1"; F=$((F + 1)); fi; }
export GLASSINE_USER_RUN=/tmp/users GLASSINE_SHELL=/tmp/shell GLASSINE_DISPLAY_CONF=/tmp/display.conf
U=/tmp/users/1000
# the shell: logs its request, answers with ANSWER (shown by default | failed | none: no
# answer | slow: after 10 s | link, fifo: the answer is no plain file), or fails
# (ANSWER=fail) or hangs (ANSWER=hang)
cat > /tmp/shell <<'R'
#!/bin/sh
printf '%s|%s|%s\n' "$1" "$2" "$XDG_RUNTIME_DIR" >> /tmp/req
A=$XDG_RUNTIME_DIR/glassine-sleep-picture.shown
case ${ANSWER:-shown} in
	fail) exit 1 ;;
	hang) exec sleep 10 ;;
	none) ;;
	slow) (sleep 10; echo shown > "$A") >/dev/null 2>&1 & ;;
	link) echo shown > /tmp/elsewhere; ln -s /tmp/elsewhere "$A" ;;
	fifo) mkfifo "$A" ;;
	*) echo "${ANSWER:-shown}" > "$A" ;;
esac
exit 0
R
chmod +x /tmp/shell
fresh() {
	rm -rf /tmp/users /tmp/req /tmp/elsewhere; mkdir -p $U
	python3 -c 'import socket,sys; socket.socket(socket.AF_UNIX,socket.SOCK_DGRAM).bind(sys.argv[1])' $U/glassine-shell
	printf '# a reader\nkind=epd\npanel=kernel\n%s\n' "${1:-}" > $GLASSINE_DISPLAY_CONF
}
req() { [ "$(cat /tmp/req 2>/dev/null)" = "sleep-picture|$1|$U" ]; }
# run ARG: its exit status in rc, its time in ms
run() { t0=$(cut -d' ' -f1 /proc/uptime); $S "$@" 2>/tmp/err; rc=$?; t1=$(cut -d' ' -f1 /proc/uptime)
	ms=$(awk -v a=$t0 -v b=$t1 'BEGIN { printf "%d", (b - a) * 1000 }'); }
took() { [ $ms -ge $1 ] && [ $ms -le $2 ] || { echo "     $ms ms"; false; }; }

for m in sleep hibernate; do
	fresh; run $m
	ok "$m: asked of the session's shell, exit 0 after the panel's default 1 s" "[ $rc = 0 ] && req $m && took 990 1600"
done
fresh; run wake
ok "wake: 'off', exit 0, no wait" "[ $rc = 0 ] && req off && took 0 500"
fresh; ANSWER=none run wake
ok "wake: no answer is waited for" "[ $rc = 0 ] && took 0 500"

for c in "panel_draw_ms=0|0 400" "panel_draw_ms=300|290 800" "panel_draw_ms=0300|290 800" "panel_draw_ms=2000|1990 2600" \
	 "panel_draw_ms=2001|990 1600" "panel_draw_ms=999999999999|990 1600" "panel_draw_ms=-5|990 1600" "panel_draw_ms=soon|990 1600"; do
	fresh "${c%|*}"; run sleep; r=${c#*|}
	ok "${c%|*}: exit 0 in ${r% *}..${r#* } ms" "[ $rc = 0 ] && took $r"
done

for c in "kind=epd|a panel daemon" "kind=drm|a PC" "kind=drm panel=kernel|kind=drm with panel=kernel" "kind=epd panel=other|another panel=" "|no display.conf"; do
	fresh
	if [ -n "${c%|*}" ]; then printf '%s\n' ${c%|*} > $GLASSINE_DISPLAY_CONF; else rm $GLASSINE_DISPLAY_CONF; fi
	for m in sleep hibernate wake; do
		run $m
		ok "${c#*|}: $m does nothing, exit 0" "[ $rc = 0 ] && [ ! -e /tmp/req ] && took 0 500"
	done
done

for m in sleep wake; do
	fresh; rm $U/glassine-shell; run $m
	ok "no session: $m exits 1 at once" "[ $rc = 1 ] && [ ! -e /tmp/req ] && took 0 500"
done
fresh; rm $U/glassine-shell; : > $U/glassine-shell; run sleep
ok "a plain file where the socket would be: not a shell" "[ $rc = 1 ] && [ ! -e /tmp/req ]"
fresh; echo shown > $U/glassine-sleep-picture.shown; ANSWER=none run sleep
ok "no answer (an old one is not taken): exit 1 after 2 s, no wait for the panel" "[ $rc = 1 ] && took 1900 3200"
fresh; ANSWER=slow run sleep
ok "a late answer: exit 1 within 3.2 s" "[ $rc = 1 ] && took 1900 3200"
fresh; ANSWER=failed run sleep
ok "'failed': exit 1, no wait for the panel" "[ $rc = 1 ] && took 0 600"
fresh; ANSWER=link run sleep
ok "an answer that is a symlink is not read" "[ $rc = 1 ]"
fresh; ANSWER=fifo run sleep
ok "an answer that is a FIFO doesn't block" "[ $rc = 1 ] && took 1900 3200"
fresh; ANSWER=fail run sleep
ok "a request that fails: exit 1 at once" "[ $rc = 1 ] && took 0 600"
fresh; ANSWER=hang run sleep
ok "a shell command that hangs: exit 1 after its 1 s" "[ $rc = 1 ] && took 900 2000"
# the longest way to success: the answer just before its bound, the longest wait
fresh panel_draw_ms=2000
sed 's/^\tslow) .*/\tslow) (sleep 1.6; echo shown > "$A") >\/dev\/null 2>\&1 \& ;;/' /tmp/shell > /tmp/shell.late; chmod +x /tmp/shell.late
GLASSINE_SHELL=/tmp/shell.late ANSWER=slow run sleep
ok "a late frame and the longest panel wait: exit 0 within the service's 5 s" "[ $rc = 0 ] && took 3500 4800"
for a in "" nap "off"; do
	fresh; run $a
	ok "'$a': usage, exit 2, nothing asked" "[ $rc = 2 ] && [ ! -e /tmp/req ]"
done
echo "$F failed"; [ $F = 0 ]
