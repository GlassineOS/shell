"""Accounts (spec 014) with the stand-in account service (accounts.Demo): the add flow in
each of its turns, Cancel and leaving at every step leave nothing, the account's page,
removing, the lists, import, a service that isn't there or lacks a call, the fields'
purposes, a status change redrawing only its row, the sign-in code. No display."""
import os
import shutil
import subprocess
import sys
import tempfile

import cairo

sys.path.insert(0, sys.argv[1] + "/rootfs/usr/lib/glassine")
from settings import app as A, accounts as AC, backend, pages  # noqa: E402
from glassine_ui import paint as P  # noqa: E402

fail = 0


def check(what, cond):
    global fail
    print(("ok   " if cond else "FAIL ") + what)
    if not cond:
        fail = 1


class Shown:
    """what the UI asked of the window: redraws, part redraws, the input method"""

    def __init__(self):
        self.full, self.rects, self.purpose = 0, [], []


def make(W=702, H=884):
    sh = Shown()
    ui = A.UI(backend.Demo(), lambda: setattr(sh, "full", sh.full + 1))
    ui.redraw_rect = lambda rect: sh.rects.append(rect)
    ui.im_fn = lambda p: sh.purpose.append(p)
    r = A.Renderer(ui)
    ui.W, ui.H = W, H
    ui.L = A.Layout(W, H)
    return ui, r, sh


def draw(ui, r):
    s = cairo.ImageSurface(cairo.FORMAT_RGB24, ui.W, ui.H)
    r.draw(cairo.Context(s), ui.W, ui.H, 1)
    return r.markers


def blocks(ui):
    return pages.build(ui, ui.be).blocks


def labels(ui):
    return [getattr(b, "label", "") or getattr(b, "title", "") for b in blocks(ui)]


def acts(ui):
    """the page's buttons: label -> fn"""
    out = {}
    for b in blocks(ui):
        if isinstance(b, AC.Acts):
            for a in b.acts:
                out[a[0]] = (a[1], a[3])
        if isinstance(b, AC.StatusBox) and b.acts:
            for a in b.acts.acts:
                out[a[0]] = (a[1], a[3])
    return out


def press(ui, label):
    fn, dis = acts(ui)[label]
    assert not dis, label + " is greyed"
    fn()


def type_(ui, text):
    for ch in text:
        ui.type(ch)


def nothing_left(ui, n_before):
    d = ui.acc.s
    return len(d.accounts) == n_before and getattr(d, "flow_secret", None) is None and \
        all(f.state in ("cancelled", "done", "exists", "failed", "timed-out") or f.state == "address" and not f.pw for f in d.flows.values()) \
        and not any(f.pw for f in d.flows.values())


# -- the tab, the page argument, nothing asked before the page opens
tabs = [t[0] for t in pages.TABS]
check("Accounts tab after Bluetooth", tabs.index("accounts") == tabs.index("bt") + 1)
check("page argument accounts opens it", A.start_page("accounts") == "accounts")
ui, r, sh = make()
ui.go("eink")
draw(ui, r)
ui.go("gestures")
next(b for b in blocks(ui) if getattr(b, "pick_key", None)).fn()
draw(ui, r)
check("the account service isn't asked before an Accounts page opens (nor by another page's choice)",
      ui.acc.s.calls == [] and not ui.acc.started)
ui.go("accounts")
draw(ui, r)
check("opening Accounts lists accounts, collections, defaults",
      {m for m, _ in ui.acc.s.calls} >= {"ListAccounts", "ListCollections", "GetDefaults"})
L = labels(ui)
check("the list: rows with name, status words, the action", any(isinstance(b, AC.AcctRow) and b.label == "club@example.org" and
                                                                 b.sub == "Sign in again" and b.act == "Sign in again" and b.need
                                                                 for b in blocks(ui)))
check("Add an account, On this device, Import a file", "Add an account" in L and "On this device" in L and "Import a file" in L)

