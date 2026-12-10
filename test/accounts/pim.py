"""Settings' Accounts page (spec 014) against the real account service: GlassineOS/pim's
daemon on this session bus, its test calendar servers (Radicale behind an HTTPS front) on
127.0.0.1. The page's state is driven as a tap would (no display); one check runs the real
glassine-settings program, for pim's caller check and to see that Settings itself makes no
network connection.
    python3 pim.py SHELL PIM OUT      (in test.sh's container, inside a session bus)
Exit 1 on a failed check."""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time

SHELL, PIM, OUT = sys.argv[1:4]
sys.path[:0] = [SHELL + "/rootfs/usr/lib/glassine", PIM + "/src", PIM + "/test"]

from gi.repository import Gio, GLib  # noqa: E402

from conftest import Person  # noqa: E402
from servers import Certs, Front, Radicale  # noqa: E402
from settings import app as A, accounts as AC, backend, pages  # noqa: E402

PW = "correct-horse-battery"
EVENT = ("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//test//test//EN\r\nBEGIN:VEVENT\r\nUID:%s\r\nDTSTAMP:%s\r\n"
         "LAST-MODIFIED:%s\r\nDTSTART:20261201T100000Z\r\nDTEND:20261201T110000Z\r\nSUMMARY:%s\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n")


def ev(uid, summary, stamp):
    return EVENT % (uid, stamp, stamp, summary)
ENV = {"GLASSINE_PIM_LOCAL_DEBOUNCE": "1", "GLASSINE_PIM_LOCAL_MAX": "2", "GLASSINE_PIM_PERIOD": "600",
       "GLASSINE_PIM_RETRY": "600", "GLASSINE_PIM_STATUS_EVERY": "1", "GLASSINE_PIM_LOGIN_POLL": "1",
       "GLASSINE_PIM_WAKE_CHECK": "600", "GLASSINE_PIM_STORE_IDLE": "300"}
SETTINGS = os.path.realpath(SHELL + "/rootfs/usr/bin/glassine-settings")
fail = 0
n_ok = 0


def check(what, cond):
    global fail, n_ok
    print(("ok   " if cond else "FAIL ") + what, flush=True)
    if cond:
        n_ok += 1
    else:
        fail = 1


def pump(until, timeout=60):
    ctx = GLib.MainContext.default()
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        while ctx.pending():
            ctx.iteration(False)
        if until():
            return True
        time.sleep(0.02)
    return until()


tmp = tempfile.mkdtemp(prefix="acc-")
certs = Certs(os.path.join(tmp, "certs"))
radicale = Radicale(os.path.join(tmp, "remote"), {"alice": PW})
radicale.mkcalendar("alice", "work", "Work")
radicale.mkaddressbook("alice", "people", "People")
fronts = []


def front(**kw):
    f = Front(radicale, certs, **kw)
    fronts.append(f)
    return f


def person(**extra):
    env = dict(ENV, SSL_CERT_FILE=certs.ca)
    env.update(extra)
    d = tempfile.mkdtemp(prefix="pim-", dir=tmp)
    return Person(d, env).start()


def settings():
    """Settings' state on the real service (this process counts as Settings: Person sets
    GLASSINE_PIM_SETTINGS to this Python)"""
    ui = A.UI(backend.Demo(), lambda: None)
    ui.acc = AC.State(ui, AC.Real())
    return ui


def blocks(ui):
    return pages.build(ui, ui.be).blocks


def labels(ui):
    return [getattr(b, "label", "") or "" for b in blocks(ui)]


def acts(ui):
    out = {}
    for b in blocks(ui):
        for a in (b.acts if isinstance(b, AC.Acts) else b.acts.acts if isinstance(b, AC.StatusBox) and b.acts else []):
            out[a[0]] = (a[1], a[3])
    return out


def press(ui, label):
    fn, dis = acts(ui)[label]
    assert not dis, label
    fn()


def type_(ui, field, text):
    ui.acc.set_focus(field)
    for ch in text:
        ui.type(ch)


