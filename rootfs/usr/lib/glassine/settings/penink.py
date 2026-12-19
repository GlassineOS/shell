"""The Pen page's sample stroke (spec 023): a line drawn the way glassine-epdd-desktop draws the default
ink (epd-penstyle.c, epd-brush.c): round dabs along the path, their diameter from the
pressure; a brush's edge falls off with its softness (every dab full ink at its core: the daemon's
dabs darken, they never add up); a
calligraphy nib is an ellipse at a fixed slope on the page. Drawn at the panel's real
size, so the width shows what the pen will make. A guide, not the daemon's own picture."""
import math

import cairo

from glassine_ui import paint as P
from .blocks import Block, _bw


def shape(pen, ppm):
    """the dab for a Pen state (backend.PEN_DEFAULT) at ppm px per mm: dmin, dmax (the diameter at no and at full
    pressure), hardness, elongation, spacing (of the diameter), whether a light touch is lighter.
    The same numbers as epd-penstyle.c's ps_build"""
    W = max(1.0, min(60.0, pen["width"] * ppm))
    k = pen["kind"]
    if k == "brush":
        return max(1.0, W * 0.35), W, 1 - 0.85 * pen["soft"] / 100.0, 1.0, 0.12, False
    if k == "calligraphy":
        e = max(0.1, min(1.0, pen["nib"] / 100.0))
        return W * 0.8, W, 1.0, e, max(0.04, min(0.25, 0.2 * e)), False
    return max(1.0, W * 3 / 7), W, 1.0, 1.0, 0.25, False


def pressure(t):
    """the sample's touch along the stroke (0..1): light, firm, lighter"""
    return 0.2 + 0.8 * math.sin(math.pi * t) ** 0.8


def path(x0, x1, cy, amp, n=240):
    """the sample line: a wave and a half, so the direction takes every slope"""
    return [(x0 + (x1 - x0) * i / n, cy - amp * math.sin(3 * math.pi * i / n), i / n) for i in range(n + 1)]


def draw_stroke(cr, pen, ppm, pts, col):
    """pts [(x, y, t)] in the context's units, ppm of them per mm; ink colour col (r, g, b)"""
    dmin, dmax, hard, el, spacing, fade = shape(pen, ppm)
    ang = -math.radians(pen["angle"]) if pen["kind"] == "calligraphy" else 0.0
    last = pts[0]
    carry = 0.0

    def dab(x, y, p):
        d = dmin + (dmax - dmin) * p
        a = 0.45 * (0.35 + 0.65 * min(1.0, p / 0.6)) if fade else 1.0
        cr.save()
        cr.translate(x, y)
        cr.rotate(ang)
        cr.scale(1.0, el)
        r = d / 2
        if hard >= 0.999:
            cr.set_source_rgba(col[0], col[1], col[2], a)
            cr.arc(0, 0, r, 0, 2 * math.pi)
            cr.fill()
        else:
            g = cairo.RadialGradient(0, 0, 0, 0, 0, r)           # full to hardness * r, then falling to nothing
            g.add_color_stop_rgba(0, col[0], col[1], col[2], a)
            g.add_color_stop_rgba(hard, col[0], col[1], col[2], a)
            g.add_color_stop_rgba(1, col[0], col[1], col[2], 0)
            cr.set_source(g)
            cr.arc(0, 0, r, 0, 2 * math.pi)
            cr.fill()
        cr.restore()

    dab(pts[0][0], pts[0][1], pressure(pts[0][2]))
    for x, y, t in pts[1:]:
        seg = math.hypot(x - last[0], y - last[1])
        p = pressure(t)
        step = max(0.5, spacing * (dmin + (dmax - dmin) * p))
        pos = step - carry
        while pos <= seg:
            f = pos / seg if seg else 0
            dab(last[0] + (x - last[0]) * f, last[1] + (y - last[1]) * f, p)
            pos += step
        carry = seg - (pos - step)
        last = (x, y, t)


class PenSample(Block):
    """a tray with the sample stroke; ppm: design px per mm (the page's real size)"""
    KIND = "pensample"
    H = 132

    def __init__(self, pen, ppm):
        self.pen, self.ppm = pen, ppm

    def height(self, c, w):
        return 14 + self.H + 14 + _bw(c.t, "sep")

    def draw(self, c, x, y, w):
        t, cr = c.t, c.cr
        ty = y + 14
        P.box(cr, x, ty, w, self.H, t["trayR"], t.get("cardBg") or "#ffffff", None, "1.5px solid " + t["ink"])
        col = P.color(t["ink"])[:3]
        cr.save()
        cr.rectangle(x + 2, ty + 2, w - 4, self.H - 4)
        cr.clip()
        pts = path(x + 28, x + w - 28, ty + self.H / 2, min(self.H * 0.28, 34))
        draw_stroke(cr, self.pen, self.ppm, pts, col)
        cr.restore()
        P.rule(cr, x, y + self.height(c, w), w, t["sep"])

    def summ(self):
        return None
