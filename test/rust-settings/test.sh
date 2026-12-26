#!/bin/sh
# The trial of specs/025-rust-settings: builds the Rust Settings and holds it against the Python one.
# test.sh [compare|flow|measure ...] (all without an argument; measure runs alone, after the others)
#   compare  every Wi-Fi picture: four voices, both schemes' values, nine states, 17 windows
#   flow     the same taps and keys in both windows, with sample data and a stand-in nmcli
#   measure  time to the first picture and memory, on a tablet's and a reader's screen
# Everything is kept in rust/target/trial; the pictures that differ are in its cmp/ and live/.
set -eu
D=$(cd "$(dirname "$0")" && pwd)
REPO=$(cd "$D/../.." && pwd)
N=$REPO/rust/target/trial
UI=$(sh "$REPO/test/ui.sh")
WHAT=${*:-compare flow measure}
mkdir -p "$N/home/.local/share/fonts" "$N/home/.local/share/icons" "$N/live"
IMG=$(docker build -q "$D")
[ -d "$N/ui" ] && [ "$(git -C "$N/ui" rev-parse HEAD)" = "$(git -C "$UI" rev-parse HEAD)" ] || { rm -rf "$N/ui"; cp -r "$UI" "$N/ui"; }
[ "$(ls "$N/home/.local/share/fonts" | wc -l)" -ge 8 ] || sh "$REPO/fonts/fetch-fonts.sh" "$N/home/.local/share/fonts"
cp -r "$REPO/rootfs/usr/share/icons/glassine-mono" "$N/home/.local/share/icons/"
in_() {
    docker run --rm -u "$(id -u):$(id -g)" -v "$REPO":/src -v "$N":/s -w /src/rust -e HOME=/s/home -e CARGO_HOME=/s/home/cargo \
        -e PKG_CONFIG_PATH=/s/stage/lib/pkgconfig -e LD_LIBRARY_PATH=/s/stage/lib -e PYTHONPATH=/s/ui/python \
        -e GLASSINE_UI_LIB=/s/stage/lib/libglassine-ui.so.1 -e GSK_RENDERER=cairo -e PYTHONDONTWRITEBYTECODE=1 "$IMG" sh -c "$1"
}
P=/src/rust/target/release/glassine-settings
in_ 'set -e
make -s -C /s/ui install PREFIX=/s/stage >/dev/null
python3 tools/gen-theme /s/ui --check
cargo clippy --locked --release -q -- -D warnings
cargo test --locked --release -q 2>&1 | grep "test result"
cargo build --locked --release -q
X=/usr/share/wlr-protocols/unstable/wlr-virtual-pointer-unstable-v1.xml G=/s/live
wayland-scanner client-header $X $G/wlr-virtual-pointer-unstable-v1-client-protocol.h
wayland-scanner private-code $X $G/p.c
gcc -O2 -I$G -o $G/vptr /src/test/shell/vptr.c $G/p.c $(pkg-config --cflags --libs wayland-client)
fc-cache -f'
fail=0 pids=
case " $WHAT " in *" compare "*)
    for s in eink paper; do
        in_ "for v in white editorial stationery scrapbook; do GLASSINE_UI_SCHEME=$s python3 /src/test/rust-settings/compare.py /s/cmp/$s $P \$v & done; wait" > "$N/compare-$s.log" 2>&1 &
        pids="$pids $!"
    done ;;
esac
case " $WHAT " in *" flow "*) in_ "python3 /src/test/rust-settings/live.py /s/live $P flow 1404x1768 2" > "$N/flow.log" 2>&1 & flow=$! ;; esac
for p in $pids; do wait "$p" || fail=1; done
[ -z "$pids" ] || { grep -h 'the same$' "$N"/compare-*.log; sed -n 's/^DIFF [^:]*: \(.*\), in.*/\1/p' "$N"/compare-*.log | sort | uniq -c; }
[ -z "${flow:-}" ] || { wait "$flow" || fail=1; cat "$N/flow.log"; }
case " $WHAT " in *" measure "*)
    in_ "python3 /src/test/rust-settings/live.py /s/live $P measure 1404x1768 2; python3 /src/test/rust-settings/live.py /s/live $P measure 1072x1448 2.645" ;;
esac
exit $fail