# no accounts: one sentence
ui, r, sh = make()
AC.preset(ui, "none")
check("no accounts: the one sentence", "Your calendars and contacts are kept on this device only." in labels(ui) and
      not any(isinstance(b, AC.AcctRow) for b in blocks(ui)))

# -- Nextcloud: browser, Show link, granted, choose, leaves, adding, done
ui, r, sh = make()
d = ui.acc.s
ui.go("accounts")
n0 = len(d.accounts)
ui.acc.start_add()
check("kind page: the two kinds", [b.label for b in blocks(ui)] == ["Nextcloud", "Other server"])
blocks(ui)[0].fn()
check("Nextcloud address: one field, Continue greyed while empty", ui.page == "acc-address" and
      [b.name for b in blocks(ui) if isinstance(b, AC.Field)] == ["addr"] and acts(ui)["Continue"][1])
check("the address field asks for a web address", sh.purpose[-1] == "url")
type_(ui, "cloud.example.net")
press(ui, "Continue")
check("finding: the page names the host, Cancel only", ui.page == "acc-finding" and
      "Looking for the calendar at cloud.example.net…" in labels(ui) and list(acts(ui)) == ["Cancel"])
check("the keyboard goes away after Continue", sh.purpose[-1] is None)
d.advance()
check("browser: sign in in the browser, Cancel + Show link", ui.page == "acc-browser" and set(acts(ui)) == {"Cancel", "Show link"})
press(ui, "Show link")
code = next(b for b in blocks(ui) if isinstance(b, AC.Code))
check("Show link: the link as text", code.link.startswith("https://cloud.example.net/login/v2/flow/"))
d.grant()
d.advance()
check("granted: choose", ui.page == "acc-choose")
ev = next(b for b in blocks(ui) if getattr(b, "label", "") == "Events")
check("New entries go to: the first collection preselected", ev.val == "Personal" or ev.sub == "Personal")
check("notes stay on this device (said once)", any("notes stay on this device" in x for x in labels(ui)))
ev.fn()
check("a kind's choice: only collections that take it, and On this device", ui.page == "pick" and
      [o[2] for o in ui.pick["opts"]][-1] == "Where new events go now" and
      [o[1] for o in ui.pick["opts"]][:-1] == ["Personal", "Work"])
ui.picked(ui.pick["opts"][1][0])                                   # Work
check("back from the choice keeps the flow", ui.page == "acc-choose" and ui.acc.flow and ui.acc.defs["event"].endswith("/work/"))
press(ui, "Continue")
check("leaves: the sentence and the copy switch (off)", ui.page == "acc-leaves" and
      any(isinstance(b, B_) and b.label.startswith("Also copy the 230 entries") and not b.on for b in blocks(ui) for B_ in [AC.B.Toggle]))
press(ui, "Start syncing")
check("adding", ui.page == "acc-adding")
d.advance()
check("done: the new account's page", ui.page == "account" and len(d.accounts) == n0 + 1 and ui.acc.sel in d.accounts)
check("its default went to Work", any(c["name"] == "Work" and c["href"] == d.defaults["event"] for c in d.colls))

# -- Cancel at every step leaves nothing
steps = {"address": lambda ui: (ui.acc.start_add(), ui.acc.pick_kind("other"), type_(ui, "example.org")),
         "finding": lambda ui: (ui.acc.start_add(), ui.acc.pick_kind("nextcloud"), type_(ui, "cloud.example.net"), press(ui, "Continue")),
         "browser": lambda ui: (steps["finding"](ui), ui.acc.s.advance()),
         "choose": lambda ui: (steps["browser"](ui), ui.acc.s.grant(), ui.acc.s.advance()),
         "leaves": lambda ui: (steps["choose"](ui), press(ui, "Continue")),
         "password": lambda ui: (ui.acc.start_add(), ui.acc.pick_kind("other"), type_(ui, "example.org"), ui.acc.set_focus("user"),
                                 type_(ui, "club"), ui.acc.set_focus("pw"), type_(ui, "wrong"), press(ui, "Continue"),
                                 ui.acc.s.advance(), ui.acc.s.advance()),
         "certificate": lambda ui: (ui.acc.start_add(), ui.acc.pick_kind("nextcloud"), type_(ui, "self.example.org"), press(ui, "Continue"),
                                    ui.acc.s.advance()),
         "other host": lambda ui: (ui.acc.start_add(), ui.acc.pick_kind("nextcloud"), type_(ui, "example.net"), press(ui, "Continue"),
                                   ui.acc.s.advance())}
