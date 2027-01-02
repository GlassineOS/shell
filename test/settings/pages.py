#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-2.0-or-later
"""pages.py PROGRAM TOPIC[,TOPIC...] VOICE...: draws the pages of the topics (or single pictures, "all", or
"setup": the first-run setup's steps) in every state, at every window size. Each has to come out at its
size with something on it; a page also says how it was laid out, with rows on it.
SHARD=I/N does every Nth picture only; EVERY=1 every page at every size in every voice."""
import json
import os
import subprocess
import sys
import tempfile

import cairo
import numpy as np

os.environ["GLASSINE_KEYS_CONF"] = "/src/rootfs/usr/share/glassine/sway/keys.conf"
prog, topics, voices = sys.argv[1], sys.argv[2].split(","), sys.argv[3:]
# the setup is a topic by itself, not in "all"
SETUP = topics[0].startswith("setup")
prog = [prog, "setup"] if SETUP else [prog]
out = tempfile.mkdtemp()
P = lambda *a: ["--page", *a]  # noqa: E731
STATES = {
    "wifi": {
        "wifi": P("wifi"), "wifi-2": P("wifi", "--pp", "1"), "wifi-net": P("wifi-net"),
        "wifi-new": P("wifi-new"), "wifi-new-short": P("wifi-new", "--pw", "kranich"), "wifi-new-ok": P("wifi-new", "--pw", "kranich88"),
        "ask": P("wifi", "--ask", "FRITZ!Box 7590 KL", "--pw", "kranich"),
        "ask-eap": P("wifi", "--ask", "eduroam", "--eap", "--user", "sample@example.org", "--pw", "x"),
        "forget": P("wifi-net", "--sheet", "forget-net"),
    },
    "power": {
        "power": P("power"), "power-1": P("power#1"), "power-3": P("power#3"), "power-key": P("power", "--pick", "pkey"),
        "admin": P("admin-auth"), "admin-err": P("admin-auth", "--pw", "abc", "--auth-err"),
    },
    "light": {"light": P("light"), "light-0": P("light#0"), "light-1": P("light#1"), "light-range": P("light-range")},
    "sound": {"sound": P("sound"), "sound-0": P("sound#0"), "pair": P("sound", "--sheet", "pair"), "error": P("sound", "--sheet", "error")},
    "bt": {"bt": P("bt"), "bt-dev": P("bt-dev"), "bt-add": P("bt-add")},
    "time": {"time": P("time"), "time-zone": P("time-zone"), "time-city": P("time-city"), "time-city-1": P("time-city", "--pp", "0")},
    "language": {"language": P("language"), "language-0": P("language#0"), "formats": P("language", "--pick", "formats")},
    "eink": {
        "eink": P("eink"), "eink-2": P("eink", "--pp", "1"), "eink-0": P("eink#0"), "eink-1": P("eink#1"), "eink-2s": P("eink#2"), "eink-3": P("eink#3"),
        "eink-4": P("eink#4"), "dizzy": P("eink#1", "@GLASSINE_DEMO_DOTS=dizzy"), "render": P("render-apps"),
    },
    "apps": {
        "apps": P("apps"), "apps-2": P("apps", "--pp", "1"), "apps-3": P("apps", "--pp", "2"), "origins": P("origins"),
        **{"app-%s" % n.split()[0]: P("app", "--app", n) for n in ("Firefox ESR", "KOReader", "Stellarium", "Terminal", "Gnumeric", "OpenMW", "Transit")},
        **{"app-KOReader-%d" % i: P("app#%d" % i, "--app", "KOReader") for i in range(6)}, "app-Stellarium-3": P("app#3", "--app", "Stellarium"),
    },
    "packages": {
        "packages": P("packages"), "packages-2": P("packages", "--pp", "1"),
        **{"pk-" + n: P("packages", "--pk", n) for n in ("search", "search-lib", "kb", "detail", "ack", "install", "install-p2", "ok", "error", "detail-installed",
           "remove", "progress", "notes", "output", "changes", "upd-never", "upd-none", "upd-list", "uninstall-KOReader", "uninstall-Gnumeric", "uninstall-Mail",
           "uninstall-Transit", "uninstall-done-Marble")},
    },
    "keyboard": {
        "keyboard": P("keyboard"), "keyboard-2": P("keyboard", "--pp", "1"), **{"keyboard-%d" % i: P("keyboard#%d" % i) for i in range(5)}, "langs": P("kb-langs"),
        "words": P("kb-words"), **{"%s-%s" % (p, k): P(p, "@GLASSINE_DEMO_KB=" + k) for p in ("keyboard", "kb-langs", "kb-words")
                                   for k in ("empty", "no-opener", "unreadable", "layout-missing", "missing")},
    },
    "appearance": {
        "appearance": P("appearance"), "appearance-2": P("appearance", "--pp", "1"), "appearance-3": P("appearance", "--pp", "2"),
        **{"appearance-%d" % i: P("appearance#%d" % i) for i in range(5)}, "autograph": P("appearance#1", "--font", "autograph"), "ui-size": P("appearance#2", "--ui-size", "120"),
        **{"%s-%s" % (n, k): P(p, *a, "@GLASSINE_DEMO_SCREEN=" + k) for k in ("unknown", "set", "elsewhere")
           for n, p, a in (("app", "appearance#2", ()), ("app-6", "appearance#6", ()), ("size", "screen-size", ()), ("size-ppm", "screen-size", ("--ppm", "3,7")), ("size-bad", "screen-size", ("--ppm", "0.2", "--done")))},
    },
    "pen": {
        "pen": P("pen"), "pen-2": P("pen", "--pp", "1"),
        **{"pen-" + n: P("pen", "--pen", v) for n, v in (("brush", "kind=brush,width=1.4"), ("fine", "kind=brush,width=0.4"), ("charcoal", "kind=charcoal,width=2,soft=80,density=60"),
           ("coal", "kind=charcoal,width=1.2"), ("nib", "kind=calligraphy,width=1.6,nib=20,angle=40"), ("round", "kind=calligraphy,nib=60,angle=90"))},
    },
    "accounts": {
        "accounts": P("accounts"), "accounts-2": P("accounts", "--pp", "1"),
        **{"acc-" + n: ["--acc", n] for n in ("none", "every", "removed", "kind", "nc", "nc-typing", "exists", "dav", "dav-typing", "dav-addr-typing", "http",
           "finding", "notfound", "other-host", "cert", "refused", "browser", "browser-link", "browser-timeout", "browser-none", "choose", "leaves", "leaves-copy",
           "adding", "failed", "password", "remove", "remove-waiting", "turn-off", "versions", "refused-list", "waiting-list", "import", "import-done", "import-bad",
           *("account-" + a for a in ("first0", "first", "synced", "syncing", "waiting", "paused", "signin", "unreach", "cert", "notkept", "two", "appdata")))},
        **{"account-two-%d" % i: ["--acc", "account-two", "--pp", str(i)] for i in (1, 2)}, "versions-2": ["--acc", "versions", "--pp", "1"],
    },
    "gestures": {"gestures": P("gestures"), "gestures-1": P("gestures#1"), "g2Tap": P("gestures", "--pick", "g2Tap"), "g5Tap": P("gestures", "--pick", "g5Tap"), "g3Up": P("gestures", "--pick", "g3Up")},
    "system": {
        "storage": P("storage"), "about": P("about"), "about-0": P("about#0"), "about-1": P("about#1"),
        "developer": P("developer"), "developer-2": P("developer", "--pp", "1"), "developer-add": P("developer-add"),
        **{"developer-" + d: P("developer", "@GLASSINE_DEMO_DEVELOPER=" + d) for d in ("off", "other", "open")}, "developer-wait": P("developer-add", "@GLASSINE_DEMO_DEVELOPER=other"),
        **{"about-" + u: P("about", "@GLASSINE_DEMO_UPDATE=" + u) for u in ("available", "staged-soft", "staged-cold", "waiting", "failed", "short", "no-room",
           "packages", "not-started", "notify", "off", "none")},
    },
}
if SETUP:
    S = lambda *a: ["--step", *a]  # noqa: E731
    STATES = {"setup": {
        **{"setup-" + n: S(n) for n in ("welcome", "look", "location", "keyboard", "network", "account", "software", "review", "installing", "done")},
        **{"setup-big-" + n: S(n, "--big") for n in ("welcome", "look", "location", "account", "software", "review")},
        **{"setup-end-" + n: S(n, "--scroll", "9999") for n in ("look", "location", "account", "software")},
        **{"setup-keys-" + n: S("keyboard", "--layout", n) for n in ("en-us", "fr", "no")},
        "setup-joined": S("network", "--joined", "Fernweh"), "setup-joined-review": S("review", "--joined", "Fernweh"), "setup-none": S("review", "--packs", ""),
        "setup-ui-size": S("look", "--ui-size", "120"),
        "setup-reset": S("software", "@GLASSINE_SETUP_DEMO_NEEDS=network,software"), "setup-reset-review": S("review", "@GLASSINE_SETUP_DEMO_NEEDS=system"),
    }}
