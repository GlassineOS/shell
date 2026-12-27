# SPDX-License-Identifier: GPL-2.0-or-later
"""The Accounts page (spec 014) of the Rust Settings against the real account service: GlassineOS/pim's
daemon on this session bus and its test calendar servers (Radicale behind an HTTPS front) on 127.0.0.1.
A person's taps and typing go into the program's own test driver (rust/settings/src/finger.rs), which
draws each page, finds a text on it and taps there; at the end the program itself is run.
    python3 pim.py DRIVER PROGRAM PIM OUT PART      (in pim.sh's container, inside a session bus)
PART: account | versions | flow | gone. Exit 1 on a failed check."""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time

DRIVER, PROGRAM, PIM, OUT, PART = sys.argv[1:6]
sys.path[:0] = [PIM + "/src", PIM + "/test"]
from gi.repository import Gio, GLib  # noqa: E402

from conftest import Person  # noqa: E402
from servers import Certs, Front, Radicale  # noqa: E402

PW = "correct-horse-battery"
MISSING = "The calendar and contacts service isn’t running"
EVENT = ("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//test//test//EN\r\nBEGIN:VEVENT\r\nUID:%s\r\nDTSTAMP:%s\r\n"
         "LAST-MODIFIED:%s\r\nDTSTART:20261201T100000Z\r\nDTEND:20261201T110000Z\r\nSUMMARY:%s\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n")
ENV = {"GLASSINE_PIM_LOCAL_DEBOUNCE": "1", "GLASSINE_PIM_LOCAL_MAX": "2", "GLASSINE_PIM_PERIOD": "600",
       "GLASSINE_PIM_RETRY": "600", "GLASSINE_PIM_STATUS_EVERY": "1", "GLASSINE_PIM_LOGIN_POLL": "1",
       "GLASSINE_PIM_WAKE_CHECK": "600", "GLASSINE_PIM_STORE_IDLE": "300",
       "GLASSINE_PIM_SETTINGS": ":".join([os.path.realpath(sys.executable), os.path.realpath(DRIVER), os.path.realpath(PROGRAM)])}
fail = n_ok = 0


def ev(uid, summary, stamp):
    return EVENT % (uid, stamp, stamp, summary)


def check(what, cond):
    global fail, n_ok
    print(("ok   " if cond else "FAIL ") + what, flush=True)
    if cond:
        n_ok += 1
    else:
        fail = 1


def pump(until, timeout=60):
    end = time.monotonic() + timeout
    while not until():
        if time.monotonic() > end:
            return False
        time.sleep(0.1)
    return True


class Settings:
    """the driver: one command, then the page as it is"""

    def __init__(self):
        self.p = subprocess.Popen([DRIVER, "--ignored", "--exact", "finger::drive", "--nocapture"], stdin=subprocess.PIPE,
                                  stdout=subprocess.PIPE, stderr=open(OUT + "/driver-%s.log" % PART, "a"), text=True)
        self.do("go accounts")
        pump(lambda: self.do("look")["loaded"], 20)

    def do(self, cmd):
        self.p.stdin.write(cmd + "\n")
        self.p.stdin.flush()
        for line in self.p.stdout:
            if line.startswith("DRIVE "):
                self.s = json.loads(line[6:])
                return self.s
        raise RuntimeError("the driver ended")

    def tap(self, text):
        if not self.do("tap " + text)["ok"]:
            raise RuntimeError("nothing to tap at %r on %s: %r" % (text, self.s["page"], [t[0] for t in self.s["texts"]]))

    def sees(self, text):
        return any(text in t[0] for t in self.do("look")["texts"])

    def offers(self, text):
        return any(t == [text, True] for t in self.do("look")["texts"])

    def switch(self, name):
        """what the switch of that name says"""
        t = [t[0] for t in self.do("look")["texts"]]
        return next((x for x in t[t.index(name):] if x in ("On", "Off")), None)

    def of(self, kind):
        return [r[1] for r in self.do("look")["rows"] if r[0] == kind]

    def comes(self, text, timeout=60):
        ok = pump(lambda: self.sees(text), timeout)
        if not ok:
            print("  (wanted %r; on %s: %r)" % (text, self.s["page"], [t[0] for t in self.s["texts"]]))
        return ok

    def on(self, page, timeout=60):
        ok = pump(lambda: self.do("look")["page"] == page, timeout)
        if not ok:
            print("  (on %s, wanted %s: %r)" % (self.s["page"], page, [t[0] for t in self.s["texts"]]))
        return ok

    def add(self, address, login=("alice", PW)):
        """Add an account, to Continue"""
        self.do("go accounts")
        self.tap("Add an account")
        self.tap("Other server" if login else "Nextcloud")
        self.do("type " + address)
        for text in login or ():
            self.do("enter")
            self.do("type " + text)
        self.tap("Continue")

    def added(self, address):
        self.add(address)
        self.on("acc-choose")
        self.tap("Continue")
        self.on("acc-leaves")
        self.tap("Start syncing")
        return self.on("account", 90)

    def end(self):
        self.p.stdin.close()
        self.p.wait(20)


