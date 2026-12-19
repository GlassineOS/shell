"""Pen (spec 023): the default ink in eink.conf. What a page row writes, what a file reads back,
a damaged or out-of-range file, the unchanged lines, and what the page offers per kind.
Exit 1 on a failed check.   pen.py REPO"""
import os
import sys
import tempfile

sys.path.insert(0, sys.argv[1] + "/rootfs/usr/lib/glassine")
from settings import backend as B, pages as PG, penink  # noqa: E402
from glassine_ui import penstyle as PS  # noqa: E402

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
      B.PEN_DEFAULT["density"], B.PEN_DEFAULT["nib"], B.PEN_DEFAULT["angle"]), ("pen", 0.8, 50, 100, 35, 45))
check("defaults = the painter's (glassine_ui.penstyle.Style)", penink.style_of(B.PEN_DEFAULT), PS.Style())
check("read back", B.pen_of(get_of("@pen=calligraphy\n@pen_width=1.2\n@pen_nib=20\n@pen_angle=130\n@pen_soft=80")),
      {"kind": "calligraphy", "width": 1.2, "soft": 80, "density": 100, "nib": 20, "angle": 130})
check("read back: charcoal", B.pen_of(get_of("@pen=charcoal\n@pen_density=60\n@pen_soft=30")),
      {"kind": "charcoal", "width": 0.8, "soft": 30, "density": 60, "nib": 35, "angle": 45})
check("the settings' reading = the painter's reading of the same file", penink.style_of(B.pen_of(get_of(
      "@pen=charcoal\n@pen_width=1.4\n@pen_density=60\n@pen_soft=30\n@pen_angle=100"))), PS.parse("@pen=charcoal\n@pen_width=1.4\n@pen_density=60\n@pen_soft=30\n@pen_angle=100\n"))
check("a damaged line is its default", B.pen_of(get_of("@pen=chisel\n@pen_width=wide\n@pen_angle=\n@pen_nib=nan")), B.PEN_DEFAULT)
check("out of range: kept in range, as the daemon does", B.pen_of(get_of("@pen_width=99\n@pen_soft=-5\n@pen_angle=720\n@pen_nib=1\n@pen_density=3")),
      dict(B.PEN_DEFAULT, width=3.0, soft=0, angle=180, nib=10, density=20))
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
be.set_pen(kind="charcoal")
be.set_pen(density=60)
be.set_pen(kind="calligraphy")
txt = open(path).read()
ls = txt.splitlines()
check("written: the globals before the profiles, the rest untouched",
      [l for l in ls if not l.startswith("@pen")], ["# eink.conf", "@dither=on", "@idle_ms=250", "* mode=auto touch=fast ink=off", "firefox mode=fast ink=on brush=3-9"])
check("written: the pen lines", sorted(l for l in ls if l.startswith("@pen")),
      ["@pen=calligraphy", "@pen_angle=130", "@pen_density=60", "@pen_nib=20", "@pen_width=1.2"])
check("globals come before the first profile", max(i for i, l in enumerate(ls) if l.startswith("@")) < min(i for i, l in enumerate(ls) if l.startswith("*")), True)
check("read back from the file", B.pen_of(B.EinkConf.get.__get__(be.eink)), {"kind": "calligraphy", "width": 1.2, "soft": 50, "density": 60, "nib": 20, "angle": 130})
be.set_pen(kind="pen")
check("a kind change rewrites @pen= only", open(path).read().count("@pen=pen\n"), 1)
check("no duplicate lines", len([l for l in open(path).read().splitlines() if l.startswith("@pen=")]), 1)

# the page: only the rows of the chosen kind
class UI:  # the part of the UI the page reads
    class L:
        cw, avail = 640, 700
    page, pick = "pen", None
    tryout = penink.TryOut()
    def go(self, *a, **k): pass


def rows(kind, **kv):
    b = B.Demo()
    b.pen = dict(B.PEN_DEFAULT, kind=kind, **kv)
    return [(getattr(x, "label", None), x.KIND) for x in PG.build(UI(), b).blocks if x.KIND in ("seg", "step", "pensample", "pentray")]


check("page, pen: a sample, the try-out area, Kind, Width", rows("pen"), [(None, "pensample"), (None, "pentray"), ("Kind", "seg"), ("Width", "step")])
check("page, brush: Kind, Width only (its taper is fixed)", [r[0] for r in rows("brush")], [None, None, "Kind", "Width"])
check("page, charcoal: + Softness, Density", [r[0] for r in rows("charcoal")], [None, None, "Kind", "Width", "Softness", "Density"])
check("page, calligraphy: + Nib, Angle", [r[0] for r in rows("calligraphy")], [None, None, "Kind", "Width", "Nib", "Angle"])
check("page: four kinds", [o[0] for o in PG.PEN_OPTS], list(B.PEN_KINDS))
check("page: density 20 to 100", (PG.PEN_DENSITIES[0][0], PG.PEN_DENSITIES[-1][0]), (20, 100))
check("page: a width the file holds between stops still shows (nearest)", PG.snap(PG.PEN_WIDTHS, 1.25) in (1.2, 1.4), True)
check("page: Appearance's line", PG.pen_summary(dict(B.PEN_DEFAULT, kind="calligraphy", width=1.2)), "Calligraphy · 1.2 mm")

# the sample is the shared painter's, at the daemon's numbers (epd-penstyle.c ps_build at 9 px/mm)
sh = lambda **kv: PS.shape(penink.style_of(dict(B.PEN_DEFAULT, **kv)), 9)
check("shape: the default pen is the built-in 3-7 disc (within a pixel)", [round(v, 1) for v in sh()[:2]], [3.1, 7.2])
check("shape: the brush tapers over 2.5 widths, a light touch is a seventh", (sh(kind="brush", width=1.5)[3], round(sh(kind="brush", width=1.5)[0], 2)), (2.5, 1.93))
check("shape: charcoal has no taper, its softness is the edge", sh(kind="charcoal")[3], 0.0)
check("shape: calligraphy nib 20 % at the angle's side", (sh(kind="calligraphy", nib=20)[4], round(sh(kind="calligraphy", nib=20)[2], 3)), (0.2, 0.04))

# the try-out area: a hole with the strokes of the page (not kept), the block tells where it is
import cairo  # noqa: E402
from settings import blocks as BL  # noqa: E402
from glassine_ui import voices  # noqa: E402
from settings.theme import THEMES  # noqa: E402
to = penink.TryOut()
to.strokes.append([(1.0, 2.0, 0.5)])
blk = penink.PenTray(to, dict(B.PEN_DEFAULT, kind="brush"), 4.5)
c = BL.Ctx(cairo.Context(cairo.ImageSurface(cairo.FORMAT_RGB24, 700, 500)), THEMES["white"], 2)
blk.draw(c, 20, 20, 600)
check("the try-out block leaves a hole inside its frame", c.tray is not None and c.tray[2] <= 600 and c.tray[3] > 60 and c.tray[0] >= 20, True)
check("... and records what it is drawn for", (to.rect, to.style.kind), (c.tray, "brush"))
check("... Clear is a target", any(fn == to.clear for _, fn in c.hits), True)
to.clear()
check("Clear forgets the strokes", to.strokes, [])
to.strokes.append([(1.0, 2.0, 0.5)])
to.leave()
check("leaving the page forgets them", (to.strokes, to.rect), ([], None))
check("the host scribble is made up (no handwriting of anyone)", len(penink.scribble(300, 100)), 4)
sys.exit(fail)
