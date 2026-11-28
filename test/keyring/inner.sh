#!/bin/sh
# Runs inside alpine as an ordinary account (see test.sh). The prompter is watched on the
# bus: gnome-keyring asks it for a password whenever it would need one from the person.
export XDG_RUNTIME_DIR=/tmp/rt; mkdir -m 700 $XDG_RUNTIME_DIR
K=/o/usr/lib/glassine/login-keyring
R=$HOME/.local/share/keyrings
F=0
ok() { if eval "$2"; then echo "ok   $1"; else echo "FAIL $1"; F=$((F+1)); fi; }
# login CMD: one session: the prompter watched, CMD run through login-keyring
login() {
    dbus-run-session -- sh -c '
        dbus-monitor --session "interface=org.gnome.keyring.internal.Prompter" > /tmp/mon 2>/dev/null & sleep 0.5
        '"$K"' sh -c "$1" > /tmp/out 2>&1; echo $? > /tmp/rc
        sleep 0.3; pkill -x gnome-keyring-d 2>/dev/null; pkill -f "^dbus-monitor" 2>/dev/null; :' sh "$1"
}
prompts() { grep -c 'member=BeginPrompting\|member=PerformPrompt' /tmp/mon; }
out() { cat /tmp/out; }

login 'echo s3cret | timeout 10 secret-tool store --label=t user x && timeout 10 secret-tool lookup user x'
ok "first login: a secret is kept and read back" "[ \"\$(out)\" = s3cret ] && [ \$(cat /tmp/rc) = 0 ]"
ok "... no password asked for" "[ \$(prompts) = 0 ]"
ok "... gnome-keyring's login keyring, the default" "[ -f $R/login.keyring ] && [ \"\$(cat $R/default)\" = login ]"
ok "... an empty password: a plain file, mode 600" "head -1 $R/login.keyring | grep -qx '\[keyring\]' && grep -qx 'display-name=Login' $R/login.keyring && [ \$(stat -c %a $R/login.keyring) = 600 ]"
cp $R/login.keyring /tmp/first
login 'timeout 10 secret-tool lookup user x'
ok "next login: open, the same secret, no prompt, the keyring as it was" "[ \"\$(out)\" = s3cret ] && [ \$(prompts) = 0 ] && cmp -s $R/login.keyring /tmp/first"
login 'exit 7'
ok "the command's own exit status" "[ \$(cat /tmp/rc) = 7 ]"
# a later device unlock: a password set on the same keyring; the secret stays, the
# keyring is then opened with that password (as pam_gnome_keyring does), nothing made anew
login 'python3 /t/set-password.py 1234'
ok "a password set on the login keyring: the file is encrypted" "head -c 12 $R/login.keyring | grep -q GnomeKeyring"
login 'printf 1234 | gnome-keyring-daemon --unlock --components=secrets >/dev/null && sleep 0.5 && timeout 10 secret-tool lookup user x'
ok "... opened with that password: the same secret, nothing moved" "[ \"\$(out | tail -1)\" = s3cret ] && [ \$(ls $R/*.keyring | wc -l) = 1 ]"
cp $R/login.keyring /tmp/pw
login 'true'
ok "... a keyring with a password is left as it is" "cmp -s $R/login.keyring /tmp/pw && [ \"\$(cat $R/default)\" = login ]"
echo "$F failed"; [ $F = 0 ]
