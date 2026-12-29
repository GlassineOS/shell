#!/bin/sh
# glassine-when-there (spec 026, FR-012) on made-up devices; needs sh and awk only
set -u
cd "$(dirname "$0")/../.." || exit 1
P=$PWD/rootfs/usr/bin/glassine-when-there; T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
export GLASSINE_SYS=$T/sys GLASSINE_PROC=$T/proc GLASSINE_NEVER=$T/never
n=0 bad=0
is() { # is WHAT EXPECTED-STATUS BITS KIND
	GLASSINE_LONG_BIT=$3 sh "$P" -1 "$4"; got=$?; n=$((n + 1))
	if [ $got = "$2" ]; then echo "ok $1"; else echo "FAIL $1: status $got, expected $2"; bad=1; fi
}
keys() { mkdir -p "$T/sys/class/input/input$1/capabilities"; echo "$2" > "$T/sys/class/input/input$1/capabilities/key"; }
mkdir -p "$T/sys/class" "$T/proc"
is "nothing at all: no sound" 1 32 sound
is "nothing at all: no pen" 1 32 pen
is "nothing at all: no Bluetooth" 1 32 bluetooth
keys 0 "80000 0 0 0 100000 0 0 0"
keys 1 "400 0 0 0 0 0 0 0 0 0 0"
is "an e-book reader's keys and touch: no pen (32 bit)" 1 32 pen
keys 1 "400 0 0 0 0 0"
is "a touch screen: no pen (64 bit)" 1 64 pen
keys 2 "c03 0 0 0 0 0"
is "a pen (64 bit)" 0 64 pen
keys 2 "c03 0 0 0 0 0 0 0 0 0 0"
is "a pen (32 bit)" 0 32 pen
mkdir -p "$T/proc/asound"
is "a kernel with sound" 0 64 sound
rmdir "$T/proc/asound"; mkdir -p "$T/sys/class/bluetooth"
is "Bluetooth alone" 0 64 sound
is "Bluetooth" 0 64 bluetooth
rm -r "$T/sys/class/input/input2" "$T/sys/class/bluetooth"
GLASSINE_LONG_BIT=64 timeout 12 sh "$P" sound & w=$!
sleep 1; kill -0 $w 2>/dev/null && echo "ok it waits" || { echo "FAIL it did not wait"; bad=1; }
mkdir -p "$T/proc/asound"
if wait $w; then echo "ok sound that comes late is found"; else echo "FAIL late sound"; bad=1; fi
sh "$P" -1 nonsense 2>/dev/null; [ $? = 2 ] && echo "ok an unknown word is refused" || { echo "FAIL usage"; bad=1; }
# a device that says it never has it: no wait
echo sound > "$T/never"
timeout 3 sh "$P" sound; [ $? = 1 ] && echo "ok never there: ends at once" || { echo "FAIL never there"; bad=1; }
timeout 2 sh "$P" bluetooth; [ $? = 1 ] && { echo "FAIL another word counted as named"; bad=1; } || echo "ok only what is named"
rm "$T/never"
# the looks get rarer: the waits it asks for, with a stand-in for sleep that ends the test
rm -rf "$T/proc/asound"; mkdir "$T/bin"
printf '#!/bin/sh\necho $1 >> "%s/waits"\n[ $(wc -l < "%s/waits") -lt 14 ] || kill $PPID\n' "$T" "$T" > "$T/bin/sleep"; chmod 755 "$T/bin/sleep"
PATH=$T/bin:$PATH sh "$P" bluetooth 2>/dev/null
got=$(tr '\n' ' ' < "$T/waits")
[ "$got" = "5 10 15 20 25 30 35 40 45 50 55 60 60 60 " ] && echo "ok the looks get rarer, a minute at most" || { echo "FAIL waits: $got"; bad=1; }
exit $bad
