"""Accounts (spec 014 FR-040): the drawn fields reach the system's keyboard through the
window's input method with their purpose (an address, a user name, a password: private),
and what the keyboard commits lands in the focused field. Run under a display server:
    DISPLAY=:N GDK_BACKEND=x11 GSK_RENDERER=cairo python3 accounts_im.py REPO
Exit 1 on a failed check."""
import sys

sys.path.insert(0, sys.argv[1] + "/rootfs/usr/lib/glassine")
from settings import app as A, backend  # noqa: E402
from gi.repository import GLib, Gtk  # noqa: E402

fail = 0


def check(ok, what):
    global fail
    print(("ok   " if ok else "FAIL ") + what)
    fail |= not ok


def pump(n=20):
    ctx = GLib.MainContext.default()
    for _ in range(n):
        while ctx.pending():
            ctx.iteration(False)


be = backend.Demo()
be.osk_show = lambda on: None
app = Gtk.Application(application_id="org.glassine.SettingsImTest")
app.register(None)
ui = A.UI(be, lambda: win.redraw())
win = A.Window(app, ui)
win.present()
pump()
check(win.im is not None, "the window has an input method once shown")
ui.go("accounts")
ui.acc.start_add()
ui.acc.pick_kind("other")
pump()
im = win.im
check(im.get_property("input-purpose") == Gtk.InputPurpose.URL, "the address: a web address")
im.emit("commit", "example.org")
check(ui.acc.addr == "example.org", "a commit lands in the address")
ui.acc.set_focus("user")
check(im.get_property("input-purpose") == Gtk.InputPurpose.FREE_FORM and
      im.get_property("input-hints") & Gtk.InputHints.NO_SPELLCHECK, "the user name: not learned or corrected")
im.emit("commit", "club")
ui.acc.set_focus("pw")
check(im.get_property("input-purpose") == Gtk.InputPurpose.PASSWORD, "the password: private (PASSWORD)")
im.emit("commit", "mantel")
im.emit("delete-surrounding", -2, 2)
check(ui.acc.user == "club" and ui.acc.pw == "mant", "typed and deleted in the password field")
got = []
im.set_surrounding = lambda s, n, i: got.append(s)
im.emit("retrieve-surrounding")
check(got == [""], "the password's text isn't given to the keyboard")
ui.acc.escape()
check(win.im_purpose is None and not ui.typing(), "Escape: the field lets the keyboard go")
ui.go("wifi")
check(win.im_purpose is None, "other pages: no input method focus")
# a status change in a real window: one repaint of the widget, at once (FR-003; GTK 4 has no rectangle to queue, the
# compositor's damage is what changed in the picture)
ui.go("accounts")
import time
end = time.monotonic() + 10
while ("nc" not in ui.acc.rows or win.pending) and time.monotonic() < end:
    pump()
    time.sleep(0.02)
queued = []
full = []
win.area.queue_draw = lambda *a: queued.append(a)
win.redraw = lambda: full.append(1)
ui.redraw = win.redraw
ui.acc.s._set_status("nc", {"state": "synced", "words": "Synced just now", "action": "sync-now"})
check(len(queued) == 1 and not full, "a status change in the window: one repaint of the drawing, not the burst of a full redraw (%r, %d full)" % (queued, len(full)))
win.destroy()
pump()
sys.exit(fail)
