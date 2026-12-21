"""Pen > Try it here (spec 023 FR-015): the page's try-out area is a GTK widget (PenTray), the only ink area
Settings announces (glassine_ui.ink.Areas), placed where the page leaves its hole, hidden (and its strokes
forgotten) when another page is shown. The pen writes in it, a finger does not; a stroke being written is drawn
without the end taper, the lifted one with it; the page's own points are untouched by the painting. The points
the toolkit merged between two frames (a motion event's history) are all kept. Run under a display server:
    DISPLAY=:N GDK_BACKEND=x11 python3 pentray.py REPO
Exit 1 on a failed check."""
import copy
import os
import sys
import types

sys.path.insert(0, sys.argv[1] + "/rootfs/usr/lib/glassine")
import settings  # noqa: E402
from settings import app as A, backend  # noqa: E402
from gi.repository import Gdk, GLib, Gtk  # noqa: E402
import cairo  # noqa: E402

fail = 0


def check(ok, what):
    global fail
    print(("ok   " if ok else "FAIL ") + what)
    fail |= not ok


def pump(n=30):
    ctx = GLib.MainContext.default()
    for _ in range(n):
        while ctx.pending():
            ctx.iteration(False)
        GLib.usleep(5000)


check(settings.child_env().get("GLASSINE_INK_WIDGETS") == os.environ.get("GLASSINE_INK_WIDGETS"),
      "a program Settings starts gets the session's ink areas list, none of Settings'")

be = backend.Demo()
app = Gtk.Application(application_id="org.glassine.SettingsPenTrayTest")
app.register(None)
ui = A.UI(be, lambda: win.redraw())
win = A.Window(app, ui)
win.set_default_size(702, 884)
win.present()
pump()
tray = win.tray
check(win.areas.rects() == [], "no ink area before the Pen page")
check(not tray.get_visible(), "no try-out area on the first page")
ui.go("pen")
win.redraw()
pump(40)
check(ui.c.tray is not None and tray.get_visible(), "the Pen page: the area is there")
z = win.z
x, y, w, h = [int(round(v * z)) for v in ui.c.tray]
ok, bounds = tray.compute_bounds(win.area)         # (the overlay places it by margins)
check(ok and (round(bounds.get_x()), round(bounds.get_y()), tray.get_width(), tray.get_height()) == (x, y, w, h),
      "placed on the page's hole: %s vs %s" % ((bounds.get_x(), bounds.get_y(), tray.get_width(), tray.get_height()), (x, y, w, h)))
r = win.areas.rects()
check(len(r) == 1 and r[0][2:] == (w, h), "its area is the window's ink area: %s" % (r,))


def ev(px, py, press=0.5, touch=False, button=1):
    dev = types.SimpleNamespace(get_source=lambda: Gdk.InputSource.TOUCHSCREEN if touch else Gdk.InputSource.PEN)
    return types.SimpleNamespace(button=button, x=px, y=py, get_axis=lambda ax: (press is not None, press if press is not None else 0.0),
                                 get_source_device=lambda: dev)


tray.on_press(tray, ev(10, 10, touch=True))
check(ui.tryout.strokes == [], "a finger does not write")
tray.on_press(tray, ev(10, 10, 0.2))
for i in range(1, 40):
    tray.on_motion(tray, ev(10 + 8 * i, 10 + 20 * (i % 7) / 7.0, 0.2 + 0.02 * i))
check(len(ui.tryout.strokes) == 1 and len(ui.tryout.strokes[0]) == 40, "the pen's points are kept as reported: 40")
check(ui.tryout.strokes[0][5] == ((10 + 8 * 5) / z, (10 + 20 * 5 / 7.0) / z, 0.2 + 0.02 * 5), "... with their pressure, in design px")
live = tray.cur
check(live is ui.tryout.strokes[0], "the stroke under the pen is the live one")


def paint():
    s = cairo.ImageSurface(cairo.FORMAT_ARGB32, max(w, 1), max(h, 1))
    cr = cairo.Context(s)
    tray.on_draw(tray, cr, w, h)
    s.flush()
    return s


before = copy.deepcopy(ui.tryout.strokes)
s1 = paint()
check(any(bytes(s1.get_data())), "the live stroke is drawn")
last = ui.tryout.strokes[0][-1]
tray.on_release(tray, ev(last[0] * z, last[1] * z, 0.2))     # (the lift at the last point reported adds none)
check(tray.cur is None and ui.tryout.strokes == before, "lifted: still the same points")
s2 = paint()
check(bytes(s1.get_data()) != bytes(s2.get_data()), "the lifted stroke is drawn again (its end tapered)")
check(ui.tryout.strokes == before, "painting leaves the points as they were")
ui.go("pen")
ui.tryout.clear()
check(ui.tryout.strokes == [], "Clear")
tray.on_press(tray, ev(10, 10, 0.5))
tray.on_release(tray, ev(10, 10, 0.5))
# the motion event as GTK 4 hands it: the points merged between frames in its history, then the live one
OFF = 5.0                                              # the widget's origin in the surface
X, Y, PR = int(Gdk.AxisUse.X), int(Gdk.AxisUse.Y), int(Gdk.AxisUse.PRESSURE)


def motion(i, hist):
    def axes(px, py, pr):
        a = [0.0] * 12
        a[X], a[Y], a[PR] = px + OFF, py + OFF, pr
        return a
    dev = types.SimpleNamespace(get_source=lambda: Gdk.InputSource.PEN)
    px, py = 10 + 3 * i, 10 + 30 * (i % 5) / 5.0
    e = types.SimpleNamespace(get_history=lambda: [types.SimpleNamespace(time=t, axes=axes(10 + 3 * t, 10 + 30 * (t % 5) / 5.0, 0.4)) for t in hist],
                              get_position=lambda: (px + OFF, py + OFF), get_axis=lambda ax: (True, 0.5),
                              get_device=lambda: dev, get_time=lambda: i)
    tray.controller_motion(types.SimpleNamespace(get_current_event=lambda: e), px, py)


ui.tryout.clear()
tray.on_press(tray, ev(10, 10, 0.5))
motion(40, range(1, 40))                               # 39 merged points, then the live one
motion(80, range(41, 80))
motion(81, [])                                         # a frame with nothing merged
tray.on_release(tray, ev(10 + 3 * 81, 10 + 30 * (81 % 5) / 5.0, 0.5))
n = [len(st) for st in ui.tryout.strokes]
check(n == [82], "a stroke of 81 motion points ends with all of them (history + live): %s" % n)
st = ui.tryout.strokes[0]
check(abs(st[7][0] - (10 + 3 * 7) / z) < 1e-9 and st[7][2] == 0.4, "a history point: its own place (the surface offset taken out) and pressure")
check(tray.cur is None, "... and is lifted")
ui.go("appearance")
win.redraw()
pump(40)
check(not tray.get_visible() and ui.tryout.strokes == [], "another page: no area, nothing kept")
ui.go("pen")
win.redraw()
pump(40)
check(tray.get_visible() and ui.tryout.strokes == [], "back on the page: the area is empty")
win.destroy()
sys.exit(fail)