for name, go in steps.items():
    for how in ("Cancel", "tab", "Back"):
        ui, r, sh = make()
        ui.go("accounts")
        n0 = len(ui.acc.s.accounts)
        go(ui)
        page = ui.page
        if how == "Cancel":
            if "Cancel" in acts(ui):
                press(ui, "Cancel")
            else:
                continue
        elif how == "tab":
            ui.go("wifi")
        else:
            while ui.page in AC.ADD:
                ui.acc.back()
                ui.acc.s.advance()
        check("%s at %s (%s): nothing added, no password kept, the flow ended" % (how, name, page),
              nothing_left(ui, n0) and ui.acc.flow is None and ui.acc.pw == "")

# -- Other server: the turns
ui, r, sh = make()
d = ui.acc.s
ui.go("accounts")
ui.acc.start_add()
ui.acc.pick_kind("other")
F = [b.name for b in blocks(ui) if isinstance(b, AC.Field)]
check("other server: address, user name, password, Show password", F == ["addr", "user", "pw"] and "Show password" in labels(ui))
type_(ui, "http://example.org")
ui.acc.set_focus("user")
check("the user name: a name the keyboard doesn't learn", sh.purpose[-1] == "username")
type_(ui, "club")
check("Continue greyed until every field is filled", acts(ui)["Continue"][1])
ui.acc.set_focus("pw")
check("the password reaches the keyboard as private", sh.purpose[-1] == "password")
type_(ui, "mantel")
check("the password shows as dots", next(b for b in blocks(ui) if getattr(b, "name", "") == "pw").summ() == "••••••")
ui.acc.flip_pw()
check("Show password shows it", next(b for b in blocks(ui) if getattr(b, "name", "") == "pw").summ() == "mantel")
ui.key("done")
f_addr = next(b for b in blocks(ui) if getattr(b, "name", "") == "addr")
check("http: refused under the address, in the service's words", ui.page == "acc-address" and "isn't encrypted (http)" in f_addr.err)
check("the password isn't sent for a refused address", not any(m == "SubmitPassword" for m, _ in d.calls))
ui.acc.set_focus("addr")
for _ in "http://example.org":
    ui.key("back")
type_(ui, "nothing.example.org")
ui.acc.proceed()
d.advance()
f_addr = next(b for b in blocks(ui) if getattr(b, "name", "") == "addr")
check("nothing found: said under the address", "No calendar or contacts service was found" in f_addr.err)
ui.acc.set_focus("addr")
for _ in "nothing.example.org":
    ui.key("back")
type_(ui, "example.org")
ui.acc.set_focus("pw")
for _ in "mantel":
    ui.key("back")
type_(ui, "wrong")
ui.acc.proceed()
d.advance()
d.advance()
check("refused password: on the same page, one line for both fields, the password emptied",
      ui.page == "acc-address" and any(isinstance(b, AC.Alert) and "refused the sign-in" in b.label for b in blocks(ui)) and
      ui.acc.pw == "" and not any(getattr(b, "err", "") for b in blocks(ui) if isinstance(b, AC.Field)))
ui.acc.set_focus("pw")
type_(ui, "mantel-ruby-4")
ui.acc.proceed()
check("the corrected password goes to the same flow", [m for m, _ in d.calls].count("StartFlow") == 1 and
      d.calls[-1] == ("SubmitPassword", ("club", "mantel-ruby-4")))
