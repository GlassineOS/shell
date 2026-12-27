#!/bin/sh
# The trial of specs/025-rust-settings: builds the Rust Settings and holds it against the Python one.
# test.sh [compare|flow|hand|bt|acc|start|setup|helpers|sizes|pim|words|fraction|measure ...] (all without an argument; measure runs alone, after the others)
#   compare  every page: four voices, 17 windows in greys, four in colour; and every step of the setup
#   flow     the same taps and keys in both windows, with sample data and a stand-in nmcli
#   hand     writing in the pen's area, and copying
#   bt       one light and a radio: pairing with a stand-in for BlueZ
#   acc      adding an account of a stand-in service, typed with a stand-in input method
#   start    the command line: one window at a time; following the theme and the text size
#   setup    the first-run setup from nothing to the desktop account, in a container of its own
#   helpers  the network's password agent, the update notice, the password check, applying the setup
#   sizes    every page at the interface and text sizes: rules on whole device pixels, tap targets
#   pim      the Accounts page against the real calendar service and test servers
#   words    the word suggestions, with this repository's glassine-predict
#   fraction a window on an output of a fractional scale
#   measure  time to the first picture and memory, on a tablet's and a reader's screen
# Everything is kept in rust/target/trial; the pictures that differ are in its cmp/ and live/.
set -eu
D=$(cd "$(dirname "$0")" && pwd)
REPO=$(cd "$D/../.." && pwd)
N=$REPO/rust/target/trial
UI=$(sh "$REPO/test/ui.sh")
WHAT=${*:-compare flow hand bt acc start setup helpers sizes pim words fraction measure}
mkdir -p "$N/home/.local/share/fonts" "$N/home/.local/share/icons" "$N/live"
IMG=$(docker build -q "$D")
[ -d "$N/ui" ] && [ "$(git -C "$N/ui" rev-parse HEAD)" = "$(git -C "$UI" rev-parse HEAD)" ] || { rm -rf "$N/ui"; cp -r "$UI" "$N/ui"; }
[ "$(ls "$N/home/.local/share/fonts" | wc -l)" -ge 8 ] || sh "$REPO/fonts/fetch-fonts.sh" "$N/home/.local/share/fonts"
cp -r "$REPO/rootfs/usr/share/icons/glassine-mono" "$N/home/.local/share/icons/"
ME=$(id -u):$(id -g)
in_() {
    docker run --rm -u "${AS:-$ME}" -v "$REPO":/src -v "$N":/s -w /src/rust -e HOME=/s/home -e CARGO_HOME=/s/home/cargo \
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
for x in /src/src/wayland/protocols/input-method-unstable-v2.xml /usr/share/wayland-protocols/unstable/text-input/text-input-unstable-v3.xml; do
    wayland-scanner private-code $x $G/$(basename $x .xml).c
done
wayland-scanner client-header /src/src/wayland/protocols/input-method-unstable-v2.xml $G/input-method-unstable-v2-client-protocol.h
gcc -O2 -I$G -o $G/im /src/test/rust-settings/im.c $G/input-method-unstable-v2.c $G/text-input-unstable-v3.c $(pkg-config --cflags --libs wayland-client)
fc-cache -f'
fail=0 pids=
case " $WHAT " in *" compare "*)
    # programs of their own (forked ones lock up): twelve for the greys, four for the colours
    for i in 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15; do
        s=eink h=$i/12
        [ $i -lt 12 ] || { s=paper; h=$((i - 12))/4; }
        in_ "SHARD=$h GLASSINE_UI_SCHEME=$s python3 /src/test/rust-settings/compare.py /s/cmp/$s $P all white editorial stationery scrapbook; a=\$?; SHARD=$h GLASSINE_UI_SCHEME=$s python3 /src/test/rust-settings/compare.py /s/cmp/$s $P setup white editorial stationery scrapbook && exit \$a" > "$N/compare-$i.log" 2>&1 &
        pids="$pids $!"
    done ;;
esac
case " $WHAT " in *" sizes "*)
    for i in 0 1 2 3 4 5 6 7; do
        in_ "SHARD=$i/8 python3 /src/test/rust-settings/sizes.py $P" > "$N/sizes-$i.log" 2>&1 &
        sizes="${sizes:-} $!"
    done ;;
esac
case " $WHAT " in *" pim "*|*" words "*)
    # (the test program with the driver in it)
    d=$(in_ "cargo test --locked --release --no-run -p glassine-settings 2>&1" | sed -n 's/.*Executable.*(\(.*\)).*/\1/p')
    [ -n "$d" ] || exit 1 ;;