tmp = tempfile.mkdtemp(prefix="acc-")
certs = Certs(os.path.join(tmp, "certs"))
os.environ.pop("GLASSINE_PIM_SETTINGS", None)
stops = []


def radicale(name):
    r = Radicale(os.path.join(tmp, name), {"alice": PW})
    r.mkcalendar("alice", "work", "Work")
    r.mkaddressbook("alice", "people", "People")
    stops.append(r)
    return r


def front(r, **kw):
    f = Front(r, certs, **kw)
    stops.append(f)
    return f


def person(**extra):
    p = Person(tempfile.mkdtemp(prefix="pim-", dir=tmp), dict(ENV, SSL_CERT_FILE=certs.ca, **extra)).start()
    stops.append(p)
    return p


def accounts(p):
    return p.call("Accounts", "ListAccounts")


def account(p, aid):
    return p.call("Accounts", "GetAccount", "s", aid)


def a_file(name, text):
    f = os.path.join(tmp, name)
    with open(f, "w", newline="") as fh:
        fh.write(text)
    return f


def part_account():
    p, r = person(), radicale("remote")
    f = front(r)
    s = Settings()
    check("no accounts: the one sentence", s.sees("Your calendars and contacts are kept on this device only."))
    check("on this device: the calendar and the address book", s.sees("On this device") and {"Calendar", "Address book"} <= set(s.of("kv")))
    check("no file chooser on the bus: no Import", not s.sees("Import a file"))
    here = "localhost:%d" % f.port
    s.add(here)
    check("another server: signed in, the calendars to choose", s.on("acc-choose") and set(s.of("tog")) == {"Work", "People"})
    check("no choice of where new entries go (the apps choose)", not s.sees("New entries go to"))
    s.tap("Continue")
    check("the sentence names the server", s.on("acc-leaves") and s.sees("goes to localhost"))
    s.tap("Start syncing")
    check("added: the account's page", s.on("account", 90) and len(accounts(p)) == 1)
    aid = accounts(p)[0]["id"]
    check("the service's own preselection accepted: new events go to Work",
          any(c["account"] == aid and c["name"] == "Work" and c["href"] == p.call("Store", "GetDefaults")["event"] for c in p.call("Store", "ListCollections")))
    check("its status arrives and is shown", s.comes("Synced", 90))
    check("(the service's time of it has a fraction)", isinstance(account(p, aid)["status"]["last_sync"], float))
    s2 = Settings()
    check("a list with that time, asked for at the start", s2.do("look")["loaded"] and len(s2.of("acct")) == 1)
    s2.end()
    s.tap(accounts(p)[0]["name"])
    s.do("wipe")
    s.do("type Work calendar")
    s.do("enter")
    check("renamed through the service", pump(lambda: account(p, aid)["name"] == "Work calendar"))
    s.tap("Sync")
    check("Sync off: paused, and said", pump(lambda: account(p, aid)["paused"]) and pump(lambda: s.of("status-box") == ["Paused"], 20))
    s.tap("Sync")
    check("Sync on: resumed", pump(lambda: not account(p, aid)["paused"]))
    pump(lambda: s.of("status-box")[0].startswith("Synced"))
    n = account(p, aid)["status"]["last_sync"]
    s.tap("Sync now")
    check("Sync now syncs, without an error", pump(lambda: account(p, aid)["status"]["last_sync"] > n) and not s.of("alert"))
    s.do("go account")
    s.tap("Changed in two places")
    check("the service's list of versions (empty)", s.comes("Nothing was changed in two places.", 20))
    for what, empty in (("refused", "Every entry was accepted."), ("waiting", "Nothing is waiting.")):      # (their rows are off with nothing in them)
        s.do("go account")
        s.do("list " + what)
        check("%s: the service's list (empty)" % what, s.comes(empty, 20))
    s.add(here)
    check("the same account again: said", s.comes("This account is already on this device."))
    s.tap("Open that account")
    check("... opens it", s.on("account", 5) and s.s["account"] == aid)
    s.do("file " + a_file("holidays.ics", EVENT % ("imp-1", "20261101T000000Z", "20261101T000000Z", "Holiday")))
    check("a file: what it holds", s.comes("1 event", 20))
    s.tap("Import")
    check("... one result line", s.comes("1 added, 0 were already there", 30))
    s.do("go account")
    s.tap("Remove")
    check("remove: asked", s.comes("Remove this account?", 20))
    s.tap("Remove from this device")
    check("removed: no account, the list again", pump(lambda: not accounts(p), 30) and s.on("accounts", 10) and s.sees("was removed."))


