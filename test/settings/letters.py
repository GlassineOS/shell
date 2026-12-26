"""Letters typed on a keyboard reach the page's own field (glassine-settings, demo backend): the real
window in a headless sway, keys from wtype. python3 letters.py REPO. Exit 1 on a failed check."""
import os
import shutil
import subprocess
import sys
import tempfile
import time

D = tempfile.mkdtemp()
os.chmod(D, 0o700)
os.environ.update(XDG_RUNTIME_DIR=D, WLR_BACKENDS="headless", WLR_RENDERER="pixman", WLR_LIBINPUT_NO_DEVICES="1",
                  GDK_BACKEND="wayland", GSK_RENDERER="cairo")
os.environ.pop("DISPLAY", None)
with open(D + "/config", "w") as f:
    f.write("output HEADLESS-1 mode 1404x1768 scale 2\n")
# a copy: the package's sway has cap_sys_nice, which a container refuses to start
sway = subprocess.Popen([shutil.copy(shutil.which("sway"), D + "/sway"), "-c", D + "/config"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
for _ in range(100):
    s = [f for f in os.listdir(D) if f.startswith("wayland-") and not f.endswith(".lock")]
    if s:
        break
    time.sleep(.05)
os.environ["WAYLAND_DISPLAY"] = s[0]
held = subprocess.Popen(["wtype", "-s", "60000", "-k", "Escape"])     # a keyboard that stays while the others come and go

sys.path.insert(0, sys.argv[1] + "/rootfs/usr/lib/glassine")
from settings import app as A, backend  # noqa: E402
from gi.repository import GLib, Gtk  # noqa: E402

fails = 0


def check(what, cond):
    global fails
    print(("ok   " if cond else "FAIL ") + what)
    fails += 0 if cond else 1


def run(secs, until=lambda: False):
    end = time.monotonic() + secs
    while time.monotonic() < end and not until():
        GLib.MainContext.default().iteration(False)
        time.sleep(.005)


def keys(*a):
    subprocess.Popen(["wtype", *a])
    run(.5)


try:
    Gtk.init()
    ui = A.UI(backend.Demo(), lambda: None)
    win = A.Window(None, ui)
    ui.redraw = win.redraw
    win.present()
    run(5, win.is_active)
    ui.go("wifi-new", net="FRITZ!Box 7590 KL")
    run(.3)
    keys("Kra nich")
    keys("-k", "BackSpace")
    check("a Wi-Fi password takes letters, a space and Backspace: %r" % ui.pw, ui.pw == "Kra nic")
    ui.ask_admin("To change packages", lambda: None)
    keys("ge heim")
    check("so does an administrator's: %r" % ui.pw, ui.pw == "ge heim")
    A.accounts.preset(ui, "dav-typing")
    ui.acc._set(ui.acc.focus, "")
    run(.3)
    keys("dav.example.org")
    got = ui.acc._get(ui.acc.focus)
    check("a field of Accounts takes them through the input method: %r" % got,
          got == "dav.example.org" and win.keys.get_im_context() is not None)
    ui.go("wifi-new", net="FRITZ!Box 7590 KL")
    keys("after")
    check("and the Wi-Fi password still does after that: %r" % ui.pw, ui.pw == "after")
finally:
    held.kill()
    sway.terminate()
    sway.wait()
    shutil.rmtree(D, ignore_errors=True)
sys.exit(1 if fails else 0)