d.advance()
check("signed in: choose", ui.page == "acc-choose")

# another host, then a certificate, then the password goes on by itself
ui, r, sh = make()
d = ui.acc.s
ui.go("accounts")
ui.acc.start_add()
ui.acc.pick_kind("other")
type_(ui, "example.net")
ui.acc.set_focus("user"), type_(ui, "club"), ui.acc.set_focus("pw"), type_(ui, "mantel-ruby-4")
ui.acc.proceed()
d.advance()
check("another host: named, Continue and Back", ui.page == "acc-host" and set(acts(ui)) == {"Back", "Continue"} and
      "dav.example.net" in " ".join(labels(ui)))
press(ui, "Continue")
d.advance()
check("then the password page is skipped (typed already) and it signs in", ui.page == "acc-finding" and
      [m for m, _ in d.calls][-1] == "SubmitPassword")
d.advance()
check("…choose", ui.page == "acc-choose")
ui, r, sh = make()
d = ui.acc.s
ui.go("accounts")
ui.acc.start_add()
ui.acc.pick_kind("nextcloud")
type_(ui, "self.example.org")
ui.acc.proceed()
d.advance()
mono = next(b for b in blocks(ui) if isinstance(b, AC.Mono))
check("certificate: the fingerprint in groups, Trust and Back", ui.page == "acc-cert" and
      mono.label.split("\n")[0] == "3F 9A 1C 07  B2 44 E8 5D" and len(mono.label.split("\n")) == 4 and
      set(acts(ui)) == {"Back", "Trust this certificate"})
press(ui, "Back")
check("Back from the certificate: the address again", ui.page == "acc-address")

# an account that is there already
ui, r, sh = make()
AC.preset(ui, "exists")
check("exists: said, with Open that account", ui.page == "acc-address" and "Open that account" in acts(ui) and
      any(getattr(b, "err", "") == "This account is already on this device." for b in blocks(ui)))
press(ui, "Open that account")
check("…which opens it", ui.page == "account" and ui.acc.sel == "nc")

# timed out, Try again; no browser
ui, r, sh = make()
AC.preset(ui, "browser-timeout")
check("timed out: Try again", ui.page == "acc-browser" and set(acts(ui)) == {"Cancel", "Try again"})
n = len(ui.acc.s.flows)
press(ui, "Try again")
check("Try again: a new flow with the address", len(ui.acc.s.flows) == n + 1 and ui.page == "acc-finding")
ui, r, sh = make()
AC.preset(ui, "browser-none")
check("no browser: the link at once, and the page says so", any(isinstance(b, AC.Code) for b in blocks(ui)) and
      any("no web browser" in x for x in labels(ui)))

# -- the sign-in code: decodes to the link
qr = AC.qr_matrix("https://cloud.example.net/login/v2/flow/abc")
if qr is None:
    check("py3-qrcode for the sign-in code", False)
elif shutil.which("zbarimg"):
    ui, r, sh = make()
    AC.preset(ui, "browser-link")
    draw(ui, r)
    tmp = tempfile.mkdtemp()
    s = cairo.ImageSurface(cairo.FORMAT_RGB24, 1404, 1768)
    cr = cairo.Context(s)
    cr.scale(2, 2)
    r.draw(cr, 702, 884, 2)
    s.write_to_png(tmp + "/code.png")
    out = subprocess.run(["zbarimg", "-q", "--raw", tmp + "/code.png"], capture_output=True, text=True).stdout.strip()
    link = next(b for b in blocks(ui) if isinstance(b, AC.Code)).link
    check("the sign-in code scans to the link", out == link)
    shutil.rmtree(tmp)

