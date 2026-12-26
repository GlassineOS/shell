#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-2.0-or-later
"""bluez.py LOG: a stand-in for BlueZ on the system bus: an adapter that is on, a paired mouse, and a
keyboard and a speaker nearby. The keyboard shows a code to be confirmed, the speaker refuses. LOG
gets a line per call that changes something."""
import sys

from gi.repository import Gio, GLib

log = open(sys.argv[1], "w", buffering=1)
V = GLib.Variant
A, D = "/org/bluez/hci0", "/org/bluez/hci0/dev_"
devs = {
    D + "1": dict(Alias=V("s", "Mouse"), Name=V("s", "Mouse"), Address=V("s", "00:00:5E:00:53:01"), Icon=V("s", "input-mouse"), Paired=V("b", True), Trusted=V("b", True), Connected=V("b", False)),
    D + "2": dict(Alias=V("s", "Keys"), Name=V("s", "Keys"), Address=V("s", "00:00:5E:00:53:02"), Icon=V("s", "input-keyboard"), RSSI=V("n", -40)),
    D + "3": dict(Alias=V("s", "Box"), Name=V("s", "Box"), Address=V("s", "00:00:5E:00:53:03"), Icon=V("s", "audio-card"), RSSI=V("n", -60)),
}
agent = []
XML = """<node>
<interface name='org.freedesktop.DBus.ObjectManager'><method name='GetManagedObjects'><arg type='a{oa{sa{sv}}}' direction='out'/></method></interface>
<interface name='org.bluez.AgentManager1'><method name='RegisterAgent'><arg type='o' direction='in'/><arg type='s' direction='in'/></method></interface>
<interface name='org.bluez.Adapter1'><method name='StartDiscovery'/><method name='StopDiscovery'/><method name='RemoveDevice'><arg type='o' direction='in'/></method></interface>
<interface name='org.bluez.Device1'><method name='Pair'/><method name='CancelPairing'/><method name='Connect'/><method name='Disconnect'/>
<property name='Trusted' type='b' access='readwrite'/></interface></node>"""
faces = {i.name: i for i in Gio.DBusNodeInfo.new_for_xml(XML).interfaces}
waiting = []


def fail(inv, name):
    inv.return_dbus_error("org.bluez.Error." + name, "Authentication " + name.replace("Authentication", ""))


def called(conn, sender, path, iface, method, args, inv):
    d = devs.get(path)
    if method == "GetManagedObjects":
        o = {A: {"org.bluez.Adapter1": {"Powered": V("b", True)}}}
        o.update({p: {"org.bluez.Device1": v} for p, v in devs.items()})
        return inv.return_value(V("(a{oa{sa{sv}}})", (o,)))
    print(method, path.rsplit("/", 1)[-1], *args.unpack(), file=log)
    if method == "RegisterAgent":
        if agent and agent[0][0] == sender:
            return inv.return_dbus_error("org.bluez.Error.AlreadyExists", "Already Exists")
        agent[:] = [(sender, args.unpack()[0])]       # (the one of a program that is gone goes with it)
    elif method == "Pair":
        if path == D + "3":
            return fail(inv, "AuthenticationFailed")
        waiting.append(inv)

        def answered(c, r):
            try:
                c.call_finish(r)
            except GLib.Error as e:
                print("refused", "Rejected" in e.message or e.message, file=log)
                return waiting and fail(waiting.pop(), "AuthenticationRejected")
            print("confirmed", file=log)
            d["Paired"] = V("b", True)
            waiting.pop().return_value(None)
        conn.call(agent[0][0], agent[0][1], "org.bluez.Agent1", "RequestConfirmation", V("(ou)", (path, 7042)), None, 0, 60000, None, answered)
        return
    elif method == "CancelPairing" and waiting:
        fail(waiting.pop(), "AuthenticationCanceled")
    elif method in ("Connect", "Disconnect"):
        d["Connected"] = V("b", method == "Connect")
    elif method == "RemoveDevice":
        devs.pop(args.unpack()[0], None)
    inv.return_value(None)


def changed(conn, sender, path, iface, prop, value):
    print("Set", path.rsplit("/", 1)[-1], prop, value.unpack(), file=log)
    devs[path][prop] = value
    return True


def ready(conn, name):
    for path, names in [("/", ["org.freedesktop.DBus.ObjectManager"]), ("/org/bluez", ["org.bluez.AgentManager1"]), (A, ["org.bluez.Adapter1"])] + [(p, ["org.bluez.Device1"]) for p in devs]:
        for n in names:
            conn.register_object(path, faces[n], called, lambda c, s, p, i, k: devs[p][k], changed)
    print("ready", file=log)


Gio.bus_own_name(Gio.BusType.SYSTEM, "org.bluez", 0, ready, None, None)
GLib.MainLoop().run()