def part_versions():
    """a collection off and on, two versions of an entry, a revoked password"""
    p, r = person(), radicale("remote2")
    f = front(r)
    r.put("alice", "/alice/work/c.ics", ev("c", "First", "20261101T000000Z"))
    s = Settings()
    s.added("localhost:%d" % f.port)
    aid = accounts(p)[0]["id"]
    synced = lambda: account(p, aid)["status"]["state"] == "synced"  # noqa: E731
    linked = lambda: next(x for x in account(p, aid)["remote_collections"] if x["name"] == "Work")["linked"]  # noqa: E731
    pump(synced, 90)
    s.comes("Synced", 20)
    s.tap("Work")
    check("a collection with entries: asked first", s.comes("Stop syncing Work?", 20) and s.sees("holds 1 entry."))
    s.tap("Keep a copy on this device")
    check("... off on the service", pump(lambda: not linked(), 30))
    check("... the page follows", pump(lambda: s.switch("Work") == "Off", 20))
    s.tap("Work")
    check("on again: linked, without a question", pump(linked, 30) and s.do("look")["sheet"] is None)
    pump(synced)
    s.tap("Sync")
    pump(lambda: account(p, aid)["paused"], 20)
    work = next(c for c in p.call("Store", "ListCollections") if c["account"] == aid and c["name"] == "Work")["href"] + "c.ics"
    r.put("alice", "/alice/work/c.ics", ev("c", "On the server", "20261102T000000Z"))
    time.sleep(1.1)
    put = p.put(work, ev("c", "On the device", "20261103T000000Z"))[0]
    pump(lambda: s.sees("Paused"), 20)
    s.tap("Sync")
    check("changed on both sides while paused (%s)" % put, put in (201, 204) and pump(lambda: p.call("Accounts", "ListReplaced", "s", aid)))
    s.tap("Changed in two places")
    check("the kept version as text", s.comes("On the server", 20))
    # the sync that found the two versions finishes first: a restore while it still runs loses to it
    pump(synced)
    time.sleep(2)
    s.tap("Use this one")
    last = [time.monotonic()]

    def again(done):
        if not done and time.monotonic() - last[0] > 5:     # a sync that was running took no notice: once more
            last[0] = time.monotonic()
            p.call("Accounts", "SyncNow", "s", aid)
        return done
    check("Use this one: it is the entry again, on the server too", pump(lambda: again(
        b"On the server" in r.get("alice", "/alice/work/c.ics")[2] and b"On the server" in p.get(work)[2]), 90))
    s.do("go account")
    r.set_password("alice", "new-password")
    p.call("Accounts", "SyncNow", "s", aid)
    check("a revoked password: Sign in again on the page", pump(lambda: again(s.offers("Sign in again"))))
    s.tap("Sign in again")
    check("... the user name kept", s.on("acc-password") and s.s["user"] == "alice")
    s.do("password")
    s.do("type new-password")
    s.tap("Continue")
    check("... signed in: the account's page, syncing again", s.on("account") and pump(synced))


