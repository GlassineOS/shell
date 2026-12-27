#!/bin/sh
# (see test.sh) the shell in German, and a change of language while it runs (specs/028-languages):
# what is drawn, an app's name from its desktop file, what is started afterwards, and back
set -u
T=/r/test/shell B=/tmp/b LW=702 LH=936
export HOME=/tmp/home-lang XDG_RUNTIME_DIR=/tmp/rt-lang GLASSINE_SYSFS=/tmp/sys-lang GLASSINE_LOCALEDIR=/tmp/loc-lang GLASSINE_LOCALE_FILE=/tmp/lang.sh
HITS=$XDG_RUNTIME_DIR/hits L=/out/shell-lang.log
mkdir -p -m 700 $XDG_RUNTIME_DIR; mkdir -p $HITS $HOME/.local/share/applications $HOME/.config/glassine $GLASSINE_SYSFS/class/backlight/backlight
echo 100 > $GLASSINE_SYSFS/class/backlight/backlight/max_brightness; echo 40 > $GLASSINE_SYSFS/class/backlight/backlight/brightness; echo raw > $GLASSINE_SYSFS/class/backlight/backlight/type
printf '8.943 HEADLESS-1\n' > $HOME/.config/glassine/output-density
fail=0
expect() { if [ "$2" = "$3" ]; then echo "ok   language: $1"; else echo "FAIL language: $1"; echo "     got: $2 | want: $3"; fail=1; fi; }
soon() { for _ in $(seq 75); do got=$(eval "$3"); [ "$got" = "$2" ] && break; sleep 0.2; done; expect "$1" "$got" "$2"; }
sh_() { $B/glassine-shell "$@"; sleep 1; }
speak() { printf 'export LANG=%s\n' "$1" > $GLASSINE_LOCALE_FILE; [ -z "${2:-}" ] || printf 'export LC_TIME=%s\n' "$2" >> $GLASSINE_LOCALE_FILE; }
pic() { grim -t ppm -g "0,60 702x876" /tmp/lang-$1.ppm; }      # (below the bar with its clock)
rows() { grim -t ppm -g "150,350 390x180" /tmp/lang-$1.ppm; }    # (Restart fully to Power off, without an app's name)
same() { if cmp -s "$1" "$2"; then echo same; else echo other; fi; }
python3 /r/tools/i18n compile $GLASSINE_LOCALEDIR || exit 1
# (the German names before the plain ones, and another language's after them)
printf '[Desktop Entry]\nType=Application\nName[de]=Rechner\nName=Calculator\nName[fr]=Calculatrice\nExec=sh -c "env > /tmp/lang.env; exec foot -a calc sleep 600"\nIcon=accessories-calculator-symbolic\n' > $HOME/.local/share/applications/calc.desktop
speak en_GB.UTF-8
printf 'output HEADLESS-1 resolution 1404x1872 scale 2 bg #ffffff solid_color\n' > /tmp/sway-lang.conf
WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 $B/sway -c /tmp/sway-lang.conf >/out/sway-lang.log 2>&1 &
SWAYPID=$!
for i in $(seq 1 50); do ls $XDG_RUNTIME_DIR/sway-ipc.* >/dev/null 2>&1 && break; sleep 0.2; done
export SWAYSOCK=$(ls $XDG_RUNTIME_DIR/sway-ipc.*) WAYLAND_DISPLAY=wayland-1
GLASSINE_SHELL_HITS=$HITS $B/glassine-shell -v >$L 2>&1 &
sleep 2
swaymsg -q 'exec foot -a calc sleep 600'; sleep 1
title() { grep -o 'overview: screen 1: .*' $L | tail -1 | cut -d' ' -f4-; }
sh_ toggle overview; soon "an app's plain name in English" "Calculator" 'echo "$(title)"'; sh_ close
sh_ toggle power; pic en
speak de_DE.UTF-8 en_GB.UTF-8; $B/glassine-shell locale
soon "an open popup follows at once" "other" 'pic de; same /tmp/lang-en.ppm /tmp/lang-de.ppm'
grim /out/shots/german-power.png; sh_ close
for v in quick notices overview; do sh_ toggle $v; grim /out/shots/german-$v.png; sh_ close; done
soon "an app's German name" "Rechner" 'echo "$(title)"'
rm -f /tmp/lang.env; $B/glassine-shell launch calc
soon "an app started now has the language and the formats" "LANG=de_DE.UTF-8 LC_TIME=en_GB.UTF-8" 'grep -E "^(LANG|LC_TIME)=" /tmp/lang.env 2>/dev/null | sort | tr "\n" " " | sed "s/ $//"'
swaymsg -q kill; sleep 1
sh_ toggle power; pic de
speak en_GB.UTF-8; $B/glassine-shell locale
soon "back in English" "other" 'pic en; same /tmp/lang-de.ppm /tmp/lang-en.ppm'
sleep 1; rows en; sh_ close
# a language without a catalogue, and a damaged one: English, nothing breaks
speak fr_FR.UTF-8; sh_ locale; sh_ toggle overview; soon "no French catalogue: apps' French names only" "Calculatrice" 'echo "$(title)"'; sh_ close
head -c 900 $GLASSINE_LOCALEDIR/de/LC_MESSAGES/glassine-shell.mo > /tmp/cut.mo; cp /tmp/cut.mo $GLASSINE_LOCALEDIR/de/LC_MESSAGES/glassine-shell.mo
speak de_DE.UTF-8; sh_ locale; sh_ toggle power
soon "a damaged catalogue: English" "same" 'rows cut; same /tmp/lang-en.ppm /tmp/lang-cut.ppm'
kill $SWAYPID; sleep 0.5
exit $fail