# (a topic can also be one picture's name)
chosen = {k: v for t, d in STATES.items() for k, v in d.items() if t in topics or k in topics or topics == ["all"]}
# windows are whole device pixels, as the real ones are: a panel, its halves and a quarter
SIZES = [["--px", "%dx%d" % (w * f + .5, h * f + .5), "--factor", "%g" % f] for f in (1, 1.6, 2)
         for w, h in ((702, 884), (350, 884), (702, 441), (350, 441))]
# a 6 inch reader of 300 dpi, both ways up, and larger text with the minimums on
SIZES += [["--px", s, "--factor", "2.645", "--density", "11.81"] for s in ("1072x1448", "1448x1072")]
SIZES += [["--size", "702x884", "--factor", "2", "--density", "8.93", "--text", t] for t in ("100", "130", "150")]
if SETUP:                                      # always the whole screen
    SIZES = [["--px", s, "--factor", f] for s, f in (("702x936", "1"), ("1404x1872", "2"), ("1872x1404", "2"), ("1280x800", "1"), ("1128x1504", "1.6"))]
    SIZES += [["--px", s, "--factor", "2.645", "--density", "11.81"] for s in ("1072x1448", "1448x1072")]
    SIZES += [["--px", "1404x1872", "--factor", "2", "--density", "8.93", "--text", t] for t in ("100", "130")] + [["--px", "1872x1404", "--factor", "2.4", "--density", "8.93"]]