def part_flow():
    """the turns of adding one"""
    p, r = person(), radicale("remote")
    f = front(r)
    here = "localhost:%d" % f.port
    s = Settings()
    s.add(here, ("alice", "wrong"))
    check("a refused password: said once for both fields", s.comes("refused the sign-in") and len(s.of("alert")) == 1 and s.s["pw"] == "")
    s.do("password")
    s.do("type " + PW)
    s.tap("Continue")
    check("... corrected: signed in", s.on("acc-choose"))
    s.tap("Cancel")
    check("Cancel at choose: nothing added", s.on("accounts", 10) and pump(lambda: not accounts(p), 10))
    s.add("http://" + here)
    check("http: refused under the address", s.comes("This address isn't encrypted", 30))
    s.add("localhost:1")
    check("an address with nothing there: said under it", s.comes("Can't reach localhost."))
    fs = front(r, cert="self1")
    s.add("localhost:%d" % fs.port)
    fp = certs.fingerprint("self1").replace(":", "").upper()
    check("an untrusted certificate: its fingerprint in groups", s.on("acc-cert") and s.sees("%s %s %s %s  " % (fp[:2], fp[2:4], fp[4:6], fp[6:8])))
    s.tap("Trust this certificate")
    check("... trusted: the typed password goes on by itself", s.on("acc-choose"))
    s.tap("Wi-Fi")
    check("leaving by a tab: nothing added", s.s["pw"] == "" and pump(lambda: not accounts(p), 10))
    target = front(r)
    fr = front(r, redirect="https://127.0.0.1:%d/" % target.port)
    s.add("https://localhost:%d/nothing/" % fr.port)
    check("another host: named", s.on("acc-host") and s.sees("127.0.0.1"))
    s.tap("Continue")
    check("... on with it", s.on("acc-choose"))
    s.tap("Cancel")
    nc = front(r, mode="nextcloud")
    s.add("localhost:%d" % nc.port, None)
    check("nextcloud, no browser here: the server's sign-in link", s.on("acc-browser") and s.sees("no web browser") and s.sees(nc.base + "/login/v2/flow/") and len(s.of("code")) == 1)
    nc.grant("alice")
    check("granted in the browser: choose", s.on("acc-choose"))
    s.do("go about")
    check("leaving after that gives the app password back", pump(lambda: bool(nc.revoked), 15) and not accounts(p))