esac
case " $WHAT " in *" words "*) in_ "python3 /src/test/rust-settings/words.py /src/rust/$d" > "$N/words.log" 2>&1 & words=$! ;; esac
case " $WHAT " in *" fraction "*) in_ "python3 /src/test/rust-settings/live.py /s/live $P fraction 1872x1400 1.6" > "$N/fraction.log" 2>&1 & fraction=$! ;; esac
case " $WHAT " in *" pim "*)
    { sh "$D/real_pim.sh" "$REPO/rust/$d" "$REPO/rust/target/release/glassine-settings"; } > "$N/pim.log" 2>&1 & pim=$! ;;
esac
case " $WHAT " in *" flow "*) in_ "python3 /src/test/rust-settings/live.py /s/live $P flow 1404x1768 2" > "$N/flow.log" 2>&1 & flow=$! ;; esac
case " $WHAT " in *" hand "*) in_ "python3 /src/test/rust-settings/live.py /s/live $P hand 1404x1768 2" > "$N/hand.log" 2>&1 & hand=$! ;; esac
case " $WHAT " in *" bt "*) in_ "python3 /src/test/rust-settings/live.py /s/live $P bt 1404x1768 2" > "$N/bt.log" 2>&1 & bt=$! ;; esac
case " $WHAT " in *" acc "*) in_ "python3 -W ignore /src/test/rust-settings/live.py /s/live $P acc 1404x1768 2" > "$N/acc.log" 2>&1 & acc=$! ;; esac
case " $WHAT " in *" setup "*) AS=0 in_ "python3 -W ignore /src/test/rust-settings/live.py /s/live $P setup 1404x1768 2; a=\$?; chown -R $ME /s/live; exit \$a" > "$N/setup.log" 2>&1 & setup=$! ;; esac
case " $WHAT " in *" start "*) in_ "python3 -W ignore /src/test/rust-settings/live.py /s/live $P start 1404x1768 2" > "$N/start.log" 2>&1 & start=$! ;; esac
case " $WHAT " in *" helpers "*)
    { AS=0 in_ "dbus-run-session -- python3 -W ignore /src/test/rust-settings/agents.py ${P%/*}/glassine-nm-agent ${P%/*}/glassine-update-notice" &&
      sh "$REPO/test/admin-auth/test.sh" "$REPO/rust/target/release" && sh "$REPO/test/setup/apply-test.sh" "$REPO/rust/target/release"; } > "$N/helpers.log" 2>&1 & helpers=$! ;;
esac
for p in $pids; do wait "$p" || fail=1; done
[ -z "$pids" ] || { awk '/the same$/{a+=$2;b+=$4} END{print a" of "b" pictures the same"}' "$N"/compare-*.log; grep -h '^REAL' "$N"/compare-*.log || true; }
[ -z "${flow:-}" ] || { wait "$flow" || fail=1; cat "$N/flow.log"; }
[ -z "${hand:-}" ] || { wait "$hand" || fail=1; cat "$N/hand.log"; }
[ -z "${bt:-}" ] || { wait "$bt" || fail=1; cat "$N/bt.log"; }
[ -z "${acc:-}" ] || { wait "$acc" || fail=1; cat "$N/acc.log"; }
[ -z "${setup:-}" ] || { wait "$setup" || fail=1; cat "$N/setup.log"; }
[ -z "${start:-}" ] || { wait "$start" || fail=1; cat "$N/start.log"; }
[ -z "${words:-}" ] || { wait "$words" || fail=1; cat "$N/words.log"; }
[ -z "${fraction:-}" ] || { wait "$fraction" || fail=1; cat "$N/fraction.log"; }
[ -z "${pim:-}" ] || { wait "$pim" || fail=1; cat "$N/pim.log"; }
for p in ${sizes:-}; do wait "$p" || fail=1; done
[ -z "${sizes:-}" ] || cat "$N"/sizes-[0-7].log
[ -z "${helpers:-}" ] || { wait "$helpers" || fail=1; cat "$N/helpers.log"; }
case " $WHAT " in *" measure "*)
    in_ "python3 /src/test/rust-settings/live.py /s/live $P measure 1404x1768 2; python3 /src/test/rust-settings/live.py /s/live $P measure 1072x1448 2.645" ;;
esac
exit $fail
