"""Pen (spec 023): the default ink in eink.conf. What a page row writes, what a file reads back,
a damaged or out-of-range file, the unchanged lines, and what the page offers per kind.
Exit 1 on a failed check.   pen.py REPO"""
import os
import sys
import tempfile

sys.path.insert(0, sys.argv[1] + "/rootfs/usr/lib/glassine")
from settings import backend as B, pages as PG, penink  # noqa: E402

fail = 0


def check(what, got, want):
    global fail
    if got == want:
        print("ok   " + what)
    else:
        print("FAIL %s\n     got:  %r\n     want: %r" % (what, got, want))
        fail = 1


def get_of(text):
    kv = dict(l[1:].partition("=")[::2] for l in text.splitlines() if l.startswith("@"))
    return kv.get


check("no lines: the defaults the daemon starts with", B.pen_of(get_of("")), B.PEN_DEFAULT)
check("defaults = the daemon's (epd-penstyle.c ps_init)", (B.PEN_DEFAULT["kind"], B.PEN_DEFAULT["width"], B.PEN_DEFAULT["soft"],
      B.PEN_DEFAULT["nib"], B.PEN_DEFAULT["angle"]), ("pen", 0.8, 50, 35, 45))
check("read back", B.pen_of(get_of("@pen=calligraphy\n@pen_width=1.2\n@pen_nib=20\n@pen_angle=130\n@pen_soft=80")),
      {"kind": "calligraphy", "width": 1.2, "soft": 80, "nib": 20, "angle": 130})
check("a damaged line is its default", B.pen_of(get_of("@pen=chisel\n@pen_width=wide\n@pen_angle=\n@pen_nib=nan")), B.PEN_DEFAULT)
check("out of range: kept in range, as the daemon does", B.pen_of(get_of("@pen_width=99\n@pen_soft=-5\n@pen_angle=720\n@pen_nib=1")),
      dict(B.PEN_DEFAULT, width=3.0, soft=0, angle=180, nib=10))
check("text of a value", [B.pen_val("width", 0.8), B.pen_val("width", 2), B.pen_val("width", 1.25), B.pen_val("angle", 40.0), B.pen_val("soft", 80)],
      ["0.8", "2", "1.25", "40", "80"])

# the real backend's setter, on a scratch eink.conf: the other lines stay, one write
d = tempfile.mkdtemp()
path = os.path.join(d, "eink.conf")
with open(path, "w") as f:
    f.write("# eink.conf\n@dither=on\n@idle_ms=250\n* mode=auto touch=fast ink=off\nfirefox mode=fast ink=on brush=3-9\n")
be = B.Real.__new__(B.Real)
B.Base.__init__(be)
be.eink = B.EinkConf()
be.eink.path = path
be.error = lambda t, m: print("ERROR", t, m)
be.set_pen(kind="calligraphy")
be.set_pen(width=1.2)
be.set_pen(nib=20, angle=130)
txt = open(path).read()
ls = txt.splitlines()
check("written: the globals before the profiles, the rest untouched",
      [l for l in ls if not l.startswith("@pen")], ["# eink.conf", "@dither=on", "@idle_ms=250", "* mode=auto touch=fast ink=off", "firefox mode=fast ink=on brush=3-9"])
check("written: the pen lines", sorted(l for l in ls if l.startswith("@pen")),
      ["@pen=calligraphy", "@pen_angle=130", "@pen_nib=20", "@pen_width=1.2"])
check("globals come before the first profile", max(i for i, l in enumerate(ls) if l.startswith("@")) < min(i for i, l in enumerate(ls) if l.startswith("*")), True)
check("read back from the file", B.pen_of(B.EinkConf.get.__get__(be.eink)), {"kind": "calligraphy", "width": 1.2, "soft": 50, "nib": 20, "angle": 130})
be.set_pen(kind="pen")
check("a kind change rewrites @pen= only", open(path).read().count("@pen=pen\n"), 1)
check("no duplicate lines", len([l for l in open(path).read().splitlines() if l.startswith("@pen=")]), 1)

# the page: only the rows of the chosen kind
class UI:  # the part of the UI the page reads
    class L:
        cw, avail = 640, 700
    page, pick = "pen", None
    def go(self, *a, **k): pass


def rows(kind, **kv):
    b = B.Demo()
    b.pen = dict(B.PEN_DEFAULT, kind=kind, **kv)
    return [(getattr(x, "label", None), x.KIND) for x in PG.build(UI(), b).blocks if x.KIND in ("seg", "step", "pensample")]


check("page, pen: a sample, Kind, Width", rows("pen"), [(None, "pensample"), ("Kind", "seg"), ("Width", "step")])
check("page, brush: + Softness", [r[0] for r in rows("brush")], [None, "Kind", "Width", "Softness"])
check("page, calligraphy: + Nib, Angle", [r[0] for r in rows("calligraphy")], [None, "Kind", "Width", "Nib", "Angle"])
check("page: a width the file holds between stops still shows (nearest)", PG.snap(PG.PEN_WIDTHS, 1.25) in (1.2, 1.4), True)
check("page: Appearance's line", PG.pen_summary(dict(B.PEN_DEFAULT, kind="calligraphy", width=1.2)), "Calligraphy · 1.2 mm")

# the sample's shape = the daemon's (epd-penstyle.c ps_build, at 9 px/mm)
sh = lambda **kv: penink.shape(dict(B.PEN_DEFAULT, **kv), 9)
check("shape: the default pen is the built-in 3-7 disc (within a pixel)", [round(v, 1) for v in sh()[:2]], [3.1, 7.2])
check("shape: brush softness 100 -> hardness 0.15, full ink at any touch", (round(sh(kind="brush", soft=100)[2], 2), sh(kind="brush")[5]), (0.15, False))
check("shape: calligraphy nib 20 % at the angle's side", (sh(kind="calligraphy", nib=20)[3], round(sh(kind="calligraphy", nib=20)[4], 3)), (0.2, 0.04))
sys.exit(fail)