if os.environ.get("GLASSINE_UI_SCHEME") == "paper":
    SIZES = [SIZES[i] for i in ((0, 4, 6, 8) if SETUP else (0, 5, 10, 12))]


def one(v, st, z):
    """what is wrong with that picture, or None"""
    args = [a for a in chosen[st] if a[:1] != "@"] + z + ["--theme", v]
    env = dict(os.environ, **dict(a[1:].split("=", 1) for a in chosen[st] if a[:1] == "@"))
    to = out + "/p.png"
    r = subprocess.run(prog + ["--demo", "--render", to] + ([] if SETUP else ["--markers", out + "/m.json"]) + args, env=env, capture_output=True, text=True)
    if r.returncode or r.stderr:
        return "status %d %s" % (r.returncode, r.stderr[-300:])
    s = cairo.ImageSurface.create_from_png(to)
    o = dict(zip(z[::2], z[1::2]))
    f = float(o["--factor"])
    w, h = (int(x) for x in o["--px"].split("x")) if "--px" in o else (int(int(x) * f) for x in o["--size"].split("x"))
    if (s.get_width(), s.get_height()) != (w, h):
        return "%dx%d" % (s.get_width(), s.get_height())
    a = np.frombuffer(s.get_data(), np.uint8).reshape(h, s.get_stride())[:, :w * 4].reshape(h, w, 4)[:, :, :3]
    ink = float((a.max(axis=2) < 128).mean())
    if not .002 < ink < .9:
        return "%.4f of it is dark" % ink
    if not SETUP:
        with open(out + "/m.json") as f:
            m = json.load(f)
        if not m["widgets"] and not m["sheet"]:
            return "no row"


fail = 0
i, n = map(int, os.environ.get("SHARD", "0/1").split("/"))
# (each page at each size once, the voices by turns; EVERY=1: in every voice)
jobs = [(v, st, z) for a, st in enumerate(chosen) for b, z in enumerate(SIZES) for c, v in enumerate(voices)
        if os.environ.get("EVERY") or (a + b) % len(voices) == c][i::n]
for j in jobs:
    bad = one(*j)
    if bad:
        fail += 1
        print("FAIL %s %s %s: %s" % (j[0], j[1], " ".join(j[2]), bad), flush=True)
print("%s %s: %d pictures" % ("FAIL" if fail else "ok  ", topics[0], len(jobs)))
sys.exit(1 if fail else 0)
