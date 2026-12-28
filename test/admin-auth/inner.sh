#!/bin/sh
# Runs inside alpine: real accounts, real shadow hashes, the real helpers.
O=/o
adduser -D kid; adduser -D anna; adduser -D ben
addgroup -S desktop 2>/dev/null; addgroup -S wheel 2>/dev/null
for u in kid anna ben; do addgroup $u desktop; done; addgroup anna wheel; addgroup ben wheel
echo 'kid:kidpass' | chpasswd -c sha512; echo 'anna:annapass' | chpasswd -c sha512; echo 'root:rootpass' | chpasswd -c sha512
passwd -l ben >/dev/null 2>&1
mkdir -p /usr/lib/glassine /usr/share/zoneinfo/Europe /tmp/stub; : > /usr/share/zoneinfo/Europe/Berlin
cp $O/usr/lib/glassine/admin-auth.sh /usr/lib/glassine/
cp /b/glassine-checkpass $O/usr/sbin/glassine-settings-root $O/usr/sbin/glassine-power-root /usr/sbin/
chmod +x /usr/sbin/glassine-checkpass /usr/sbin/glassine-settings-root /usr/sbin/glassine-power-root
printf '#!/bin/sh\necho "$*" >> /tmp/ran\n' > /usr/sbin/glassine; chmod +x /usr/sbin/glassine
for b in glassine-slot glassine-reboot-clean flatpak; do cp /usr/sbin/glassine /usr/sbin/$b; done
# glassine-loader-mark: can-request WORD answers by /tmp/can.WORD (0: yes; none: 3), others succeed
cat > /usr/sbin/glassine-loader-mark <<'EOT'
#!/bin/sh
echo "mark $*" >> /tmp/ran
[ "$1" = can-request ] && exit $(cat /tmp/can.$2 2>/dev/null || echo 3)
exit 0
EOT
chmod +x /usr/sbin/glassine-loader-mark
F=0
ok() { if eval "$2"; then echo "ok   $1"; else echo "FAIL $1"; F=$((F+1)); fi; }
R=/usr/sbin/glassine-settings-root; P=/usr/sbin/glassine-power-root
as() { _u=$1; shift; DOAS_USER=$_u "$@" </dev/null >/dev/null 2>&1; }
auth() { printf '%s' "$2" | DOAS_USER=$1 $R auth >/dev/null 2>&1; }
ran() { grep -q "$1" /tmp/ran 2>/dev/null; }

