"""Settings draws on the output's own pixels at a fractional scale (spec 024, scenario 1). Run inside a
headless sway whose output has a fractional scale:
    WAYLAND_DISPLAY=wayland-1 python3 fractional.py REPO SCREENSHOT.png WxH SCALE [report]
The window is Settings' real one (the demo backend, the About page, the display factor the session gives
at 80 % on a panel of 8.943 px per mm), fullscreen on the output (WxH device pixels, a whole logical size at
SCALE); the toolkit reports SCALE, the window draws at z = F / scale, and what sway puts on the output (grim)
is the page rendered without a display at the same factor, pixel for pixel: nothing was resampled. With
"report" (a scale that leaves no whole logical size, 1.608333) only the scale and z are checked.
Exit 1 on a failed check."""
import os
import subprocess
import sys

R, SHOT, MODE, SCALE = sys.argv[1], sys.argv[2], sys.argv[3], float(sys.argv[4])
REPORT = len(sys.argv) > 5
W, H = (int(v) for v in MODE.split("x"))
sys.path.insert(0, R + "/rootfs/usr/lib/glassine")
from settings import app as A, backend  # noqa: E402
from gi.repository import GLib, Gtk  # noqa: E402
from glassine_ui import size as S  # noqa: E402

PANEL = 8.943
fail = 0


def check(ok, what):
    global fail
    print(("ok   " if ok else "FAIL ") + what)
    fail |= not ok


Gtk.init()
CTX = GLib.MainContext.default()


def pump(n=60):
    for _ in range(n):
        while CTX.pending():
            CTX.iteration(False)
        GLib.usleep(10000)


fac = S.factor(PANEL, 80)
be = backend.Demo()
be.text_size = 100
be.displays[0].update(percent=80, factor=fac, applied=True)
ui = A.UI(be, lambda: win.redraw())
win = A.Window(None, ui)
win.set_decorated(False)
win.fullscreen()
win.present()
ui.go("about")
pump(100)
win.redraw()
pump(100)
gs = win.get_surface()
check(gs is not None and abs(gs.get_scale() - SCALE) < 1e-3, "the surface's scale is %s (%s)" % (SCALE, gs and gs.get_scale()))
check(abs(win.z - fac / gs.get_scale()) < 1e-9, "drawn at z = F / scale = %.5f (F %.4f)" % (win.z, fac))
if REPORT:
    sys.exit(fail)
w, h = win.area.get_width(), win.area.get_height()
check(abs(w * SCALE - W) < 1e-6 and abs(h * SCALE - H) < 1e-6, "the area is the output's logical size: %dx%d" % (w, h))
ref_be = backend.Demo()
ref_be.upd = be.upd             # ("Last checked today at HH:MM": the minute may have turned since the window's was made)
ref = A.render(["--demo", "--render", "-", "--page", "about", "--px", MODE, "--ui-size", "80",
                "--density", repr(PANEL), "--text", "100"], ref_be)
ref.surf.flush()
import cairo  # noqa: E402
ref.surf.write_to_png(SHOT.replace(".png", "-ref.png"))
b = bytes(ref.surf.get_data())
sb = ref.surf.get_stride()
for attempt in range(4):        # a shot taken while the compositor still shows an earlier frame is taken again
    pump(30)
    subprocess.run(["grim", "-t", "png", SHOT], check=True)
    shot = cairo.ImageSurface.create_from_png(SHOT)
    check((shot.get_width(), shot.get_height()) == (W, H), "the screenshot is the output's %dx%d" % (W, H)) if attempt == 0 else None
    a = bytes(shot.get_data())
    sa = shot.get_stride()
    bad = sum(1 for y in range(H) for x in range(W) if max(abs(p - q) for p, q in zip(a[y * sa + x * 4:y * sa + x * 4 + 3], b[y * sb + x * 4:y * sb + x * 4 + 3])) > 1)
    if bad == 0:
        break
check(bad == 0, "the output shows the page at factor %.4f (%d of %d pixels differ by more than 1)" % (fac, bad, W * H))
sys.exit(fail)
