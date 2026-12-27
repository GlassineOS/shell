#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-2.0-or-later
"""languages.py PROGRAM TOPIC[,TOPIC...]: (specs/028-languages) the pages' states (pages.py) in the test
language at three window sizes, in which every translated text stands between ⟦ and ⟧: what is not between them is a name (NAMES),
or is reported. Then in German at every size: no text may be cut off that is not cut in English.
SHARD=I/N does every Nth state only."""
import json
import os
import re
import subprocess
import sys
import tempfile

sys.argv.append("white")                               # (for pages.py; it reads the command line)
exec(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "pages.py"), encoding="utf-8").read().split("\ndef one(")[0])
out = tempfile.mkdtemp()
i, n = map(int, os.environ.get("SHARD", "0/1").split("/"))
R = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../..")
for a in (["mark", out], ["compile", out]):
    subprocess.run([sys.executable, R + "/tools/i18n", *a], check=True)
NAMES = [l.rstrip("\n") for l in open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "names.txt"), encoding="utf-8") if l.strip() and l[0] != "#"]
NAME = re.compile("|".join(sorted((l[1:] if l[0] == "~" else re.escape(l) for l in NAMES), key=len, reverse=True)))
WHERE = [["--px", "1404x1768", "--factor", "2"], ["--px", "350x884", "--factor", "1"], ["--px", "1448x1072", "--factor", "2.645", "--density", "11.81"]]
if SETUP:
    WHERE = [SIZES[1], SIZES[2], SIZES[6]]


def texts(lang, st, z):
    args = [a for a in chosen[st] if a[:1] != "@"] + z
    env = dict(os.environ, GLASSINE_LOCALEDIR=out, LANG=lang, **dict(a[1:].split("=", 1) for a in chosen[st] if a[:1] == "@"))
    r = subprocess.run(prog + ["--demo", "--render", "/dev/null", "--texts", out + "/t.json"] + args, env=env, capture_output=True, text=True)
    if r.returncode or r.stderr:
        sys.exit("FAIL %s %s: %s" % (lang, st, r.stderr[-300:]))
    with open(out + "/t.json", encoding="utf-8") as f:
        return json.load(f)


def bare(t):
    """what of it is neither translated nor a name"""
    while re.search("⟦[^⟦⟧]*⟧", t):
        t = re.sub("⟦[^⟦⟧]*⟧", " ", t)
    t = NAME.sub(" ", t)
    return t if re.search(r"[^\W\d_]{2}", t) else ""


miss, cut = {}, {}
for st in list(chosen)[i::n]:
    for z in WHERE:
        for t, _ in texts("zz_ZZ.UTF-8", st, z):
            if bare(t):
                miss.setdefault(t, st)
    for z in SIZES:
        en, de = (sorted(t for t, c in texts(l, st, z) if c) for l in ("en_GB.UTF-8", "de_DE.UTF-8"))
        if len(de) > len(en):
            for t in de:
                if t not in en:
                    cut.setdefault(t, "%s %s" % (st, " ".join(z)))
for t, st in miss.items():
    print("FAIL not translated: %r (%s)" % (t, st))
for t, st in cut.items():
    print("FAIL cut off in German: %r (%s)" % (t, st))
print("%s %s: %d states" % ("FAIL" if miss or cut else "ok  ", topics[0], len(list(chosen)[i::n])))
sys.exit(1 if miss or cut else 0)
