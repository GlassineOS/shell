"""The theme's form, its ornaments and the person's font in Settings (spec 022):
look.py REPO STANDIN.ttf OUT

- every page in every theme, on e-ink and on a colour screen, at the window sizes: at most one
  sticker and one watermark, the sticker over no text and no control, none on a sub-page; tabs
  beside each other have different ones; the e-ink pages are grey, the colour ones are not;
- Appearance has "Text font" only with an Autograph installed, the choice goes to
  ~/.config/glassine/font, and the pages are drawn in it.
Exit 1 on a failed check."""
import os
import shutil
import sys
import tempfile

HOME = tempfile.mkdtemp()
os.environ["HOME"] = HOME
os.environ.pop("XDG_CONFIG_HOME", None)
os.environ.pop("XDG_DATA_HOME", None)
SCHEME = os.environ["GLASSINE_UI_SCHEME"]
sys.path.insert(0, sys.argv[1] + "/rootfs/usr/lib/glassine")
from glassine_ui import paint as P  # noqa: E402
from glassine_ui import size as S  # noqa: E402
from settings import app as A, backend, pages  # noqa: E402

OUT = sys.argv[3]
THEMES = "white editorial stationery scrapbook".split()
PAGES = "wifi wifi-net bt sound light eink apps power keyboard kb-langs gestures appearance time storage about".split()
WINS = {"full": (702, 884), "column": (350, 884), "row": (702, 441), "land": (936, 650)}
fail = 0
texts, stickers, marks = [], [], []


def check(ok, what):
    global fail
    if not ok:
        print("FAIL " + what)
        fail += 1


_text, _decoration, _underlay = P.text, P.decoration, P.underlay


def text(cr, s, f, x, y, col, weight=None, caps=None, align=0, *a, **kw):
    w, h = _text(cr, s, f, x, y, col, weight, caps, align, *a, **kw)
    texts.append((s, x - w * align / 2, y, w, h))
    return w, h


def decoration(cr, v, use, x, y, pick=0):
    stickers.append((pick, x, y) + tuple(P.decoration_size(v, use, pick)))
    return _decoration(cr, v, use, x, y, pick)


def underlay(*a, **kw):
    marks.append(kw.get("pick"))
    return _underlay(*a, **kw)


P.text, P.decoration, P.underlay = text, decoration, underlay


def draw(page, theme, size, be=None, font="voice"):
    for l in (texts, stickers, marks):
        del l[:]
    return A.render(["--render", "-", "--page", page, "--theme", theme, "--size", "%dx%d" % size, "--font", font],
                    be or backend.Demo())


def coloured(surf):
    d = bytes(surf.get_data())
    return any(max(d[i:i + 3]) - min(d[i:i + 3]) > 24 for i in range(0, len(d), 4 * 7))


def over(a, b):
    return a[0] < b[0] + b[2] and b[0] < a[0] + a[2] and a[1] < b[1] + b[3] and b[1] < a[1] + a[3]


n = shown = 0
for t in THEMES:
    for wn, size in WINS.items():
        for pg in PAGES:
            what = "%s %s %s %s" % (SCHEME, t, wn, pg)
            r = draw(pg, t, size)
            n += 1
            check(len(stickers) <= 1 and len(marks) <= 1, what + ": %d stickers, %d watermarks" % (len(stickers), len(marks)))
            for pick, *box in stickers:
                shown += 1
                for s, *tb in texts:
                    check(not over(box, tb), what + ": the sticker over %r" % s)
                for h in r.hits:
                    check(not over(box, h[0] if isinstance(h[0], (tuple, list)) else h[:4]), what + ": the sticker over a control")
            if pg in ("wifi-net", "kb-langs"):
                check(not stickers, what + ": a sticker beside the way back")
            if wn == "full":
                check(coloured(r.surf) == (SCHEME == "paper"), what + ": %s colour" % ("no" if SCHEME == "paper" else "has"))
tabs = [x[0] for x in pages.TABS]
check(all(A.ornament(a) != A.ornament(b) for a, b in zip(tabs, tabs[1:])), "tabs beside each other have the same ornament")
check(shown > 0, "no page has a sticker")
print("ok   %s: %d pages, %d with a sticker, over no text or control" % (SCHEME, n, shown) if not fail else "FAIL ornaments")

# -- the person's font
f0 = fail
os.makedirs(HOME + "/.config/glassine")


class Kept(backend.Demo):
    _write_font = backend.Real._write_font
    autograph = backend.Real.autograph


def labels(be):
    draw("appearance", "white", (702, 1500), be, be.font)
    return [x[0] for x in texts]


be = Kept()
check("Text font" not in labels(be), "the font item without an Autograph")
fd = HOME + "/.local/share/fonts/glassine-handwriting"
os.makedirs(fd)
shutil.copy(sys.argv[2], fd + "/handwriting-1.ttf")
check("Text font" in labels(be), "no font item with an Autograph")
be.set_font("autograph")
check(open(S.font_path()).read().strip() == "autograph", "the choice is not in the file")
check(be.font == "autograph" and S.read_font() == "autograph", "the choice is not kept")
for t in THEMES:
    a = bytes(draw("about", t, WINS["full"]).surf.get_data())
    r = draw("about", t, WINS["full"], font="autograph")
    check(a != bytes(r.surf.get_data()), "%s: the page is not drawn in Autograph" % t)
    r.surf.write_to_png("%s/%s-%s-autograph.png" % (OUT, t, SCHEME))
be.set_font("voice")
check(S.read_font() == "voice", "the theme's own font again: not kept")
g = P.gtk_font("IBM Plex Sans 10")
check(g == "IBM Plex Sans 10", "the GTK font without the choice: %s" % g)
print("ok   %s: the person's font" % SCHEME if fail == f0 else "FAIL font")
shutil.rmtree(HOME)
sys.exit(1 if fail else 0)
