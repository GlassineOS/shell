"""Pen > Try it here (spec 023 FR-015): the page's try-out area is a GTK widget of the type name the session's
ink module announces (GlassinePenTray), the only one Settings has, placed where the page leaves its hole,
hidden (and its strokes forgotten) when another page is shown. The pen writes in it, a finger does not; a
stroke being written is drawn without the end taper, the lifted one with it; the page's own points are
untouched by the painting. Run under a display server:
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


check(os.environ.get("GLASSINE_INK_WIDGETS") == "GlassinePenTray", "the ink module is told Settings' only canvas widget")
check(settings.child_env().get("GLASSINE_INK_WIDGETS") is None, "... and a program Settings starts is not")

be = backend.Demo()
app = Gtk.Application(application_id="org.glassine.SettingsPenTrayTest")
app.register(None)
ui = A.UI(be, lambda: win.redraw())
win = A.Window(app, ui)
win.set_default_size(702, 884)
win.show_all()
pump()
tray = win.tray
check(type(tray).__gtype__.name == "GlassinePenTray", "the widget's type name is GlassinePenTray")
check(not tray.get_visible(), "no try-out area on the first page")
ui.go("pen")
win.redraw()
pump(40)
check(ui.c.tray is not None and tray.get_visible(), "the Pen page: the area is there")
z = win.z
x, y, w, h = [int(round(v * z)) for v in ui.c.tray]
a = tray.get_allocation()
ax, ay = tray.translate_coordinates(win, 0, 0)         # in the window (the overlay places it by margins)
check((ax, ay, a.width, a.height) == (x, y, w, h), "placed on the page's hole: %s vs %s" % ((ax, ay, a.width, a.height), (x, y, w, h)))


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
    tray.on_draw(tray, cr)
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
# through GTK's own dispatch (a window with the real event mask and no compression), not the handlers called by hand:
# a long stroke of motion events (no button state in them: a tablet tool's motion) ends with every point
check(bool(tray.get_events() & Gdk.EventMask.POINTER_MOTION_MASK), "the area asks for every pointer motion, not only with a button")
tray.get_window().set_event_compression(False)
seat = Gdk.Display.get_default().get_default_seat()
dev = seat.get_pointer()


def gev(kind, px, py, **kw):
    e = Gdk.Event.new(kind)
    e.window = tray.get_window()
    e.send_event = True
    e.x, e.y, e.time = float(px), float(py), 0
    e.set_device(dev)
    for k, v in kw.items():
        setattr(e, k, v)
    return e


ui.tryout.clear()
Gtk.main_do_event(gev(Gdk.EventType.BUTTON_PRESS, 10, 10, button=1))
for i in range(1, 120):
    Gtk.main_do_event(gev(Gdk.EventType.MOTION_NOTIFY, 10 + 3 * i, 10 + 30 * (i % 5) / 5.0))
Gtk.main_do_event(gev(Gdk.EventType.BUTTON_RELEASE, 10 + 3 * 120, 40, button=1))
n = [len(st) for st in ui.tryout.strokes]
check(n == [121], "a stroke of 120 motion events ends with all of them (+ the lift): %s" % n)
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
