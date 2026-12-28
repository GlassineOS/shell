#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-2.0-or-later
"""The interface size and the text size in Settings' pages (spec 012 FR-020 to FR-024b), from outside:
pictures and --markers of the built program.   sizes.py PROGRAM [VOICE...]     SHARD=I/N: every Nth page

- Default: a page drawn with nothing said is the page drawn at factor 2 on a panel of 8.943 px per mm
  with a text size of 100 %, pixel for pixel;
- every step (80, 90, 100, 120 %) on a portrait and a landscape panel: the card fills the window, no
  row is outside it, a paged page shows no fewer rows at a smaller step (among those with the same
  header), and rules, header and card's edge have whole device pixels of their own colour;
- text of 125 and 150 %: no row is lower than at 100 %;
- no tap target is under 7 mm either way, at each step, on displays of 3 to 25 px per mm.
How large each text style is drawn is glassine-ui's (text_px, tested there); every text goes through it."""
import json
import os
import subprocess
import sys
import tempfile

import cairo

prog, voices = sys.argv[1], sys.argv[2:] or ["white", "editorial", "stationery", "scrapbook"]
sys.path[:0] = ["/src/rust/tools/themes"]
from glassine_ui import paint as P  # noqa: E402
from glassine_ui import size as S  # noqa: E402
from settings import THEMES  # noqa: E402

PAGES = ("wifi wifi-net wifi-new bt bt-dev bt-add sound light light-range eink render-apps apps origins app power "
         "keyboard kb-langs kb-words gestures appearance time-zone time-city storage about developer developer-add admin-auth packages "
         "eink#1 keyboard#3 power#3 screen-size:unknown screen-size:set screen-size:elsewhere appearance:unknown "
         "accounts@two accounts@every accounts@dav-typing accounts@refused accounts@cert accounts@browser-link accounts@choose "
         "accounts@leaves accounts@account-signin accounts@remove accounts@versions accounts@import").split()
i, n = map(int, os.environ.get("SHARD", "0/1").split("/"))
PAGES = PAGES[i::n]
WINS = {"full": "702x884", "column": "350x884", "row": "702x441", "quarter": "350x441"}
PANEL = 8.943
RULED = ("tog", "item", "seg", "slider", "kv", "radio", "section-head", "step")
D = tempfile.mkdtemp()
fail = drawn = 0


def check(ok, what):
    global fail
    if not ok:
        fail += 1
        print("FAIL " + what, flush=True)


class Pic:
    def __init__(self, page, voice, *a):
        global drawn
        drawn += 1
        page, _, acc = page.partition("@")
        page, _, scr = page.partition(":")
        env = dict(os.environ, **({"GLASSINE_DEMO_SCREEN": scr} if scr else {}))
        a = [*a, *(["--acc", acc] if acc else []), *(["--pw", "kranich"] if page == "wifi-new" else []), *(["--pw", "secret", "--auth-err"] if page == "admin-auth" else [])]
        subprocess.run([prog, "--demo", "--render", D + "/p.png", "--markers", D + "/m.json", "--page", page, "--theme", voice, *a], check=True, env=env)
        s = cairo.ImageSurface.create_from_png(D + "/p.png")
        self.w, self.h, self.stride, self.d = s.get_width(), s.get_height(), s.get_stride(), bytes(s.get_data())
        with open(D + "/m.json") as f:
            self.m = json.load(f)

    def px(self, x, y):
        o = y * self.stride + x * 4
        return self.d[o + 2], self.d[o + 1], self.d[o]

    def taps(self, mm, what):
        for x, y, w, h in self.m["taps"]:
            check(w * mm >= 7 - 1e-6 and h * mm >= 7 - 1e-6, "%s: a tap target of %.2f x %.2f mm" % (what, w * mm, h * mm))

    def rule(self, f, x0, x1, y, bd, what):
        """a rule from x0 to x1 with its lower edge at y: a row of device pixels in its colour"""
        b = P.border(bd)
        if not b:
            return
        col, a, z = tuple(round(v * 255) for v in b[2][:3]), int(x0 * f) + 2, min(int(x1 * f) - 2, self.w)
        if b[1] in ("pencil", "wavy"):                  # drawn by hand: any row near it
            rows = range(max(0, int((y - 5) * f)), min(self.h, int((y + 4) * f)))
            got = sum(any(self.px(x, r)[0] <= (255 + col[0]) / 2 for r in rows) for x in range(a, z))
            return check(got >= .8 * (z - a), "%s: gaps in the rule (%d of %d px)" % (what, got, z - a))
        got = max(sum(self.px(x, r) == col for x in range(a, z)) for r in range(max(0, int(y * f) - 4), min(self.h, int(y * f) + 3)))
        check(got >= (.9 if b[1] == "solid" else .15) * (z - a), "%s: no whole row of device pixels in the rule's colour (%d of %d)" % (what, got, z - a))


