#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-2.0-or-later
"""pim.py LOG: a stand-in for GlassineOS/pim's account service on the session bus. An account is added
at any address with the password "right"; Sync now fails. LOG gets a line per call. SIGUSR1: the first
sync counts up, twice. SIGUSR2: it is done."""
import signal
import sys

from gi.repository import Gio, GLib

log = open(sys.argv[1], "w", buffering=1)
P, B = "/org/glassine/Pim1", "org.glassine.Pim1"
m = lambda name, i="", o="": "<method name='%s'>%s</method>" % (name, "".join("<arg type='%s' direction='%s'/>" % (t, d) for l, d in ((i, "in"), (o, "out")) for t in l.split()))  # noqa: E731
s = lambda name, a="": "<signal name='%s'>%s</signal>" % (name, "".join("<arg type='%s'/>" % t for t in a.split()))  # noqa: E731
XML = "<node><interface name='%s.Accounts'>%s</interface><interface name='%s.Store'>%s</interface><interface name='%s.Flow'>%s</interface></node>" % (
    B, m("ListAccounts", "", "aa{sv}") + m("StartFlow", "s", "o") + m("Reconnect", "s", "o") + m("Rename", "s s") + m("SetPaused", "s b") + m("SyncNow", "s")
    + m("SetCollectionEnabled", "s s b b") + m("GetRemovalInfo", "s", "a{sv}") + m("Remove", "s b") + m("InspectImport", "s", "a{sv}") + m("Import", "s s", "x x")
    + s("AccountsChanged") + s("StatusChanged", "s a{sv}"),
    B, m("ListCollections", "", "aa{sv}") + s("CollectionsChanged"),
    B, m("GetState", "", "a{sv}") + m("SubmitAddress", "s") + m("SubmitPassword", "s s") + m("Choose", "as a{ss}") + m("Confirm", "b") + m("Back") + m("Cancel") + s("StateChanged", "a{sv}"))
faces = {i.name: i for i in Gio.DBusNodeInfo.new_for_xml(XML).interfaces}
accounts, flow, owner = [], {}, None


def var(v):
    if isinstance(v, (bool, str)):
        return GLib.Variant("b" if isinstance(v, bool) else "s", v)
    if isinstance(v, int):
        return GLib.Variant("x", v)
    if isinstance(v, list):
        return GLib.Variant("aa{sv}", [{k: var(x) for k, x in d.items()} for d in v]) if v and isinstance(v[0], dict) else GLib.Variant("as", v)
    if v and all(isinstance(x, str) for x in v.values()):
        return GLib.Variant("a{ss}", v)
    return GLib.Variant("a{sv}", {k: var(x) for k, x in v.items()})


d = lambda v: {k: var(x) for k, x in v.items()}  # noqa: E731


def emit(path, face, name, sig=None, *a):
    conn.emit_signal(None, path, B + "." + face, name, GLib.Variant(sig, a) if sig else None)


def go(state, wait=0, **more):
    def now():
        addr = more.pop("address", flow.get("address", ""))
        flow.clear()
        flow.update(more, address=addr, state=state, can_back=state != "address")
        emit(P + "/Flow/1", "Flow", "StateChanged", "(a{sv})", d(flow))
        if state == "done":
            accounts.append({"id": "a1", "kind": "other", "name": "sample@example.org", "host": "example.org", "user": "sample", "paused": False, "collections": ["/me/a1-home/"],
                             "remote_collections": [{"remote": "/r/home/", "type": "calendar", "name": "Home", "kinds": ["event"], "linked": True, "read_only": False}],
                             "status": {"state": "syncing", "words": "Syncing… 0 of 40", "action": "", "progress_done": 0, "progress_total": 40}})
            emit(P, "Accounts", "AccountsChanged")
    GLib.timeout_add(wait, lambda: now() or False)


def called(c, sender, path, iface, method, args, inv):
    global owner
    a = args.unpack()
    if method not in ("ListAccounts", "ListCollections", "GetState"):
        print(method, *a, file=log)
    out = None
    if iface.endswith("Flow") and sender != owner:
        return inv.return_dbus_error(B + ".Error.NotAllowed", "Another program began this.")
    if method == "ListAccounts":
        out = GLib.Variant("(aa{sv})", ([d(x) for x in accounts],))
    elif method == "ListCollections":
        out = GLib.Variant("(aa{sv})", ([d({"href": "/me/calendar/", "type": "calendar", "name": "Calendar", "kinds": ["event", "todo"], "on_this_device": True, "count": 7})],))
    elif method == "StartFlow":
        owner = sender
        flow.clear()
        flow.update(state="address")
        out = GLib.Variant("(o)", (P + "/Flow/1",))
    elif method == "GetState":
        out = GLib.Variant("(a{sv})", (d(flow),))
    elif method == "SubmitAddress":
        go("finding")
        go("password", 300, words="Type your password.", address=a[0])
    elif method == "SubmitPassword":
        go("finding")
        if a[1] == "right":
            go("choose", 300, host="example.org", collections=[{"remote": "/r/home/", "type": "calendar", "name": "Home", "kinds": ["event"], "read_only": False}], defaults={"event": "/r/home/"})
        else:
            go("password", 300, words="The server refused the sign-in.")
    elif method == "Choose":
        go("leaves", copy_count=7, host="example.org")
    elif method == "Confirm":
        go("adding")
        go("done", 400, account="a1")
    elif method == "SyncNow":
        return inv.return_dbus_error(B + ".Error.Failed", "The network is off.")
    elif method == "GetRemovalInfo":
        out = GLib.Variant("(a{sv})", (d({"waiting": 2}),))
    elif method == "Remove":
        accounts.clear()
        emit(P, "Accounts", "AccountsChanged")
    inv.return_value(out)


def count():
    for n in (10, 20):
        accounts[0]["status"].update(progress_done=n, words="Syncing… %d of 40" % n)
        emit(P, "Accounts", "StatusChanged", "(sa{sv})", "a1", d(accounts[0]["status"]))
    return True


def synced():
    accounts[0]["status"] = {"state": "synced", "words": "Synced just now", "action": "sync-now", "last_sync": 1}
    emit(P, "Accounts", "StatusChanged", "(sa{sv})", "a1", d(accounts[0]["status"]))
    return True


conn = Gio.bus_get_sync(Gio.BusType.SESSION, None)
for path, face in ((P, "Accounts"), (P, "Store"), (P + "/Flow/1", "Flow")):
    conn.register_object(path, faces[B + "." + face], called, None, None)
Gio.bus_own_name_on_connection(conn, B, 0, None, None)
GLib.unix_signal_add(GLib.PRIORITY_DEFAULT, signal.SIGUSR1, count)
GLib.unix_signal_add(GLib.PRIORITY_DEFAULT, signal.SIGUSR2, synced)
GLib.MainLoop().run()