def part_gone():
    """nobody signs in in time; the service gone, or an older one; the program itself"""
    p, r = person(GLASSINE_PIM_LOGIN_WAIT="2"), radicale("remote")
    nc = front(r, mode="nextcloud")
    s = Settings()
    s.add("localhost:%d" % nc.port, None)
    check("nobody signed in: Try again", pump(lambda: s.offers("Try again")))
    s.tap("Try again")
    check("... the sign-in page once more", pump(lambda: s.do("look")["page"] == "acc-browser" and not s.offers("Try again"), 30))
    s.tap("Cancel")
    p.stop()
    check("the service isn't running: said plainly", s.comes(MISSING, 20) and s.offers("Try again"))
    s.end()

    # only ListAccounts answers
    node = Gio.DBusNodeInfo.new_for_xml("<node><interface name='org.glassine.Pim1.Accounts'><method name='ListAccounts'>"
                                        "<arg type='aa{sv}' direction='out'/></method></interface></node>")
    A = Gio.DBusConnectionFlags
    stub = Gio.DBusConnection.new_for_address_sync(os.environ["DBUS_SESSION_BUS_ADDRESS"], A.AUTHENTICATION_CLIENT | A.MESSAGE_BUS_CONNECTION, None, None)
    text = {k: GLib.Variant("s", v) for k, v in (("id", "x1"), ("kind", "other"), ("name", "Old service"), ("host", "example.org"), ("user", "u"))}
    state = {k: GLib.Variant("s", v) for k, v in (("state", "synced"), ("words", "Synced just now"), ("action", "sync-now"))}
    acct = dict(text, paused=GLib.Variant("b", False), collections=GLib.Variant("as", []), remote_collections=GLib.Variant("aa{sv}", []), status=GLib.Variant("a{sv}", state))
    stub.register_object("/org/glassine/Pim1", node.interfaces[0], lambda c, s_, p_, i, m, a, inv: inv.return_value(GLib.Variant("(aa{sv})", ([acct],))), None, None)
    import threading
    loop = GLib.MainLoop()
    threading.Thread(target=loop.run, daemon=True).start()
    name = lambda method, sig, *a: stub.call_sync("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", method, GLib.Variant(sig, a), None, 0, -1, None)  # noqa: E731
    name("RequestName", "(su)", "org.glassine.Pim1", 4)
    s = Settings()
    check("an older service: the list still shows", s.of("acct") == ["Old service"])
    s.tap("Old service")
    s.tap("Changed in two places")
    check("... a call it lacks is said on its page", s.comes("has no ListReplaced", 20))
    s.do("go account")
    s.tap("Remove")
    check("... Remove too", s.comes("has no GetRemovalInfo", 20) and s.s["sheet"] is None)
    s.end()
    name("ReleaseName", "(s)", "org.glassine.Pim1")

    card = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:%s\r\nFN:%s\r\nN:%s;;;;\r\nEND:VCARD\r\n"
    vcf = a_file("people.vcf", card % ("c1", "Ada", "Ada") + card % ("c2", "Bo", "Bo"))

    def run(tag):
        out = os.path.join(OUT, tag)
        subprocess.run(["strace", "-f", "-qq", "-e", "trace=connect", "-o", out + ".strace", PROGRAM, "--render", out + ".png", "--page", "accounts",
                        "--import", vcf, "--markers", out + ".json"], check=True, timeout=60)
        with open(out + ".json") as m, open(out + ".strace") as t:
            return [w["label"] for w in json.load(m)["widgets"]], [ln for ln in t if "connect(" in ln]
    p = person()
    got, conns = run("import-settings")
    check("the program is Settings to the service: the file is read", "Import into" in got)
    check("it connects to local sockets only (%d)" % len(conns), conns and all("AF_UNIX" in c for c in conns))
    p.stop()
    p = person(GLASSINE_PIM_SETTINGS="/usr/bin/gdbus")
    check("another program isn't: refused, said on the page", "Nothing was imported" in run("import-other")[0])


try:
    globals()["part_" + PART]()
finally:
    for x in reversed(stops):
        try:
            x.stop()
        except Exception as e:  # noqa: BLE001
            print("  (stopping: %r)" % e)
    shutil.rmtree(tmp, ignore_errors=True)
print("%s: %d checks passed" % (PART, n_ok) if not fail else PART + ": FAILED")
sys.exit(fail)
