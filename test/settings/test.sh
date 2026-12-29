#!/bin/sh
# Settings and the first-run setup (rust/, specs/025-rust-settings): built, then used as a person does.
# test.sh [pages|flow|hand|bt|acc|start|setup|helpers|sizes|theme|pim|words|tools|fraction|languages|measure ...] (all without an argument; measure runs alone, after the others)
#   pages    every page and state at 13 windows in greys, four in colour (EVERY=1: each in all four voices); and every step of the setup
#   flow     taps and keys, with sample data and a stand-in nmcli
#   hand     writing in the pen's area, and copying
#   bt       one light and a radio: pairing with a stand-in for BlueZ
#   acc      adding an account of a stand-in service, typed with a stand-in input method
#   start    the command line: one window at a time; following the theme and the text size
#   setup    the first-run setup from nothing to the desktop account, in a container of its own
#   helpers  the network's password agent, the update notice, the password check, applying the setup
#   sizes    every page at the interface and text sizes: rules on whole device pixels, tap targets
#   theme    glassine-theme-apply, and the setup's packs
#   pim      the Accounts page against the real calendar service and test servers (test/accounts)
#   words    the word suggestions, with this repository's glassine-predict
#   tools    the assistant's settings tools (glassine-settings tools)
#   languages  (specs/028-languages) the catalogues are whole; every page in a test language, for texts that were
#            missed, and in German, for texts that are cut off; the language chosen on its page
#   fraction a window on an output of a fractional scale
#   measure  time to the first picture and memory, on a tablet's and a reader's screen
# Everything is kept in rust/target/test; the pictures of the windows in its live/.
set -eu
D=$(cd "$(dirname "$0")" && pwd)
REPO=$(cd "$D/../.." && pwd)
N=$REPO/rust/target/test
UI=$(sh "$REPO/test/ui.sh")
WHAT=${*:-pages flow hand bt acc start setup helpers sizes theme pim words tools fraction languages measure}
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
# (one at a time: side by side they crashed now and then; and a crash fails here, not only a failed test)
cargo test --locked --release -q -- --test-threads=1 >/s/cargo-test.log 2>&1 || { tail -40 /s/cargo-test.log; exit 1; }
grep "test result" /s/cargo-test.log
cargo build --locked --release -q
X=/usr/share/wlr-protocols/unstable/wlr-virtual-pointer-unstable-v1.xml G=/s/live
wayland-scanner client-header $X $G/wlr-virtual-pointer-unstable-v1-client-protocol.h
wayland-scanner private-code $X $G/p.c
gcc -O2 -I$G -o $G/vptr /src/test/shell/vptr.c $G/p.c $(pkg-config --cflags --libs wayland-client)
for x in /src/src/wayland/protocols/input-method-unstable-v2.xml /usr/share/wayland-protocols/unstable/text-input/text-input-unstable-v3.xml; do
    wayland-scanner private-code $x $G/$(basename $x .xml).c
done
wayland-scanner client-header /src/src/wayland/protocols/input-method-unstable-v2.xml $G/input-method-unstable-v2-client-protocol.h
gcc -O2 -I$G -o $G/im /src/test/settings/im.c $G/input-method-unstable-v2.c $G/text-input-unstable-v3.c $(pkg-config --cflags --libs wayland-client)
fc-cache -f'
fail=0 pids=
cores=$(nproc)
shards=$(seq 0 $((cores - 1)))
case " $WHAT " in *" pages "*)
    for i in $shards; do
        in_ "a=0; export EVERY=${EVERY:-}; for s in eink paper; do for t in all setup; do SHARD=$i/$cores GLASSINE_UI_SCHEME=\$s python3 /src/test/settings/pages.py $P \$t white editorial stationery scrapbook || a=1; done; done; exit \$a" > "$N/pages-$i.log" 2>&1 &
        pids="$pids $!"
    done
    for p in $pids; do wait "$p" || fail=1; done
    for i in $shards; do cat "$N/pages-$i.log"; done | sort | uniq -c ;;
esac
case " $WHAT " in *" sizes "*)
    for i in $shards; do
        in_ "SHARD=$i/$cores python3 /src/test/settings/sizes.py $P" > "$N/sizes-$i.log" 2>&1 &
        sizes="${sizes:-} $!"
    done
    for p in $sizes; do wait "$p" || fail=1; done
    for i in $shards; do cat "$N/sizes-$i.log"; done ;;
esac
case " $WHAT " in *" languages "*)
    python3 "$REPO/tools/i18n" check || fail=1
    in_ "python3 /src/tools/i18n compile /s/locale && GLASSINE_LOCALEDIR=/s/locale cargo test --locked --release -q -p glassine-settings -- --ignored --exact language::tests::chosen_on_its_page 2>&1 | grep 'test result: ok. 1 passed'" || { echo "FAIL the language chosen on its page"; fail=1; }
    langs=
    for i in $shards; do
        in_ "a=0; for t in all setup; do SHARD=$i/$cores python3 /src/test/settings/languages.py $P \$t || a=1; done; exit \$a" > "$N/languages-$i.log" 2>&1 &
        langs="$langs $!"
    done
    for p in $langs; do wait "$p" || fail=1; done
    for i in $shards; do cat "$N/languages-$i.log"; done | sort -u ;;
