#!/bin/sh
# Host test of the keyboard's start script (rootfs/usr/bin/glassine-wvkbd) with a stand-in
# keyboard that logs its options: a tapped key stays pressed longer (--press-ms) only on a
# panel its kernel driver refreshes, and only with a keyboard that knows the option.
#   test.sh            exit 1 on a failed check
set -eu
D=$(cd "$(dirname "$0")" && pwd)
W=$(mktemp -d); trap 'rm -rf "$W"' EXIT
mkdir "$W/bin"; fail=0
printf '#!/bin/sh\n[ -e "%s/once" ] || exit 1\nrm "%s/once"\n' "$W" "$W" > "$W/bin/swaymsg"      # sway runs for one round
printf '#!/bin/sh\n:\n' > "$W/bin/sleep"
cat > "$W/bin/wvkbd-glassine" <<K
#!/bin/sh
[ "\$1" = --help ] && { cat "$W/help"; exit; }
echo "\$*" > "$W/args"
K
chmod 755 "$W"/bin/*
run() {     # $1: display.conf, $2: what the keyboard's --help names
    printf '%b' "$1" > "$W/display.conf"; echo "$2" > "$W/help"; : > "$W/once"; rm -f "$W/args"
    PATH="$W/bin:$PATH" HOME="$W" XDG_RUNTIME_DIR="$W" GLASSINE_DISPLAY_CONF="$W/display.conf" \
        sh "$D/../../rootfs/usr/bin/glassine-wvkbd" >/dev/null 2>&1 || :
}
check() { if [ "$2" = "$3" ]; then echo "ok   $1"; else echo "FAIL $1: '$2', not '$3'"; fail=1; fi; }
ms() { grep -oE -- '--press-ms [0-9]+' "$W/args" 2>/dev/null || echo none; }
run 'kind=epd\npanel=kernel\n' '--press-ms --predictor'
check "a panel the kernel refreshes: tapped keys stay pressed" "$(ms)" "--press-ms 400"
check "... the other options stay" "$(grep -c -- '--im --strip' "$W/args")" 1
run 'kind=epd\npanel=kernel\n' '--predictor'
check "a keyboard without the option: not given" "$(ms)" none
check "... it still starts" "$(grep -c -- '--hidden' "$W/args")" 1
run 'kind=epd\n' '--press-ms --predictor'
check "a panel with the daemon: as before" "$(ms)" none
run 'kind=drm\n' '--press-ms'
check "a normal screen: as before" "$(ms)" none
exit $fail
