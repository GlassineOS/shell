#!/bin/sh
# SPDX-License-Identifier: GPL-2.0-or-later
# The carry list holds every file the fast defaults (glassine_defaults in
# glassine-session-sway) create: the defaults marker is carried, so a flag missing from
# the list is lost on the next update and never set again.
# It also holds every file under /etc that Settings' root helper and the first-run setup
# write: the language was missing, so each system update set the device back to English.
set -eu
cd "$(dirname "$0")/../.."
list=rootfs/usr/share/glassine/migrate.d/glassine-shell.list
fn=$(sed -n '/^glassine_defaults() {/,/^}/p' rootfs/usr/sbin/glassine-session-sway)
[ -n "$fn" ] || { echo "migrate: glassine_defaults not found"; exit 1; }
# flags from the "for f in ...; do ... : > /etc/glassine/$f" loops, and literal paths
loops=$(printf '%s\n' "$fn" | sed -n 's/^ *for f in \([a-z0-9 -]*\); do$/\1/p' | tr ' ' '\n')
paths=$(printf '%s\n' "$fn" | grep -oE '/etc/glassine/[a-z0-9.-]+' | sed 's|/etc/glassine/||')
fail=0; n=0
for f in $(printf '%s\n%s\n' "$loops" "$paths" | grep -v '^$' | grep -v '^defaults-$' | sort -u); do
	n=$((n + 1))
	if grep -qxF "/etc/glassine/$f" "$list"; then echo "ok   $f carried"
	else echo "FAIL $f is written by the fast defaults but not in $list"; fail=$((fail + 1)); fi
done
# what the helpers write; not the shell's: the list of the base system has the time zone,
# the host name and the network, the switch merges the accounts itself, glassine-deploy's
# settings come with the image
base='/etc/(localtime|timezone|hostname|hosts|NetworkManager/.*|passwd|group|shadow|subuid|subgid|skel|doas\.d/.*|glassine/(deploy|display|epd|slots|rotd)\.conf)'
m=0
for p in $(grep -hvE '^[[:space:]]*(#|//)' rootfs/usr/sbin/glassine-settings-root rust/root/src/bin/glassine-setup-apply.rs |
        grep -oE '/etc/[A-Za-z0-9_./-]+' | sed 's/\.new$//; s/\.setup$//; s/\.glassine$//; s/[./]*$//' | sort -u); do
	case $p in /etc/glassine) continue ;; esac
	echo "$p" | grep -Eqx "$base" && continue
	m=$((m + 1))
	if grep -qxF "$p" "$list"; then echo "ok   $p carried"
	else echo "FAIL $p is written by Settings or the setup but not in $list"; fail=$((fail + 1)); fi
done
[ "$m" -gt 5 ] || { echo "migrate: only $m files found in the root helpers"; exit 1; }
[ "$n" -gt 5 ] || { echo "migrate: only $n files found in glassine_defaults"; exit 1; }
echo "$fail failed"
[ "$fail" = 0 ]
