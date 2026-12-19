"""The Pen page's drawings (spec 023): the sample stroke and the try-out area.

Both draw with glassine_ui.penstyle, the painter every app that draws the person's ink uses
(the daemon's numbers: widths, the brush's taper, charcoal's grain, the nib), at the panel's
real size, so what the page shows is what a stroke will be.

The try-out area is a real ink area: a GTK widget of the type name the session's ink module
announces (settings/__init__.py: GlassinePenTray), laid over the page where the PenTray block
leaves a hole; the panel daemon previews the pen there, and the widget draws the finished
stroke in the same look when the pen pauses. Nothing written is kept."""
import math

from glassine_ui import paint as P
from glassine_ui import penstyle as PS
from .blocks import Block, _bw

TRAY_H = 124            # the try-out area, design px
TRAY_HEAD = 30          # its label strip


def style_of(pen):
    """the penstyle.Style of a Pen state (backend.PEN_DEFAULT's keys)"""
    return PS.from_settings(pen["kind"], pen["width"], pen["soft"], pen["density"], pen["nib"], pen["angle"])


def pressure(t):
    """the sample's touch along the stroke (0..1): light, firm, lighter"""
    return 0.2 + 0.8 * math.sin(math.pi * t) ** 0.8


def path(x0, x1, cy, amp, n=240):
    """the sample line: a wave and a half, so the direction takes every slope; with the pressure of each point"""
    return [(x0 + (x1 - x0) * i / n, cy - amp * math.sin(3 * math.pi * i / n), pressure(i / n)) for i in range(n + 1)]


def draw_stroke(cr, pen, ppm, pts, col):
    """a finished stroke of pts [(x, y, pressure)] in the context's units, ppm of them per mm"""
    PS.stroke(cr, style_of(pen), ppm, pts, col, True)


def scribble(w, h):
    """a made-up hand for the host renders of the try-out area: a loop, a zigzag and a long stroke with a light start
    and a firm middle, [(x, y, pressure)] in the area's design px"""
    out = []
    loop = [(w * 0.08 + 22 * math.cos(a / 20.0 * 2 * math.pi) + a * 1.9, h * 0.35 - 18 * math.sin(a / 20.0 * 2 * math.pi),
             0.3 + 0.6 * math.sin(math.pi * a / 40.0) ** 0.7) for a in range(0, 41)]
    out.append(loop)
    zig = [(w * 0.40 + i * (w * 0.2) / 24, h * 0.35 + (-1) ** (i // 4) * 16 * ((i % 4) / 3.0 - 0.5) * 2, 0.35 + 0.5 * math.sin(math.pi * i / 24.0))
           for i in range(25)]
    out.append(zig)
    out.append([(w * 0.08 + (w * 0.84) * i / 80.0, h * 0.74 + 12 * math.sin(i / 80.0 * 4 * math.pi),
                 0.15 + 0.85 * math.sin(math.pi * i / 80.0) ** 0.8) for i in range(81)])
    out.append([(w * 0.72 + 30 * math.cos(a / 30.0 * 2 * math.pi), h * 0.32 + 20 * math.sin(a / 30.0 * 2 * math.pi), 0.8)
                for a in range(0, 31)])
    return out


class TryOut:
    """what the Pen page's try-out area holds while the page is open: the strokes (design px of the area, each
    [(x, y, pressure)]), and what the page last drew it for (the style, px per mm, the ink colour). The window's
    widget (app.PenTray) paints from it. Not kept anywhere."""

    def __init__(self):
        self.strokes = []
        self.style = PS.Style()
        self.ppm = 4.5
        self.color = (0, 0, 0)
        self.rect = None            # where the page left the hole, design px of the window; None: not on this page
        self.changed = lambda: None

    def clear(self):
        self.strokes.clear()
        self.changed()

    def leave(self):
        """the page is left (or the window closed): the strokes are forgotten"""
        self.strokes.clear()
        self.rect = None


class PenSample(Block):
    """a tray with the sample stroke; ppm: design px per mm (the page's real size)"""
    KIND = "pensample"
    H = 84

    def __init__(self, pen, ppm):
        self.pen, self.ppm = pen, ppm

    def height(self, c, w):
        return 10 + self.H + 10 + _bw(c.t, "sep")

    def draw(self, c, x, y, w):
        t, cr = c.t, c.cr
        ty = y + 10
        P.box(cr, x, ty, w, self.H, t["trayR"], t.get("cardBg") or "#ffffff", None, "1.5px solid " + t["ink"])
        col = P.color(t["ink"])[:3]
        cr.save()
        cr.rectangle(x + 2, ty + 2, w - 4, self.H - 4)
        cr.clip()
        pts = path(x + 28, x + w - 28, ty + self.H / 2, min(self.H * 0.28, 22))
        draw_stroke(cr, self.pen, self.ppm, pts, col)
        cr.restore()
        P.rule(cr, x, y + self.height(c, w), w, t["sep"])

    def summ(self):
        return None


class PenTray(Block):
    """the try-out area's frame: a label, a Clear button, and the hole the window's PenTray widget lies over. The
    block tells the window where the hole is (c.tray, design px) each time it draws; the widget draws the strokes"""
    KIND = "pentray"

    def __init__(self, tryout, pen, ppm):
        self.tryout, self.pen, self.ppm = tryout, pen, ppm

    def height(self, c, w):
        return 10 + TRAY_H + 10 + _bw(c.t, "sep")

    def draw(self, c, x, y, w):
        t, cr = c.t, c.cr
        ty = y + 10
        to = self.tryout
        P.box(cr, x, ty, w, TRAY_H, t["trayR"], t.get("cardBg") or "#ffffff", None, "1.5px solid " + t["ink"])
        c.txt("Try it here", t["dateFont"], x + 16, ty + 9, t["sub"])
        tw = c.m("Clear", t["dateFont"])[0]
        c.txt("Clear", t["dateFont"], x + w - 16 - tw, ty + 9, t["ink"])
        c.hit(x + w - 16 - tw - 22, ty, tw + 44, TRAY_HEAD + 6, to.clear)
        P.rule(cr, x + 10, ty + TRAY_HEAD, w - 20, t["sep"])
        # the hole: inside the frame and under the label strip. The widget's coordinates start here
        to.style, to.ppm, to.color = style_of(self.pen), self.ppm, P.color(t["ink"])[:3]
        c.tray = (x + 3, ty + TRAY_HEAD + 1, w - 6, TRAY_H - TRAY_HEAD - 4)
        to.rect = c.tray
        P.rule(cr, x, y + self.height(c, w), w, t["sep"])

    def summ(self):
        return None