ok "kid: apk-add refused with 77, nothing ran" "as kid $R apk-add foo; [ \$? = 77 ] && ! ran 'add'"
ok "kid: apk-del, apk-upgrade refused" "as kid $R apk-del foo; a=\$?; as kid $R apk-upgrade; [ \$a\$? = 7777 ] && ! ran del"
ok "kid: timezone, ntp, gpu, freeze, ddr, uninstall refused" "for v in 'timezone Europe/Berlin' 'ntp off' 'gpu panel on' 'freeze x off' 'ddr saver' 'uninstall a.b'; do as kid $R \$v; [ \$? = 77 ] || exit 1; done; true"
ok "kid: flatpak-updates refused with 77, nothing written" "as kid $R flatpak-updates off; [ \$? = 77 ] && [ ! -e /etc/glassine/flatpak-updates ]"
ok "kid: nothing changed on disk" "[ ! -e /etc/timezone ] && [ ! -e /etc/glassine/ntp-off ]"
ok "kid: rotation, apk-update, apk-ack work" "as kid $R rotation 90 && [ \"\$(cat /etc/glassine/rotation)\" = 'lock 90' ] && as kid $R apk-update && as kid $R apk-ack && ran update"
# android is ONE time (spec 019): the loader's request, never a slot write
mkdir -p /etc/glassine; printf '# the second system\nANDROID_SLOT=a\n' > /etc/glassine/slots.conf; cp /usr/sbin/glassine /usr/sbin/reboot
: > /tmp/ran
ok "android where the loader takes neither request: refused (3), no slot write, no reboot, no screen" "as kid $P android; [ \$? = 3 ] && ! ran set-active && ! ran reboot && ! ran screen && ! ran '^other:android'"
echo 0 > /tmp/can.other:android; : > /tmp/ran
ok "android where the loader takes the one-time request: reboot-clean other:android; no slot write" "as kid $P android && [ \"\$(cat /tmp/ran)\" = 'mark can-request other:android
other:android' ] && ! ran set-active"
ok "kid: android and recovery need no password" "as kid $P recovery && ran recovery"
echo 0 > /tmp/can.menu; rm -f /tmp/can.other:android; : > /tmp/ran
ok "android where only the start menu is taken: reboot-clean menu (the person picks Android there), no slot write" "as kid $P android && [ \"\$(tail -n 1 /tmp/ran)\" = menu ] && ! ran set-active && ! ran screen"
rm -f /tmp/can.menu
ok "kid: menu needs no password, the start menu request through glassine-reboot-clean" "as kid $P menu && grep -qx menu /tmp/ran"
printf '#!/bin/sh\necho "$*" >> /tmp/ran\nexit 3\n' > /usr/sbin/glassine-reboot-clean
ok "menu where the loader takes no request: 3, as glassine-reboot-clean says" "as kid $P menu; [ \$? = 3 ]"
cp /usr/sbin/glassine /usr/sbin/glassine-reboot-clean
# the permanent switch is another verb, behind a word the power menu never sends
: > /tmp/ran
ok "android-default without the word 'confirmed': refused (2), nothing ran" "as kid $P android-default; a=\$?; as kid $P android-default yes; [ \$a\$? = 22 ] && ! ran ."
ok "android-default confirmed: the slot switch" "as kid $P android-default confirmed && ran 'set-active a --successful'"
echo 'ANDROID_SLOT=a;x' > /etc/glassine/slots.conf
ok "android-default: a malformed slot is refused" "as kid $P android-default confirmed; [ \$? = 3 ]"
printf '#!/bin/sh\nexit 1\n' > /usr/sbin/glassine-slot; echo ANDROID_SLOT=b > /etc/glassine/slots.conf; : > /tmp/ran
ok "android-default: a failed slot write doesn't reboot" "as kid $P android-default confirmed; [ \$? = 1 ] && ! ran ."
# hibernate: no glassine-powerd (a PC) -> the step runs itself; a refused check stops it
printf '#!/bin/sh\necho "hib $*" >> /tmp/ran\n[ "$1" = check ] && exit $(cat /tmp/hib.check 2>/dev/null || echo 0)\nexit 0\n' > /usr/sbin/glassine-hibernate; chmod +x /usr/sbin/glassine-hibernate
: > /tmp/ran; rm -f /tmp/hib.check
ok "hibernate without glassine-powerd: check, then glassine-hibernate now (no kill)" "as kid $P hibernate && [ \"\$(cat /tmp/ran)\" = 'hib check
hib now' ]"
: > /tmp/ran; echo 3 > /tmp/hib.check
ok "hibernate where the check refuses: 3, the step does not run" "as kid $P hibernate; [ \$? = 3 ] && ! ran 'hib now'"
rm -f /tmp/hib.check
ok "the session verb is gone" "as anna $P session sway; [ \$? != 0 ] && ! ran sway"
ok "admin: timezone without a password" "as anna $R timezone Europe/Berlin && [ \"\$(cat /etc/timezone)\" = Europe/Berlin ]"
L=/etc/profile.d/glassine-locale.sh; mkdir -p /etc/profile.d; rm -f $L; printf 'voice=white\nlanguage=en-GB\nlayout=de\n' > /etc/glassine/setup.conf
: > /tmp/ran
ok "kid: language refused with 77, nothing written" "as kid $R language de_DE.UTF-8 de_DE.UTF-8; [ \$? = 77 ] && [ ! -e $L ]"
ok "admin: language: the session's file, the setup's record, Flatpak's languages" "as anna $R language de_DE.UTF-8 de_DE.UTF-8 && [ \"\$(. $L; echo \$LANG \$LC_TIME)\" = de_DE.UTF-8 ] && [ \"\$(tr '\n' ' ' < /etc/glassine/setup.conf)\" = 'voice=white language=de layout=de ' ] && ran 'config --system --set languages de;en'"
ok "admin: another language's formats" "as anna $R language en_US.UTF-8 de_DE.UTF-8 && [ \"\$(. $L; echo \$LANG \$LC_TIME \$LC_PAPER)\" = 'en_US.UTF-8 de_DE.UTF-8 de_DE.UTF-8' ] && grep -qx language=en-US /etc/glassine/setup.conf && ran 'languages en;de'"
cp $L /tmp/lang.was
ok "admin: a language that isn't one is refused (2), file kept" "for v in 'de_DE.UTF-8' 'de de' 'de_DE.UTF-8;reboot de_DE.UTF-8' '../x de_DE.UTF-8'; do as anna $R language \$v; [ \$? = 2 ] || exit 1; done; cmp -s $L /tmp/lang.was && [ ! -e $L.new ]"
ok "admin: flatpak-updates writes the word, atomically" "for w in notify off automatic; do as anna $R flatpak-updates \$w && [ \"\$(cat /etc/glassine/flatpak-updates)\" = \$w ] || exit 1; done; [ ! -e /etc/glassine/flatpak-updates.new ]"
ok "admin: flatpak-updates refuses any other word (2), file kept" "as anna $R flatpak-updates weekly; a=\$?; as anna $R flatpak-updates; [ \$a\$? = 22 ] && [ \"\$(cat /etc/glassine/flatpak-updates)\" = automatic ]"
# ---- System updates (GlassineOS/boot spec 014; the stand-in logs what ran) ----
printf '#!/bin/sh\necho "sysupd $*" >> /tmp/ran\n[ "$1" = unstage ] && [ -e /tmp/no-unstage ] && exit 2\ncase "$1" in status|list|restart) echo "type=$1" ;; esac\nexit 0\n' > /tmp/stub/deploy; chmod +x /tmp/stub/deploy
export GLASSINE_DEPLOY=/tmp/stub/deploy; : > /tmp/ran; rm -f /etc/glassine/system-updates
ok "kid: system-updates, update-install, update-drop refused with 77, nothing ran or written" "for v in 'system-updates off' update-install update-drop; do as kid $R \$v; [ \$? = 77 ] || exit 1; done; ! ran sysupd && [ ! -e /etc/glassine/system-updates ]"
ok "admin: system-updates writes the word, atomically, refuses any other (2)" "for w in notify off automatic; do as anna $R system-updates \$w && [ \"\$(cat /etc/glassine/system-updates)\" = \$w ] || exit 1; done; [ ! -e /etc/glassine/system-updates.new ]; as anna $R system-updates weekly; [ \$? = 2 ] && [ \"\$(cat /etc/glassine/system-updates)\" = automatic ]"
ok "update-info: anyone, status + list + restart --check as porcelain" "DOAS_USER=kid $R update-info | tr '\n' ' ' | grep -q 'type=status type=list type=restart' && ran 'sysupd status --porcelain --no-restart' && ran 'sysupd list --porcelain' && ran 'sysupd restart --check --porcelain'"
ok "update-info without the tool: nothing, exit 0" "[ -z \"\$(GLASSINE_DEPLOY=/nonexistent DOAS_USER=kid $R update-info)\" ]"
: > /tmp/ran
ok "update-check, kid, automatic: only looks (--check --record)" "as kid $R update-check && grep -qx 'sysupd update --check --record' /tmp/ran && ! ran 'update --yes'"
: > /tmp/ran
ok "update-check, admin, automatic: fetches and prepares (update --yes)" "as anna $R update-check && grep -qx 'sysupd update --yes' /tmp/ran && ! ran 'update --check'"
echo notify > /etc/glassine/system-updates; : > /tmp/ran
ok "update-check, admin, notify: only looks" "as anna $R update-check && grep -qx 'sysupd update --check --record' /tmp/ran && ! ran 'update --yes'"
echo automatic > /etc/glassine/system-updates; : > /tmp/ran
ok "update-install, admin: update --yes" "as anna $R update-install && grep -qx 'sysupd update --yes' /tmp/ran"
: > /tmp/ran
ok "update-drop, admin: unstage, then a fresh look" "as anna $R update-drop && grep -qx 'sysupd unstage --yes' /tmp/ran && grep -qx 'sysupd update --check --record' /tmp/ran"
: > /tmp/no-unstage; : > /tmp/ran
ok "update-drop: a tool that cannot unstage fails, no fresh look" "as anna $R update-drop; [ \$? = 2 ] && ! ran 'update --check'"
rm -f /tmp/no-unstage
# the restore point (the previous deployment)
ok "kid: restore-back, restore-remove refused with 77, nothing ran" "rm -f /tmp/ran; for v in restore-back restore-remove; do as kid $R \$v; [ \$? = 77 ] || exit 1; done; ! ran sysupd"
: > /tmp/ran
ok "no restore point: exit 1, nothing dropped or deleted" "for v in restore-back restore-remove; do as anna $R \$v; [ \$? = 1 ] || exit 1; done; ! ran unstage && ! ran remove && ! ran rollback"
printf '#!/bin/sh\necho "sysupd $*" >> /tmp/ran\n[ "$1" = unstage ] && [ -e /tmp/no-unstage ] && exit 2\n[ "$1" = status ] && printf "type=status\\tcurrent=d2\\tprevious=d1\\tcandidate=\\n"\nexit 0\n' > /tmp/stub/deploy
: > /tmp/ran
ok "restore-back, admin: a prepared update is dropped, then rollback" "as anna $R restore-back && [ \"\$(grep -v status /tmp/ran | tr '\n' '|')\" = 'sysupd unstage --yes|sysupd rollback --yes|' ]"
: > /tmp/ran; : > /tmp/no-unstage
ok "restore-back: the prepared update can't be dropped: fails, no rollback" "as anna $R restore-back; [ \$? = 2 ] && ! ran rollback"
rm -f /tmp/no-unstage; : > /tmp/ran
ok "restore-remove, admin: that deployment, nothing else" "as anna $R restore-remove && [ \"\$(grep -v status /tmp/ran)\" = 'sysupd remove d1 --yes' ]"
unset GLASSINE_DEPLOY; : > /tmp/ran
ok "admin: apk-add still needs the password" "as anna $R apk-add foo; [ \$? = 77 ] && ! ran 'add'"
ok "auth-check: admin yes, password no, for an admin" "as anna $R auth-check admin && { as anna $R auth-check password; [ \$? = 77 ]; }"
ok "auth-check: both no for a kid" "as kid $R auth-check admin; a=\$?; as kid $R auth-check password; [ \$a\$? = 7777 ]"
t0=$(date +%s); auth anna wrong; rc=$?; t1=$(date +%s)
ok "wrong password: exit 1, at least 2 s" "[ $rc = 1 ] && [ $((t1-t0)) -ge 2 ]"
ok "wrong password: no access" "as anna $R apk-add foo; [ \$? = 77 ]"
ok "a non-admin's password is no use" "auth kid kidpass; [ \$? = 1 ]; as kid $R apk-add foo; [ \$? = 77 ]"
ok "a locked admin matches nothing, empty refused" "auth kid '!'; a=\$?; auth kid ''; [ \$a\$? = 11 ]"
ok "admin's own password" "auth anna annapass && as anna $R apk-add foo && ran 'apk --no-progress add foo\|add foo'"
ok "another user's token doesn't count" "as kid $R apk-add other; [ \$? = 77 ] && ! ran other"
ok "kid + an admin's password: works for the kid" "auth kid annapass && as kid $R apk-add kidpkg && ran kidpkg"
ok "root's password counts while it has one" "rm -f /run/glassine/admin-auth/anna; auth anna rootpass && as anna $R auth-check password"
ok "a token older than 5 min is dead" "read u _ </proc/uptime; echo \$(( \${u%%.*} - 301 )) > /run/glassine/admin-auth/kid; as kid $R auth-check password; [ \$? = 77 ]"
ok "a token from the future or garbage is dead" "echo 99999999999 > /run/glassine/admin-auth/kid; as kid $R auth-check password; a=\$?; echo zz > /run/glassine/admin-auth/kid; as kid $R auth-check password; [ \$a\$? = 7777 ]"
ok "a wrong try ends the kept password" "auth anna annapass; auth anna nope; as anna $R auth-check password; [ \$? = 77 ]"
ok "token dir is root's alone" "[ \"\$(stat -c %a /run/glassine/admin-auth)\" = 700 ]"
ok "root is never asked" "$R auth-check password && env -u DOAS_USER $R apk-add rootpkg"
adduser -D -G wheel pat; addgroup pat desktop; echo 'pat:patpass' | chpasswd -c sha512
ok "an admin by primary group wheel" "rm -f /run/glassine/admin-auth/pat; auth pat patpass && as pat $R auth-check password"
auth anna annapass; mv /etc/shadow /etc/shadow.away; t0=$(date +%s); auth anna annapass; rc=$?; t1=$(date +%s); mv /etc/shadow.away /etc/shadow
ok "unreadable shadow: exit 2, no wait" "[ $rc = 2 ] && [ $((t1-t0)) -lt 2 ]"
ok "unreadable shadow: the kept password stays" "as anna $R auth-check password"
# (the built program is linked with crypt: without it, it would not start)
[ -e /b/glassine-checkpass ] || ok "checkpass: no crypt in libc is exit 2" "printf x | python3 -I -c \"import ctypes; ctypes.CDLL.__getattr__ = lambda s, n: (_ for _ in ()).throw(AttributeError(n)); import runpy, sys; sys.argv = ['c']; runpy.run_path('/usr/sbin/glassine-checkpass', run_name='__main__')\" 2>/dev/null; [ \$? = 2 ]"
ok "checkpass ignores SHADOW and GROUP" "printf annapass | SHADOW=/dev/null GROUP=/dev/null /usr/sbin/glassine-checkpass"
# ---- Restart and Restart fully (GlassineOS/boot spec 013: glassine-deploy restart) ----
cp /usr/sbin/glassine /usr/sbin/reboot; cp /usr/sbin/glassine /usr/sbin/glassine-switch-hook; : > /tmp/ran
ok "no restart step: Restart is the user-started reboot, restart-check prints nothing" "as kid $P reboot && grep -qx -- --user-shutdown /tmp/ran && ! grep -q deploy /tmp/ran && [ -z \"\$(DOAS_USER=kid $P restart-check)\" ]"
# a restart step that says soft, returns after its restart (a stand-in: the real one
# doesn't return when it restarts) and logs the rest
printf '#!/bin/sh\necho "deploy $*" >> /tmp/ran\ncase "$*" in "restart --check") exit 0 ;; "restart --check --porcelain") printf "glassine-deploy 1\\ntype=restart\\trestart=soft\\trestart_reason=\\n" ;; esac\n' > /usr/sbin/glassine-deploy; chmod +x /usr/sbin/glassine-deploy
: > /tmp/ran
ok "Restart: glassine-deploy restart (soft where it can be), no --check before it" "as kid $P reboot && grep -qx 'deploy restart' /tmp/ran && ! grep -q 'restart --cold' /tmp/ran && ! grep -qx 'deploy restart --check' /tmp/ran"
: > /tmp/ran
ok "Restart fully: restart --cold" "as kid $P reboot-full && grep -qx 'deploy restart --cold' /tmp/ran"
ok "restart-check: the step's record" "DOAS_USER=kid $P restart-check | grep -q '^type=restart	restart=soft'"
: > /tmp/ran
ok "a restart step that refuses (it returns): an ordinary reboot after it, with the hook" "as kid $P reboot && grep -qx 'deploy restart' /tmp/ran && grep -qx -- --user-shutdown /tmp/ran"
mkdir -p /run/glassine; : > /run/glassine/restarting; : > /tmp/ran
ok "Restart: the step returns while its soft restart runs (restarting): no reboot after it" "as kid $P reboot && grep -qx 'deploy restart' /tmp/ran && ! grep -qx -- --user-shutdown /tmp/ran"
rm -f /run/glassine/restarting
printf '#!/bin/sh\necho "deploy $*" >> /tmp/ran\nexit 2\n' > /usr/sbin/glassine-deploy; : > /tmp/ran
ok "an older glassine-deploy (no restart: usage 2): its refusal, then the reboot" "as kid $P reboot && grep -qx 'deploy restart' /tmp/ran && ! grep -q 'restart --check' /tmp/ran && grep -qx -- --user-shutdown /tmp/ran && [ -z \"\$(DOAS_USER=kid $P restart-check)\" ]"
rm -f /usr/sbin/glassine-deploy /usr/sbin/glassine-switch-hook
# ---- the shutdown screen (spec 009): first, before the shutdown; never for a request that can still be refused ----
printf '#!/bin/sh\necho "screen $*" >> /tmp/ran\n' > /usr/sbin/glassine-shutdown-screen; chmod +x /usr/sbin/glassine-shutdown-screen
cp /usr/sbin/glassine /usr/sbin/poweroff; cp /usr/sbin/glassine /usr/sbin/glassine-switch-hook
first() { [ "$(head -n 1 /tmp/ran)" = "$1" ]; }
: > /tmp/ran
ok "screen: Power off shows it first (poweroff), then the hook and poweroff" "as kid $P poweroff && first 'screen poweroff' && grep -qx -- --user-shutdown /tmp/ran && [ \"\$(sed -n 3p /tmp/ran)\" = '' ] && [ -e /run/glassine-poweroff ]"
: > /tmp/ran
ok "screen: Restart shows it first (restart)" "as kid $P reboot && first 'screen restart'"
: > /tmp/ran
ok "screen: Restart fully shows it first (restart)" "as kid $P reboot-full && first 'screen restart'"
cp /usr/sbin/glassine /usr/sbin/glassine-slot; echo ANDROID_SLOT=a > /etc/glassine/slots.conf; : > /tmp/ran
ok "screen: Android once shows it after the loader's answer, before the reboot request" "echo 0 > /tmp/can.other:android; : > /tmp/ran; as kid $P android && first 'mark can-request other:android' && grep -qx 'screen other' /tmp/ran"
rm -f /tmp/can.other:android; : > /tmp/ran
ok "screen: Android refused (the loader takes none) shows nothing" "as kid $P android; ! grep -q screen /tmp/ran"
cp /usr/sbin/glassine /usr/sbin/glassine-slot; : > /tmp/ran
ok "screen: the permanent switch shows it after the slot switch (other)" "as kid $P android-default confirmed && first 'set-active a --successful' && grep -qx 'screen other' /tmp/ran"
printf '#!/bin/sh\nexit 1\n' > /usr/sbin/glassine-slot; : > /tmp/ran
ok "screen: a failed permanent switch shows nothing" "as kid $P android-default confirmed; ! grep -q screen /tmp/ran"
rm -f /etc/glassine/slots.conf; : > /tmp/ran
ok "screen: no second system shows nothing" "as kid $P android-default confirmed; ! grep -q screen /tmp/ran"
: > /tmp/ran
ok "screen: recovery and menu leave it to the session's stop (their request may be refused)" "as kid $P recovery && as kid $P menu && ! grep -q screen /tmp/ran"
rm -f /usr/sbin/glassine-shutdown-screen /usr/sbin/poweroff /usr/sbin/glassine-switch-hook
# ---- developer access (specs/031) ----
rm -rf /run/glassine/admin-auth
ok "devmode where the system hasn't got it: 3" "as anna $R devmode state; [ \$? = 3 ]"
printf '#!/bin/sh\necho "dev $*" >> /tmp/ran\n' > /usr/sbin/glassine-devmode; chmod +x /usr/sbin/glassine-devmode
FP=SHA256:dgvpqzwmpL4Jkwc8R0OEq/xJiBIoAggsU5HVWKBIJlQ
: > /tmp/ran
ok "devmode: turning on, waiting and allowing ask an administrator too" "for v in 'usb on' 'wifi on' 'wifi here' 'wifi keep on' pair \"allow $FP\"; do as anna $R devmode \$v; [ \$? = 77 ] || exit 1; done; ! ran dev"
ok "devmode: off and remove ask who isn't one" "for v in 'usb off' 'wifi off' 'wifi keep off' \"remove $FP\"; do as kid $R devmode \$v; [ \$? = 77 ] || exit 1; done; ! ran dev"
ok "devmode: an administrator turns off and removes without" "as anna $R devmode usb off && as anna $R devmode remove $FP && ran '^dev usb off' && ran '^dev remove SHA256:dgvp'"
ok "devmode: the state, refusing and ending the wait need nobody" "as kid $R devmode state && as kid $R devmode deny $FP && as kid $R devmode pair off && ran '^dev deny'"
: > /tmp/ran
ok "devmode: nothing but its own words, and a whole fingerprint" "auth anna annapass; for v in '' start stop 'offered a b c' 'usb' 'allow x' 'allow SHA256:' 'allow SHA256:a;b' 'allow SHA256:a b' 'state x' 'pair on'; do as anna $R devmode \$v; [ \$? = 2 ] || exit 1; done; ! ran dev"
ok "devmode: with the password" "as anna $R devmode wifi on && as anna $R devmode allow $FP && ran '^dev wifi on' && ran '^dev allow SHA256:dgvp'"
rm -f /usr/sbin/glassine-devmode
echo "$F failed"; [ $F = 0 ]
