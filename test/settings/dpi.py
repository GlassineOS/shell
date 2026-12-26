"""Settings (GTK 4) is not scaled twice (spec 012 FR-031, FR-032) and draws on the surface's own
pixels (spec 024): the session gives whole-scale-only GTK apps the remainder of a fractional factor as
GDK_DPI_SCALE; Settings draws at the factor itself, so it takes the variable out before GTK starts.
Run under a display server at GTK scale 2 with GDK_DPI_SCALE set:
    DISPLAY=:N GDK_BACKEND=x11 GDK_SCALE=2 GDK_DPI_SCALE=1.5 GSK_RENDERER=cairo python3 dpi.py REPO   (an X server at :N)
Each window is drawn by GTK (its real draw function, rasterised by the toolkit at scale 2, at 80 and 120 % on a
panel of 8.943 px per mm, text size 150 %) and compared byte for byte with the same page rendered without a
display and without the variable. Exit 1 on a failed check."""
import os
import sys

R = sys.argv[1]
sys.path.insert(0, R + "/rootfs/usr/lib/glassine")
SET = os.environ.get("GDK_DPI_SCALE")
import settings  # noqa: E402
from settings import app as A, backend  # noqa: E402
import gi  # noqa: E402
gi.require_version("Graphene", "1.0")
from gi.repository import GLib, Gdk, Graphene, Gtk  # noqa: E402
from glassine_ui import size as S  # noqa: E402

PANEL = 8.943
fail = 0


def check(ok, what):
    global fail
    print(("ok   " if ok else "FAIL ") + what)
    fail |= not ok


check(SET is not None and "GDK_DPI_SCALE" not in os.environ and settings.GDK_DPI_SCALE == SET,
      "GDK_DPI_SCALE (%s) taken out of the environment before GTK starts" % SET)
check(settings.child_env().get("GDK_DPI_SCALE") == SET, "... and given back to the programs Settings starts")
Gtk.init()
CTX = GLib.MainContext.default()


def settle(win, w, h):
    win.set_default_size(w, h)
    win.present()
    for _ in range(300):
        while CTX.pending():
            CTX.iteration(False)
        gs = win.get_surface()
        if win.area.get_width() == w and win.area.get_height() == h and gs is not None and gs.get_scale() == 2 and win.z:
            return True
        GLib.usleep(10000)
    return False


def gtk_draw(win, px):
    """the window's area as the toolkit rasterises it for a scale 2 surface: px device pixels,
    the bytes of B, G, R of every pixel"""
    snap = Gtk.Snapshot()
    snap.scale(2, 2)
    Gtk.WidgetPaintable.new(win.area).snapshot(snap, px[0] // 2, px[1] // 2)
    tex = win.get_renderer().render_texture(snap.to_node(), Graphene.Rect().init(0, 0, px[0], px[1]))
    dl = Gdk.TextureDownloader.new(tex)
    dl.set_format(Gdk.MemoryFormat.B8G8R8A8_PREMULTIPLIED)
    data, stride = dl.download_bytes()
    return bytes(data.get_data()), stride


def rows(buf, stride, px):
    """the colour bytes of every pixel of every row"""
    return b"".join(b"".join(buf[y * stride + x * 4:y * stride + x * 4 + 3] for x in range(px[0])) for y in range(px[1]))


for pct in (80, 120):
    fac = S.factor(PANEL, pct)
    for page, px in (("appearance", (1404, 1768)), ("wifi", (1872, 1300))):
        be = backend.Demo()
        be.text_size = 150
        d = be.displays[0]
        d.update(percent=pct, factor=fac, applied=True)
        ui = A.UI(be, lambda: None)
        win = A.Window(None, ui)
        ok = settle(win, px[0] // 2, px[1] // 2)
        check(ok, "Settings: a %dx%d window at GTK scale 2" % (px[0] // 2, px[1] // 2))
        ui.go(page)
        win.redraw()
        drawn = []
        win.r.draw = lambda *a, _d=win.r.draw: (drawn.append(1), _d(*a))[1]
        for _ in range(300):                    # the page is on screen once the window has drawn it
            while CTX.pending():
                CTX.iteration(False)
            if drawn:
                break
            GLib.usleep(10000)
        for _ in range(10):
            while CTX.pending():
                CTX.iteration(False)
            GLib.usleep(10000)
        got, stride = gtk_draw(win, px)
        r = A.render(["--demo", "--render", "-", "--page", page, "--px", "%dx%d" % px, "--ui-size", str(pct),
                      "--density", repr(PANEL), "--text", "150"], backend.Demo())
        r.surf.flush()
        check(abs(win.z - fac / 2) < 1e-9, "Settings %d %%: drawn at F / N = %.4f" % (pct, win.z))
        check(rows(got, stride, px) == rows(bytes(r.surf.get_data()), r.surf.get_stride(), px),
              "Settings %s at %d %%, text 150 %%, GDK_DPI_SCALE=%s: the render without it" % (page, pct, SET))
        win.destroy()
sys.exit(fail)
