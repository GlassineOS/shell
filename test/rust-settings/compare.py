#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-2.0-or-later
"""compare.py OUT PROGRAM TOPIC[,TOPIC...] VOICE...: draws the pages of the topics (or single pictures, or "all") with the
Python Settings and with the Rust one (PROGRAM), at the same sizes, and compares every pixel and what
--markers says of the layout. One line
per picture that differs, and OUT keeps both of them. SHARD=I/N does every Nth picture only. The colour scheme has the same shapes as the
greys, so it gets fewer windows."""
import json
import os
import subprocess
import sys

import cairo
import numpy as np

sys.dont_write_bytecode = True
os.environ["GLASSINE_KEYS_CONF"] = "/src/rootfs/usr/share/glassine/sway/keys.conf"
sys.path[:0] = ["/src/rootfs/usr/lib/glassine"]
out, prog, topics, voices = sys.argv[1], sys.argv[2], sys.argv[3].split(","), sys.argv[4:]
# the first-run setup is a topic by itself, not in "all": it needs GTK 3 where Settings needs 4
SETUP = topics[0].startswith("setup")
if SETUP:
    from setup import app, backend  # noqa: E402
else:
    from settings import app, backend  # noqa: E402
prog = [prog, "setup"] if SETUP else [prog]
os.makedirs(out, exist_ok=True)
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
    "gestures": {"gestures": P("gestures"), "gestures-1": P("gestures#1"), "g2Tap": P("gestures", "--pick", "g2Tap"), "g3Up": P("gestures", "--pick", "g3Up")},
    "system": {
        "storage": P("storage"), "about": P("about"), "about-0": P("about#0"), "about-1": P("about#1"),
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


def pixels(path):
    s = cairo.ImageSurface.create_from_png(path)
    a = np.frombuffer(s.get_data(), np.uint8).reshape(s.get_height(), s.get_stride())[:, :s.get_width() * 4]
    return a.reshape(s.get_height(), s.get_width(), 4)[:, :, :3].astype(int)


def small(n, most):
    return n <= 1 or n <= 50 and most <= 16 or n <= 200 and most <= 5      # (one: a speck of charcoal)


def layout(p, r):
    """the first thing the two reports of a page's layout differ in, or None"""
    a, b = (json.load(open(f)) for f in (p, r))
    os.unlink(p)
    os.unlink(r)
    near = lambda x, y: abs(x - y) < .02 if isinstance(x, (int, float)) and isinstance(y, (int, float)) else x == y  # noqa: E731
    rows, mine = a.pop("widgets"), b.pop("widgets")
    if len(rows) != len(mine):
        return "%s and %s" % ([w["kind"] for w in rows], [w["kind"] for w in mine])
    return next(("%s %s: %r and %r" % (w.get("kind", "page"), k, w[k], m.get(k)) for w, m in [(a, b), *zip(rows, mine)] for k in w if not near(w[k], m.get(k))), None)


def one(job):
    """draws both: (voice, the line to print or None, is it more than a rounding step)"""
    v, st, z = job
    args = [a for a in chosen[st] if a[:1] != "@"] + z + ["--theme", v]
    env = dict(a[1:].split("=", 1) for a in chosen[st] if a[:1] == "@")
    for k in ("GLASSINE_DEMO_DOTS", "GLASSINE_DEMO_KB", "GLASSINE_DEMO_UPDATE", "GLASSINE_DEMO_SCREEN", "GLASSINE_SETUP_DEMO_NEEDS"):
        os.environ.pop(k, None)
    os.environ.update(env)
    name = "%s-%s-%s" % (v, st, "-".join(x for x in z if x[0] != "-"))
    p, r = ("%s/%s-%s.png" % (out, name, w) for w in ("py", "rs"))
    m = [f[:-3] + "json" for f in (p, r)]
    mark = lambda f: [] if SETUP else ["--markers", f]  # noqa: E731
    bad = None
    for _ in range(2):                          # (twice: the clock can go on between the two)
        app.render(["--render", p] + mark(m[0]) + args, backend.Demo())
        subprocess.run(prog + ["--demo", "--render", r] + mark(m[1]) + args, check=True)
        said = None if SETUP else layout(*m)
        if said:
            bad = v, "LAYOUT %s: %s" % (name, said), True
            continue
        x, y = pixels(p), pixels(r)
        if x.shape != y.shape:
            return v, "DIFF %s: %s and %s" % (name, x.shape, y.shape), True
        d = np.abs(x - y).max(axis=2)
        n, most = int((d > 0).sum()), int(d.max())
        if n == 0:
            os.unlink(p)
            os.unlink(r)
            return v, None, False
        bad = None
        if small(n, most):                      # an edge drawn a fraction of a pixel off: not to be seen
            break
    if bad:
        return bad
    ys, xs = np.nonzero(d)
    return v, "DIFF %s: %d px, by up to %d, in %s" % (name, n, most, [int(a) for a in (xs.min(), ys.min(), xs.max(), ys.max())]), not small(n, most)


same, of, fail = {}, {}, 0
i, n = map(int, os.environ.get("SHARD", "0/1").split("/"))
for v, line, bad in map(one, [(v, st, z) for st in chosen for z in SIZES for v in voices][i::n]):
    of[v] = of.get(v, 0) + 1
    same[v] = same.get(v, 0) + (line is None)
    fail += bad
    if line:
        print("REAL" if bad else "tiny", line, flush=True)
for v in voices:
    print("%s: %d of %d pictures the same" % (v, same.get(v, 0), of.get(v, 0)))
sys.exit(1 if fail else 0)