esac
case " $WHAT " in *" pim "*|*" words "*)
    # (the test program with the driver in it)
    d=$(in_ "cargo test --locked --release --no-run -p glassine-settings 2>&1" | sed -n 's/.*Executable.*(\(.*\)).*/\1/p')
    [ -n "$d" ] || exit 1 ;;
esac
case " $WHAT " in *" words "*) in_ "python3 /src/test/settings/words.py /src/rust/$d" > "$N/words.log" 2>&1 & words=$! ;; esac
case " $WHAT " in *" tools "*) AS=0 in_ "python3 /src/test/settings/tools.py $P /src/rootfs/usr/share/glassine/tools/org.glassine.Settings.json" > "$N/tools.log" 2>&1 & tools=$! ;; esac
case " $WHAT " in *" fraction "*) in_ "python3 /src/test/settings/live.py /s/live $P fraction 1872x1400 1.6" > "$N/fraction.log" 2>&1 & fraction=$! ;; esac
case " $WHAT " in *" pim "*)
    { sh "$REPO/test/accounts/test.sh" "$REPO/rust/$d" "$REPO/rust/target/release/glassine-settings"; } > "$N/pim.log" 2>&1 & pim=$! ;;
esac
case " $WHAT " in *" flow "*) in_ "python3 /src/test/settings/live.py /s/live $P flow 1404x1768 2" > "$N/flow.log" 2>&1 & flow=$! ;; esac
case " $WHAT " in *" hand "*) in_ "python3 /src/test/settings/live.py /s/live $P hand 1404x1768 2" > "$N/hand.log" 2>&1 & hand=$! ;; esac
case " $WHAT " in *" bt "*) in_ "python3 /src/test/settings/live.py /s/live $P bt 1404x1768 2" > "$N/bt.log" 2>&1 & bt=$! ;; esac
case " $WHAT " in *" acc "*) in_ "python3 -W ignore /src/test/settings/live.py /s/live $P acc 1404x1768 2" > "$N/acc.log" 2>&1 & acc=$! ;; esac
case " $WHAT " in *" setup "*) AS=0 in_ "python3 -W ignore /src/test/settings/live.py /s/live $P setup 1404x1768 2; a=\$?; chown -R $ME /s/live; exit \$a" > "$N/setup.log" 2>&1 & setup=$! ;; esac
case " $WHAT " in *" start "*) in_ "python3 -W ignore /src/test/settings/live.py /s/live $P start 1404x1768 2" > "$N/start.log" 2>&1 & start=$! ;; esac
case " $WHAT " in *" helpers "*)
    { AS=0 in_ "dbus-run-session -- python3 -W ignore /src/test/settings/agents.py ${P%/*}/glassine-nm-agent ${P%/*}/glassine-update-notice" &&
      sh "$REPO/test/admin-auth/test.sh" "$REPO/rust/target/release" && sh "$REPO/test/setup/apply-test.sh" "$REPO/rust/target/release" "$N/stage/lib"; } > "$N/helpers.log" 2>&1 & helpers=$! ;;
esac
case " $WHAT " in *" theme "*)
    { AS=0 in_ "python3 /src/test/settings/standin_font.py \"\$(fc-match -f '%{file}' 'DejaVu Serif')\" /tmp/standin.ttf && sh /src/test/settings/theme_apply.sh /src /tmp/standin.ttf" &&
      sh "$REPO/test/setup/packs.sh"; } > "$N/theme.log" 2>&1 & theme=$! ;;
esac
[ -z "${theme:-}" ] || { wait "$theme" || fail=1; cat "$N/theme.log"; }
[ -z "${flow:-}" ] || { wait "$flow" || fail=1; cat "$N/flow.log"; }
[ -z "${hand:-}" ] || { wait "$hand" || fail=1; cat "$N/hand.log"; }
[ -z "${bt:-}" ] || { wait "$bt" || fail=1; cat "$N/bt.log"; }
[ -z "${acc:-}" ] || { wait "$acc" || fail=1; cat "$N/acc.log"; }
[ -z "${setup:-}" ] || { wait "$setup" || fail=1; cat "$N/setup.log"; }
[ -z "${start:-}" ] || { wait "$start" || fail=1; cat "$N/start.log"; }
[ -z "${words:-}" ] || { wait "$words" || fail=1; cat "$N/words.log"; }
[ -z "${tools:-}" ] || { wait "$tools" || fail=1; cat "$N/tools.log"; }
[ -z "${fraction:-}" ] || { wait "$fraction" || fail=1; cat "$N/fraction.log"; }
[ -z "${pim:-}" ] || { wait "$pim" || fail=1; cat "$N/pim.log"; }
[ -z "${helpers:-}" ] || { wait "$helpers" || fail=1; cat "$N/helpers.log"; }
case " $WHAT " in *" measure "*)
    in_ "python3 /src/test/settings/live.py /s/live $P measure 1404x1768 2; python3 /src/test/settings/live.py /s/live $P measure 1072x1448 2.645" ;;
esac
exit $fail