def at(density, percent, *a):
    f = S.factor(density, percent)
    return f, S.mm_per_px(f, density), ["--factor", repr(f), "--density", repr(density), *a]


for v in voices:
    t = THEMES[v]
    for pg in PAGES:
        for wn, size in WINS.items():
            what = "Default %s %s %s" % (v, wn, pg)
            for _ in range(2):                          # (twice: the clock can go on between the two)
                a, b = Pic(pg, v, "--size", size), Pic(pg, v, "--size", size, "--factor", "2.0", "--density", repr(PANEL), "--text", "100")
                if a.d == b.d:
                    break
            check(a.d == b.d, what + ": not the plain picture")
            b.taps(2 / PANEL, what)
        for way, px in (("portrait", "1404x1768"), ("landscape", "1872x1300")):
            shown = {}
            for pct in S.STEPS:
                f, mm, a = at(PANEL, pct, "--px", px)
                what = "%d %% %s %s %s" % (pct, way, v, pg)
                p = Pic(pg, v, *a)
                x, y, w, h = p.m["card"]
                W, H = (int(s) / f for s in px.split("x"))
                check(x + w < W and abs(y + h + y + 8 - H) < 1e-6, what + ": the card does not fill the window")
                rows = [r for r in p.m["widgets"] if r["kind"] != "pager"]
                for r in p.m["widgets"]:
                    check(r["x"] >= x and r["x"] + r["w"] <= x + w + 1e-6 and (r["kind"] == "pager" or r["y"] + r["h"] <= y + h + 1), what + ": a row outside the card: %r" % r)
                if "paged" in p.m["fit"]:
                    shown.setdefault(p.m["header"], []).append(len(rows))
                p.taps(mm, what)
                if f == int(f):
                    continue
                top = p.m["widgets"][0]["y"] - 2 if rows else y       # (the first row is 2 under the header's rule)
                p.rule(f, x + 2, x + w - 2, top, t["headRule"], what + " header")
                ink, hand, my = tuple(round(c * 255) for c in P.color(t["ink"])[:3]), "pencil" in t["cardBorder"], int((y + h / 2) * f)
                near = range(int((x - 4 * hand) * f) - 2, int((x + 4 * hand) * f) + 4)
                check(any(p.px(c, my) == ink or hand and any(p.px(c, r)[0] < 128 for r in range(my - 8, my + 9)) for c in near), what + ": the card's edge has no device pixel of its colour")
                for r in rows if not p.m["sheet"] else []:
                    if r["kind"] in RULED and r["y"] + r["h"] < y + h - 2:
                        p.rule(f, r["x"], r["x"] + r["w"], r["y"] + r["h"], t["sepSoft" if r["kind"] == "section-head" else "sep"], "%s %s %s" % (what, r["kind"], r["label"]))
            for head, l in shown.items():
                check(l == sorted(l, reverse=True), "%s %s %s: a smaller step shows fewer rows: %r" % (way, v, pg, l))
        was = {(r["kind"], r["label"]): r["h"] for r in Pic(pg, v, "--density", repr(PANEL)).m["widgets"]}
        for text in ("125", "150"):
            for pct in (100, 80) if v == "white" else (100,):
                f, mm, a = at(PANEL, pct, "--px", "1404x1768", "--text", text)
                p, what = Pic(pg, v, *a), "text %s %% at %d %% %s %s" % (text, pct, v, pg)
                p.taps(mm, what)
                for r in p.m["widgets"] if pct == 100 else []:
                    if r["kind"] not in ("pager", "themes", "curve"):
                        check(r["h"] >= was.get((r["kind"], r["label"]), 0) - .02, what + ": a row lower than at 100 %%: %r" % r)
        if v == "white":
            for density in (3.0, S.FALLBACK_DENSITY, 4.6, 6.0, 8.7, PANEL, 13.0, 13.8, 25.0):
                for pct in S.STEPS:
                    for wn in ("full", "quarter"):
                        f, mm, a = at(density, pct, "--size", WINS[wn])
                        Pic(pg, v, *a).taps(mm, "%g px/mm %d %% %s %s" % (density, pct, wn, pg))
print("%s   %d pictures of %d pages: sizes, rules and tap targets" % ("FAIL" if fail else "ok", drawn, len(PAGES)))
sys.exit(1 if fail else 0)