# -- an account's page
ui, r, sh = make()
d = ui.acc.s
AC.preset(ui, "account-synced")
L = labels(ui)
check("account page: status, name, server, Sync, Sync now, collections, defaults, counts, Remove",
      [x for i, x in enumerate(L) if x not in L[:i] and x in ("Synced 5 minutes ago", "Name", "Server", "Sync", "Sync now", "Calendars", "Address books",
                             "New entries go to", "Waiting", "Not accepted", "Remove account")] ==
      ["Synced 5 minutes ago", "Name", "Server", "Sync", "Sync now", "Calendars", "Address books", "New entries go to", "Waiting",
       "Not accepted", "Remove account"])
nm = next(b for b in blocks(ui) if getattr(b, "name", "") == "name")
nm.on()
check("the name: free text", sh.purpose[-1] == "normal")
for _ in range(30):
    ui.key("back")
type_(ui, "Reading club")
ui.key("done")
check("renamed", d.accounts["nc"]["name"] == "Reading club" and ("Rename", ("nc", "Reading club")) in d.calls)
sync = next(b for b in blocks(ui) if isinstance(b, AC.B.Toggle) and b.label == "Sync")
sync.fn()
check("Sync off pauses", d.accounts["nc"]["paused"] and ui.acc.account("nc")["status"]["state"] == "paused")
check("Sync now greyed while paused", next(b for b in blocks(ui) if getattr(b, "label", "") == "Sync now").act_off)
sync = next(b for b in blocks(ui) if isinstance(b, AC.B.Toggle) and b.label == "Sync")
sync.fn()
check("Sync on resumes", not d.accounts["nc"]["paused"])
work = next(b for b in blocks(ui) if isinstance(b, AC.B.Toggle) and b.label == "Work")
work.fn()
check("turning a collection with entries off asks first", ui.sheet is not None and ui.sheet.title == "Stop syncing Work?" and
      any("42 entries" in s for s, _ in ui.sheet.parts[0].lines))
ui.sheet.ok()
check("…Keep a copy: off, its entries stay on this device", not any(r_ == "/reader/work/" for r_, _ in d.accounts["nc"]["links"]) and
      any(c["name"] == "Work" and not c["account"] for c in d.colls))
bd = next(b for b in blocks(ui) if isinstance(b, AC.B.Toggle) and b.label == "Contact birthdays")
d.colls = [dict(c, count=0) if c["name"] == "Contact birthdays" else c for c in d.colls]
ui.acc.load()
bd = next(b for b in blocks(ui) if isinstance(b, AC.B.Toggle) and b.label == "Contact birthdays")
bd.fn()
check("an empty collection turns off without asking", ui.sheet is None and
      ("SetCollectionEnabled", ("nc", "/reader/birthdays/", False, False)) in d.calls)
dft = next(b for b in blocks(ui) if getattr(b, "label", "") == "Contacts" and isinstance(b, AC.B.Item))
dft.fn()
here = next(o for o in ui.pick["opts"] if o[1] == "On this device")
ui.picked(here[0])
check("a default set from the account's page", d.defaults["contact"] == "/me/contacts/")

# remove: the card, with the changes waiting; the default falls back, said once
ui, r, sh = make()
d = ui.acc.s
AC.preset(ui, "remove-waiting")
check("remove: the card, three answers", ui.sheet and ui.sheet.title == "Remove this account?" and ui.sheet.extra and
      ui.sheet.ok_label == "Keep a copy on this device" and ui.sheet.cancel == "Cancel")
check("…with the changes that haven't reached the server", any(isinstance(p, AC.AskWarn) and p.title.startswith("3 changes")
                                                             for p in ui.sheet.parts))
