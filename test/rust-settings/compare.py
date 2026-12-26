#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-2.0-or-later
"""compare.py OUT PROGRAM VOICE...: draws the Wi-Fi pages with the Python Settings and with the
Rust one (PROGRAM), at the same sizes, and compares every pixel. One line per picture that
differs; OUT/VOICE.json has all of them, OUT gets both pictures and the difference of the worst."""
import json
import os
import subprocess
import sys

import cairo
import numpy as np

sys.dont_write_bytecode = True
sys.path[:0] = ["/src/rootfs/usr/lib/glassine"]
from settings import app, backend  # noqa: E402

out, prog, voices = sys.argv[1], sys.argv[2], sys.argv[3:]
os.makedirs(out, exist_ok=True)
STATES = {
    "wifi": ["--page", "wifi"], "wifi-2": ["--page", "wifi", "--pp", "1"], "wifi-net": ["--page", "wifi-net"],
    "wifi-new": ["--page", "wifi-new"], "wifi-new-short": ["--page", "wifi-new", "--pw", "kranich"],
    "wifi-new-ok": ["--page", "wifi-new", "--pw", "kranich88"],
    "ask": ["--page", "wifi", "--ask", "FRITZ!Box 7590 KL", "--pw", "kranich"],
    "ask-eap": ["--page", "wifi", "--ask", "eduroam", "--eap", "--user", "sample@example.org", "--pw", "x"],
    "forget": ["--page", "wifi-net", "--sheet", "forget-net"],
}
# windows are whole device pixels, as the real ones are: a panel, its halves and a quarter
SIZES = [["--px", "%dx%d" % (w * f + .5, h * f + .5), "--factor", "%g" % f] for f in (1, 1.6, 2)
         for w, h in ((702, 884), (350, 884), (702, 441), (350, 441))]
# a 6 inch reader of 300 dpi, both ways up, and larger text with the minimums on
SIZES += [["--px", s, "--factor", "2.645", "--density", "11.81"] for s in ("1072x1448", "1448x1072")]
SIZES += [["--size", "702x884", "--factor", "2", "--density", "8.93", "--text", t] for t in ("100", "130", "150")]


def pixels(path):
    s = cairo.ImageSurface.create_from_png(path)
    a = np.frombuffer(s.get_data(), np.uint8).reshape(s.get_height(), s.get_stride())[:, :s.get_width() * 4]
    return a.reshape(s.get_height(), s.get_width(), 4)[:, :, :3].astype(int)


fail = 0
for v in voices:
    rows = []
    for st, a in STATES.items():
        for z in SIZES:
            args = a + z + ["--theme", v]
            name = "%s-%s-%s" % (v, st, "-".join(x for x in z if x[0] != "-"))
            p, r = ("%s/%s-%s.png" % (out, name, w) for w in ("py", "rs"))
            app.render(["--render", p] + args, backend.Demo())
            subprocess.run([prog, "--demo", "--render", r] + args, check=True)
            x, y = pixels(p), pixels(r)
            if x.shape != y.shape:
                n, most, box = -1, 255, None
            else:
                d = np.abs(x - y).max(axis=2)
                n, most = int((d > 0).sum()), int(d.max())
                ys, xs = np.nonzero(d)
                box = [int(xs.min()), int(ys.min()), int(xs.max()), int(ys.max())] if n else None
            rows.append(dict(name=name, pixels=n, most=most, box=box, of=x.shape[0] * x.shape[1]))
            if n:
                fail += n < 0 or n > 12 or most > 2             # (one rounding step at an edge is let through)
                print("DIFF %s: %d px, by up to %d, in %s" % (name, n, most, box), flush=True)
            else:
                os.unlink(p)
                os.unlink(r)
    json.dump(rows, open("%s/%s.json" % (out, v), "w"), indent=1)
    print("%s: %d of %d pictures the same" % (v, sum(r["pixels"] == 0 for r in rows), len(rows)), flush=True)
sys.exit(1 if fail else 0)