def on(ui, page, timeout=60):
    ok = pump(lambda: ui.page == page, timeout)
    if not ok:
        print("  (on %s, wanted %s; flow %r; %r)" % (ui.page, page, ui.acc.fs, labels(ui)))
    return ok


def accounts(p):
    return p.call("Accounts", "ListAccounts")


def add_other(ui, f, user="alice", pw=PW, address=None):
    ui.go("accounts")
    pump(lambda: ui.acc.loaded)
    ui.acc.start_add()
    ui.acc.pick_kind("other")
    type_(ui, "addr", address or "localhost:%d" % f.port)
    type_(ui, "user", user)
    type_(ui, "pw", pw)
    press(ui, "Continue")


try:
    # -- the list, then an other server added through the pages
    p = person()
    ui = settings()
    f = front()
    ui.go("accounts")
    pump(lambda: ui.acc.loaded and ui.acc.colls)
    check("no accounts: the one sentence", "Your calendars and contacts are kept on this device only." in labels(ui))
    check("on this device: the calendar and the address book with counts", "On this device" in labels(ui) and
          {b.label for b in blocks(ui) if isinstance(b, AC.B.KV)} >= {"Calendar", "Address book"})
    add_other(ui, f)
    check("other server: signed in, the calendars to choose", on(ui, "acc-choose") and
          {b.label for b in blocks(ui) if isinstance(b, AC.B.Toggle)} == {"Work", "People"})
    check("choose: no choice of where new entries go (the apps choose)",
          not any(getattr(b, "label", "") in ("New entries go to", "Events") for b in blocks(ui)))
    press(ui, "Continue")
    check("leaves: the sentence names the server", on(ui, "acc-leaves") and
          any("goes to localhost" in x for x in labels(ui)))
    press(ui, "Start syncing")
    check("added: the account's page", on(ui, "account", 90) and len(accounts(p)) == 1)
    aid = accounts(p)[0]["id"]
    check("…the service's own preselection accepted: new events go to Work",
          any(c["account"] == aid and c["name"] == "Work" and c["href"] == p.call("Store", "GetDefaults")["event"]
              for c in p.call("Store", "ListCollections")))
    check("its status arrives and is shown", pump(lambda: (ui.acc.account(aid) or {}).get("status", {}).get("state") == "synced", 90) and
          any(isinstance(b, AC.StatusBox) and b.label.startswith("Synced") for b in blocks(ui)))
    # the account's page: rename, pause, resume, sync now
    nm = next(b for b in blocks(ui) if getattr(b, "name", "") == "name")
    nm.on()
    for _ in range(60):
        ui.key("back")
    for ch in "Work calendar":
        ui.type(ch)
    ui.key("done")
    check("renamed through the service", pump(lambda: p.call("Accounts", "GetAccount", "s", aid)["name"] == "Work calendar"))
    next(b for b in blocks(ui) if isinstance(b, AC.B.Toggle) and b.label == "Sync").fn()
    check("Sync off: paused", pump(lambda: p.call("Accounts", "GetAccount", "s", aid)["paused"]))
    check("…said on the page", pump(lambda: any(isinstance(b, AC.StatusBox) and b.label == "Paused" for b in blocks(ui)), 20))
    next(b for b in blocks(ui) if isinstance(b, AC.B.Toggle) and b.label == "Sync").fn()
    check("Sync on: resumed", pump(lambda: not p.call("Accounts", "GetAccount", "s", aid)["paused"]))
    pump(lambda: (ui.acc.account(aid) or {}).get("status", {}).get("state") == "synced", 60)
    next(b for b in blocks(ui) if getattr(b, "label", "") == "Sync now").act_fn()
    pump(lambda: False, 1)
    check("Sync now: no error", ui.acc.msg is None)
    # the lists, empty
    for what, empty in (("versions", "Nothing was changed in two places."), ("refused", "Every entry was accepted."),
                        ("waiting", "Nothing is waiting.")):
        ui.go("account")
        ui.acc.open_list(what, aid)
        check("%s: the service's list (empty)" % what, pump(lambda: empty in labels(ui), 20))
    # the same account again
    ui.go("accounts")
    add_other(ui, f)
    check("the same account again: said, Open that account", pump(lambda: "Open that account" in acts(ui), 60))
    press(ui, "Open that account")
    check("…opens it", ui.page == "account" and ui.acc.sel == aid)
    # import into it (the chooser stands in: none on this bus)
    check("no file chooser on the bus: no Import", (ui.go("accounts"), "Import a file" not in labels(ui))[1])
    ics = os.path.join(tmp, "holidays.ics")
    with open(ics, "w", newline="") as fh:
        fh.write("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//t//t//EN\r\nBEGIN:VEVENT\r\nUID:imp-1\r\nDTSTAMP:20261101T000000Z\r\n"
                 "DTSTART:20261224T100000Z\r\nSUMMARY:Holiday\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n")
    ui.acc.s.choose_file = lambda parent, done: done(ics)
    ui.acc.start_import()
    check("import: what the file holds", pump(lambda: "In it" in labels(ui), 20) and
          next(b for b in blocks(ui) if getattr(b, "label", "") == "In it").val == "1 event")
    press(ui, "Import")
    check("import: one result line", pump(lambda: "1 added, 0 were already there" in labels(ui), 30))
    # remove, from this device
    ui.acc.open(aid)
    ui.acc.ask_remove()
    check("remove: the card", pump(lambda: ui.sheet is not None, 20) and ui.sheet.title == "Remove this account?")
    ui.sheet.extra[1]()
    check("removed: no account, the list again", pump(lambda: not accounts(p) and ui.page == "accounts", 30) and ui.acc.note)

    # -- an account's page against the service: a collection off and on,
    # two versions with Use this one, a revoked password signed in again (a server of its own)
    r2 = Radicale(os.path.join(tmp, "remote2"), {"alice": PW})
    r2.mkcalendar("alice", "work", "Work")
    r2.mkaddressbook("alice", "people", "People")
    f2 = Front(r2, certs)
    fronts.append(f2)
    r2.put("alice", "/alice/work/c.ics", ev("c", "First", "20261101T000000Z"))
    p.stop()
    p = person()
    ui = settings()
    add_other(ui, f2)
    on(ui, "acc-choose")
    press(ui, "Continue")
    on(ui, "acc-leaves")
    press(ui, "Start syncing")
    on(ui, "account", 90)
    aid = accounts(p)[0]["id"]
    pump(lambda: (ui.acc.account(aid) or {}).get("status", {}).get("state") == "synced", 90)
    tog = lambda name: next(b for b in blocks(ui) if isinstance(b, AC.B.Toggle) and b.label == name)  # noqa: E731
    tog("Work").fn()
    check("a collection with entries: asked first", pump(lambda: ui.sheet is not None, 20) and ui.sheet is not None and ui.sheet.title == "Stop syncing Work?" and
          any("holds 1 entry." in s for s, _ in ui.sheet.parts[0].lines))
    ui.sheet.ok()
    check("…Keep a copy: off on the service", pump(lambda: not next(x for x in p.call("Accounts", "GetAccount", "s", aid)
                                                                     ["remote_collections"] if x["name"] == "Work")["linked"], 30))
    check("…the page follows", pump(lambda: not tog("Work").on, 20))
    tog("Work").fn()
    check("on again: linked", pump(lambda: next(x for x in p.call("Accounts", "GetAccount", "s", aid)["remote_collections"]
                                                if x["name"] == "Work")["linked"], 30))
    pump(lambda: tog("Work").on, 20)
    pump(lambda: (ui.acc.account(aid) or {}).get("status", {}).get("state") == "synced", 60)
    check("the account's page: no choice of where new entries go",
          not any(getattr(b, "label", "") == "New entries go to" for b in blocks(ui)))
    # two versions: changed on both sides while paused, the later one wins
    tog("Sync").fn()
    pump(lambda: p.call("Accounts", "GetAccount", "s", aid)["paused"] and (ui.acc.account(aid) or {}).get("paused"), 20)
    work = next(c for c in p.call("Store", "ListCollections") if c["account"] == aid and c["name"] == "Work")
    r2.put("alice", "/alice/work/c.ics", ev("c", "On the server", "20261102T000000Z"))
    time.sleep(1.1)
    put = p.put(work["href"] + "c.ics", ev("c", "On the device", "20261103T000000Z"))[0]
    tog("Sync").fn()
    check("…paused, changed on both sides, resumed (%s)" % put, put in (201, 204) and
          pump(lambda: not p.call("Accounts", "GetAccount", "s", aid)["paused"], 20))
    check("a change in two places: the service keeps the other version", pump(lambda: p.call("Accounts", "ListReplaced", "s", aid), 60))
    next(b for b in blocks(ui) if isinstance(b, AC.B.Item) and b.label == "Changed in two places").fn()
    check("versions: the kept one as text", pump(lambda: any(isinstance(b, AC.Versions) for b in blocks(ui)), 20) and
          any("On the server" == x for x, _ in next(b for b in blocks(ui) if isinstance(b, AC.Versions)).sides[1][2]))
    # the sync that found the two versions finishes first: a restore while it still runs loses to it
    pump(lambda: p.call("Accounts", "GetAccount", "s", aid)["status"]["state"] == "synced", 60)
    time.sleep(2)
    next(b for b in blocks(ui) if isinstance(b, AC.Versions)).sides[1][4]()
    nudge = [time.monotonic()]

    def restored():
        if time.monotonic() - nudge[0] > 5:        # a sync that was running when it was restored: once more
            nudge[0] = time.monotonic()
            p.call("Accounts", "SyncNow", "s", aid)
        return "On the server" in r2.get("alice", "/alice/work/c.ics")[2].decode() and \
            "On the server" in p.get(work["href"] + "c.ics")[2].decode()
    ok = pump(restored, 90)
    if not ok:
        print("  server:", r2.get("alice", "/alice/work/c.ics")[2].decode()[-200:], "\n  device:",
              p.get(work["href"] + "c.ics")[2].decode()[-200:], "\n  kept:", p.call("Accounts", "ListReplaced", "s", aid),
              "\n  status:", p.call("Accounts", "GetAccount", "s", aid)["status"], "\n  calls:", ui.acc.msg)
    check("Use this one: it is the entry again, on the server too", ok)
    # the password revoked on the server: Sign in again on the account's page
    ui.go("account")
    r2.set_password("alice", "new-password")
    p.call("Accounts", "SyncNow", "s", aid)
    nudge = [time.monotonic()]

    def refused():
        if time.monotonic() - nudge[0] > 5:        # a sync still running when the password changed ignored the first one: once more
            nudge[0] = time.monotonic()
            p.call("Accounts", "SyncNow", "s", aid)
        return "Sign in again" in acts(ui)
    ok = pump(refused, 60)
    if not ok:
        print("  service:", p.call("Accounts", "GetAccount", "s", aid)["status"], "page:", ui.page, (ui.acc.account(aid) or {}).get("status"))
    check("a revoked password: Sign in again on the page", ok)
    press(ui, "Sign in again")
    check("…the sign-in page, the user name kept", on(ui, "acc-password") and ui.acc.user == "alice")
    type_(ui, "pw", "new-password")
    press(ui, "Continue")
    check("…signed in: back on the account's page", on(ui, "account", 60) and ui.acc.sel == aid)
    check("…syncing again", pump(lambda: p.call("Accounts", "GetAccount", "s", aid)["status"]["state"] == "synced", 60))
    p.stop()
    r2.stop()
    p = person()

    # -- the turns of the flow
    ui = settings()
    add_other(ui, f, pw="wrong")
    check("a refused password: said once for both fields", pump(lambda: any(isinstance(b, AC.Alert) and "refused the sign-in" in b.label
                                                                            for b in blocks(ui)), 60) and ui.acc.pw == "")
    type_(ui, "pw", PW)
    press(ui, "Continue")
    check("…corrected: signed in", on(ui, "acc-choose"))
    press(ui, "Cancel")
    check("Cancel at choose: nothing added", on(ui, "accounts", 10) and pump(lambda: not accounts(p), 10))
    ui = settings()
    add_other(ui, f, address="http://localhost:%d" % f.port)
    check("http: refused under the address", pump(lambda: any(getattr(b, "err", "").startswith("This address isn't encrypted")
                                                              for b in blocks(ui)), 30))
    ui = settings()
    fs = front(cert="self1")
    add_other(ui, fs)
    check("an untrusted certificate: its fingerprint in groups", on(ui, "acc-cert") and
          next(b for b in blocks(ui) if isinstance(b, AC.Mono)).label == AC.group_fp(certs.fingerprint("self1")))
    press(ui, "Trust this certificate")
    check("…trusted: the typed password goes on by itself", on(ui, "acc-choose"))
    ui.go("wifi")
    check("leaving by a tab: the flow ends, nothing added", ui.acc.flow is None and pump(lambda: not accounts(p), 10))
    ui = settings()
    target = front()
    fr = front(redirect="https://127.0.0.1:%d/" % target.port)
    add_other(ui, fr, address="https://localhost:%d/nothing/" % fr.port)
    check("another host: named, Continue", on(ui, "acc-host") and "127.0.0.1" in " ".join(labels(ui)))
    press(ui, "Continue")
    check("…on with it", on(ui, "acc-choose"))
    press(ui, "Cancel")
    ui = settings()
    add_other(ui, f, address="localhost:1")
    check("an address with nothing there: said under it", pump(lambda: any(getattr(b, "err", "") for b in blocks(ui)
                                                                           if isinstance(b, AC.Field)), 60))

    # -- Nextcloud: the browser page (no browser here: the link and the code at once)
    ui = settings()
    nc = front(mode="nextcloud")
    ui.go("accounts")
    pump(lambda: ui.acc.loaded)
    ui.acc.start_add()
    ui.acc.pick_kind("nextcloud")
    type_(ui, "addr", "localhost:%d" % nc.port)
    press(ui, "Continue")
    check("nextcloud: the sign-in page, no browser: the link", on(ui, "acc-browser") and
          any("no web browser" in x for x in labels(ui)))
    code = next(b for b in blocks(ui) if isinstance(b, AC.Code))
    check("the link is the server's sign-in", code.link.startswith(nc.base + "/login/v2/flow/") and code.m is not None)
    nc.grant("alice")
    check("granted in the browser: choose", on(ui, "acc-choose"))
    ui.go("about")
    check("leaving after the grant gives the app password back", pump(lambda: bool(nc.revoked), 15) and not accounts(p))
    # timed out
    p.stop()
    p = person(GLASSINE_PIM_LOGIN_WAIT="2")
    ui = settings()
    ui.go("accounts")
    pump(lambda: ui.acc.loaded)
    ui.acc.start_add()
    ui.acc.pick_kind("nextcloud")
    type_(ui, "addr", "localhost:%d" % nc.port)
    press(ui, "Continue")
    check("nobody signed in: timed out, Try again", pump(lambda: "Try again" in acts(ui), 60))
    press(ui, "Try again")
    check("…Try again: the sign-in page once more", pump(lambda: ui.page == "acc-browser" and "Try again" not in acts(ui), 30))
    ui.acc.cancel()

    # -- the service gone
    p.stop()
    ui.go("accounts")
    ui.acc.load()
    check("the service isn't running: said plainly", pump(lambda: AC.MISSING in labels(ui), 20) and "Try again" in acts(ui))

    # -- a service that lacks calls: only ListAccounts answers
    xml = ("<node><interface name='org.glassine.Pim1.Accounts'><method name='ListAccounts'><arg type='aa{sv}' direction='out'/>"
           "</method></interface></node>")
    node = Gio.DBusNodeInfo.new_for_xml(xml)
    stub = Gio.DBusConnection.new_for_address_sync(os.environ["DBUS_SESSION_BUS_ADDRESS"],
                                                   Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT |
                                                   Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION, None, None)
    acct = {"id": GLib.Variant("s", "x1"), "kind": GLib.Variant("s", "other"), "name": GLib.Variant("s", "Old service"),
            "host": GLib.Variant("s", "example.org"), "user": GLib.Variant("s", "u"), "paused": GLib.Variant("b", False),
            "collections": GLib.Variant("as", []), "remote_collections": GLib.Variant("aa{sv}", []),
            "status": GLib.Variant("a{sv}", {"state": GLib.Variant("s", "synced"), "words": GLib.Variant("s", "Synced just now"),
                                              "action": GLib.Variant("s", "sync-now")})}

    def answer(conn, sender, path, iface, method, params, inv):
        inv.return_value(GLib.Variant("(aa{sv})", ([acct],)))
    stub.register_object("/org/glassine/Pim1", node.interfaces[0], answer, None, None)
    stub.call_sync("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "RequestName",
                   GLib.Variant("(su)", ("org.glassine.Pim1", 4)), None, 0, -1, None)
    ui = settings()
    ui.go("accounts")
    check("an older service: the list still shows", pump(lambda: any(isinstance(b, AC.AcctRow) for b in blocks(ui)), 20))
    ui.acc.open("x1")
    ui.acc.open_list("versions", "x1")
    check("…a call it lacks is said on its page", pump(lambda: any(isinstance(b, AC.Alert) and "has no ListReplaced" in b.label
                                                                   for b in blocks(ui)), 20))
    ui.go("account")
    ui.acc.ask_remove()
    check("…Remove too, without a crash", pump(lambda: "GetRemovalInfo" in (ui.acc.msg or ""), 20) and ui.sheet is None)
    stub.call_sync("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "ReleaseName",
                   GLib.Variant("(s)", ("org.glassine.Pim1",)), None, 0, -1, None)

    # -- the real program: pim's caller check knows it; Settings itself connects to nothing but the bus
    ics = os.path.join(tmp, "people.vcf")
    with open(ics, "w", newline="") as fh:
        fh.write("BEGIN:VCARD\r\nVERSION:3.0\r\nUID:c1\r\nFN:Ada\r\nN:Ada;;;;\r\nEND:VCARD\r\n"
                 "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:c2\r\nFN:Bo\r\nN:Bo;;;;\r\nEND:VCARD\r\n")

    def run_settings(tag):
        m, trace = os.path.join(OUT, tag + ".json"), os.path.join(OUT, tag + ".strace")
        r = subprocess.run(["strace", "-f", "-qq", "-e", "trace=connect", "-o", trace, "/usr/bin/python3", SETTINGS,
                            "--render", os.path.join(OUT, tag + ".png"), "--page", "accounts", "--import", ics, "--markers", m],
                           capture_output=True, text=True, timeout=120)
        if r.returncode:
            print(r.stderr[-2000:])
        with open(m) as fh:
            mk = json.load(fh)
        with open(trace) as fh:
            conns = [ln for ln in fh if "connect(" in ln]
        return mk, conns
    p = person(GLASSINE_PIM_SETTINGS=SETTINGS)
    mk, conns = run_settings("import-settings")
    got = [w["label"] for w in mk["widgets"]]
    check("glassine-settings is Settings to the service: the file is read", mk["page"] == "acc-import" and "Import into" in got)
    inet = [c for c in conns if "AF_UNIX" not in c]
    check("Settings connects to nothing but local sockets (%d connects)" % len(conns), conns and not inet or print("  ", inet))
    p.stop()
    p = person(GLASSINE_PIM_SETTINGS="/usr/bin/gdbus")
    mk, _ = run_settings("import-other")
    check("another program isn't: refused, said on the page", "Nothing was imported" in [w["label"] for w in mk["widgets"]])
    p.stop()
finally:
    for f in fronts:
        f.stop()
    radicale.stop()
    shutil.rmtree(tmp, ignore_errors=True)

print("%d checks passed" % n_ok if not fail else "FAILED")
sys.exit(fail)