draw(ui, r)
check("the three buttons are drawn and tappable", sum(1 for h in r.hits) >= 4)
ui.sheet.extra[1]()
check("Remove from this device: gone, the server untouched", "nc" not in d.accounts and ui.page == "accounts")
check("the default that fell back is said once", ui.acc.note and "On this device now" in ui.acc.note and ui.acc.note in labels(ui))
ui.go("wifi")
ui.go("accounts")
check("…and not again", not ui.acc.note)
ui, r, sh = make(350, 441)
AC.preset(ui, "remove")
check("in a small window the question is a page", ui.page == "acc-ask" and ui.sheet is None and
      set(acts(ui)) == {"Cancel", "Remove from this device", "Keep a copy on this device"})
press(ui, "Cancel")
check("…Cancel: back to the account, nothing removed", ui.page == "account" and "nc" in ui.acc.s.accounts)

# the lists
ui, r, sh = make()
AC.preset(ui, "versions")
v = next(b for b in blocks(ui) if isinstance(b, AC.Versions))
check("versions: the kept one's text, its time, Use this one", any("team call" == x for x, _ in v.sides[1][2]) and
      v.sides[1][3] == "Use this one" and "Changed" in v.sides[1][1])
v.sides[1][4]()
check("Use this one restores it", ("RestoreReplaced", ("nc", "v1")) in ui.acc.s.calls)
ui, r, sh = make()
AC.preset(ui, "refused-list")
check("not accepted: each with its reason", [b.sub for b in blocks(ui) if isinstance(b, AC.B.Item)] ==
      ["Personal · too large", "Personal · too large"])
ui, r, sh = make()
AC.preset(ui, "waiting-list")
check("waiting: by collection", [b.label for b in blocks(ui) if isinstance(b, AC.B.Item)] == ["Personal"])
ui, r, sh = make()
AC.preset(ui, "account-waiting")
w = next(b for b in blocks(ui) if getattr(b, "label", "") == "Waiting")
w.fn()
check("the waiting count is one tap from its list", ui.page == "acc-waiting")

# an account removed while its page is open
ui, r, sh = make()
AC.preset(ui, "account-synced")
ui.acc.s._drop("nc")
ui.acc.s.emit("AccountsChanged")
check("removed elsewhere while open: back to the list, said", ui.page == "accounts" and ui.acc.note == "That account was removed.")

# import
ui, r, sh = make()
AC.preset(ui, "import")
radios = [b for b in blocks(ui) if isinstance(b, AC.B.Radio)]
check("import: the file, what is in it, the collections that take it", ui.page == "acc-import" and "In it" in labels(ui) and
      radios and radios[0].on and all("event" in c["kinds"] for c in ui.acc.colls if any(c["name"] == b.label for b in radios)))
press(ui, "Import")
check("one result line", "120 added, 4 were already there" in labels(ui))
ui, r, sh = make()
AC.preset(ui, "import-bad")
check("a file that can't be read: said, Choose another file", "Choose another file" in acts(ui) and "Nothing was imported" in labels(ui))
ui, r, sh = make()
ui.acc.s.has_chooser = lambda: False
ui.go("accounts")
check("no file chooser: no Import", "Import a file" not in labels(ui))

# -- a service that isn't there, or lacks a call
ui, r, sh = make()
ui.acc.s.down = True
ui.go("accounts")
draw(ui, r)
check("no service: said plainly, Try again", AC.MISSING in labels(ui) and "Try again" in acts(ui))
ui.acc.s.down = False
press(ui, "Try again")
check("…and it comes back", any(isinstance(b, AC.AcctRow) for b in blocks(ui)))
ui, r, sh = make()
ui.acc.s.missing = {"ListReplaced", "GetRemovalInfo", "StartFlow"}
AC.preset(ui, "versions")
draw(ui, r)
check("a missing call: said on its page", any(isinstance(b, AC.Alert) and "has no ListReplaced" in b.label for b in blocks(ui)))
ui.go("account")
ui.acc.ask_remove()
check("…Remove too, no crash", ui.sheet is None and "GetRemovalInfo" in (ui.acc.msg or ""))
ui.acc.msg = None
ui.acc.start_add()
ui.acc.pick_kind("nextcloud")
type_(ui, "cloud.example.net")
ui.acc.proceed()
draw(ui, r)
check("…adding too", ui.page == "acc-address" and any("has no StartFlow" in getattr(b, "label", "") for b in blocks(ui)))
ui, r, sh = make()
ui.acc.s.missing = {"ListCollections", "GetDefaults"}
ui.go("accounts")
draw(ui, r)
check("without the store's lists the accounts still show", any(isinstance(b, AC.AcctRow) for b in blocks(ui)))

