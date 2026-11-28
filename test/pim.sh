#!/bin/sh
# Prints the path of a GlassineOS/pim checkout for the Accounts tests (the calendar and
# contacts service Settings' Accounts page talks to, and its test servers):
#   $GLASSINE_PIM if set, else ../pim beside this repository, else a clone of
#   GlassineOS/pim at $GLASSINE_PIM_REF (default: the version pinned in test/pim.ref) in test/pim/out.
set -eu
R=$(cd "$(dirname "$0")/.." && pwd)
if [ -n "${GLASSINE_PIM:-}" ]; then
    [ -f "$GLASSINE_PIM/data/org.glassine.Pim1.xml" ] || { echo "GLASSINE_PIM=$GLASSINE_PIM: not a GlassineOS/pim checkout" >&2; exit 1; }
    cd "$GLASSINE_PIM" && pwd
elif [ -f "$R/../pim/data/org.glassine.Pim1.xml" ]; then
    cd "$R/../pim" && pwd
else
    C=$R/test/pim/out
    if [ ! -d "$C/.git" ]; then
        mkdir -p "$R/test/pim"
        git clone -q https://github.com/GlassineOS/pim "$C" >&2
    fi
    ref=${GLASSINE_PIM_REF:-$(cat "$R/test/pim.ref")}
    git -C "$C" fetch -q --tags origin >&2
    git -C "$C" checkout -q --detach "origin/$ref" 2>/dev/null || git -C "$C" checkout -q --detach "$ref" >&2
    echo "$C"
fi
