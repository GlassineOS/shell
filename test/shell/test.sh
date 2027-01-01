#!/bin/sh
# Host test of glassine-shell (spec 001 shell side: the bar's Home and screen
# buttons, Overview browse and move, divider mode, Home's launches) under stock
# sway headless (Alpine 3.24, pixman), in portrait and landscape and the three
# voices. glassine-swayd runs as in the session (this tree's; the last commit's
# when this tree's does not build: SWAYD=head forces it) behind a stand-in socket
# (proxy.py) that logs every verb the shell sends, so the checks read the verbs,
# not their effect. The shell's targets come from its GLASSINE_SHELL_HITS dump
# (hit.py); taps go through a virtual pointer (vptr.c), keys through wtype.
# Divider lists and Home's state are sent to the shell in glassine-swayd's
# contract format, the divider places taken from sway's tree (div.py).
# Shots: OUT/shots/VOICE-ORIENT-WHAT.png (grim); logs OUT/*.log. exit 1 on a
# failed check. sleep.sh: the sleep picture (spec 032);
# volume.sh: the volume keys (spec 034).
#   test.sh [OUT]      NOCAPS=1 / NONARROW=1 / NOSLEEP=1 / NOVOLUME=1: without caps.sh / narrow.sh / sleep.sh / volume.sh
#                      THEMES="white editorial stationery scrapbook" ORIENTS="portrait landscape" SWAYD=live|head
#   GLASSINE_UI_SCHEME=paper: the voices in the colours of a colour screen (spec 022)
set -eu
D=$(cd "$(dirname "$0")" && pwd)
R=$(cd "$D/../.." && pwd)
OUT=${1:-$D/out}
mkdir -p "$OUT"
rm -rf "$OUT/head" && mkdir -p "$OUT/head"
git -C "$R" archive HEAD src | tar -x -C "$OUT/head"
UI=$(sh "$R/test/ui.sh")          # GlassineOS/ui: the voices and the drawing (test/ui.sh)
# the image by its id: the tag is shared with other checkouts, which may rebuild it meanwhile
IMG=$(docker build -q -t glassine-shelltest "$D")
docker run --rm -e THEMES="${THEMES:-white editorial stationery scrapbook}" -e ORIENTS="${ORIENTS:-portrait landscape}" \
    -e NOCAPS="${NOCAPS:-}" -e NONARROW="${NONARROW:-}" -e NOSLEEP="${NOSLEEP:-}" -e NOVOLUME="${NOVOLUME:-}" -e SWAYD="${SWAYD:-live}" ${GLASSINE_UI_SCHEME:+-e GLASSINE_UI_SCHEME="$GLASSINE_UI_SCHEME"} -v "$R":/r:ro -v "$UI":/ui:ro -v "$OUT":/out "$IMG" sh /r/test/shell/run.sh