# -- a status change redraws only its row (FR-003), during a first sync at most every 5 s (FR-042)
ui, r, sh = make()
d = ui.acc.s
AC.preset(ui, "every")
draw(ui, r)
row = ui.acc.rows["nc"][0]
sh.full, sh.rects = 0, []
d._set_status("nc", AC._status("synced", "Synced just now", "sync-now"))
check("a status change: that row only", sh.rects == [row] and sh.full == 0)
ui2, r2, sh2 = make()
AC.preset(ui2, "two")
draw(ui2, r2)
club = ui2.acc.rows["club"][0]
d2 = ui2.acc.s
d2._add("new", "other", "added@example.org", "https://example.org/", "example.org", "added", AC._status("synced", "Synced just now", "sync-now"))
sh2.full, sh2.rects = 0, []
d2.emit("AccountsChanged")
d2.emit("CollectionsChanged")
check("an account added from outside shows up", any(getattr(b, "aid", "") == "new" for b in blocks(ui2)))
check("…drawn from its row down, not the whole page", sh2.full == 0 and len(sh2.rects) == 1 and
      sh2.rects[0][1] >= club[1] + club[3] - 2)
draw(ui, r)
sh.full, sh.rects = 0, []
d._set_status("school", AC._status("syncing", "Syncing… 130 of 900", "", progress_done=130, progress_total=900))
d._set_status("school", AC._status("syncing", "Syncing… 140 of 900", "", progress_done=140, progress_total=900))
check("a first sync's line: once, the next held for 5 s", len(sh.rects) == 1 and "school" in ui.acc.later)
sh.full, sh.rects = 0, []
d._set_status("nc", AC._status("sign-in", "Sign in again, the password changed on the server and this is long " * 2, "sign-in"))
check("a status that changes the row's height: the page redraws", sh.rects == [] and sh.full == 1)

# a password typed, then a tab: it goes
ui, r, sh = make()
AC.preset(ui, "dav-typing")
ui.go("wifi")
check("a typed password goes with the add pages", ui.acc.pw == "")
# Escape on a folded section's page: back to the account
ui, r, sh = make()
AC.preset(ui, "account-synced")
ui.go("account#1")
ui.acc.escape()
check("Escape on a section's page: the account's page", ui.page == "account")

# -- the keyboard: with it open the focused field and Continue stay
ui, r, sh = make(350, 441)
AC.preset(ui, "dav-typing")
m = draw(ui, r)
kinds = [w_["kind"] for w_ in m["widgets"]]
check("keyboard open, a short window: the focused field and Continue only", "field" in kinds and kinds.count("field") == 1 and
      "acts" in kinds)
ui.acc.escape()
m = draw(ui, r)
check("keyboard closed: every field again", [w_["kind"] for w_ in m["widgets"]].count("field") == 3 and sh.purpose[-1] is None)

# -- the icons the pages use are all there
missing = [n for n in AC.ICONS_USED if P._icon_surface(n, 22, 2) is None]
check("every icon resolves (%d)" % len(AC.ICONS_USED), not missing or print("  missing:", missing))

# -- fingerprints, hosts, item text
check("host of name@example.org", AC.host_of("name@example.org") == "example.org" and AC.host_of("https://a.b/x/") == "a.b")
lines, t = AC.item_text(AC.DEMO_HERE)
check("an event as text", lines[0] == ("team call", True) and any("10:30" in x for x, _ in lines) and t > 0)

sys.exit(fail)
