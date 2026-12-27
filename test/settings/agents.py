"""glassine-nm-agent and glassine-update-notice against a stand-in for NetworkManager and one for the
notices, both on a session bus of its own.
    dbus-run-session -- python3 agents.py NM-AGENT UPDATE-NOTICE"""
import os
import subprocess
import sys
import tempfile
import time

import gi
gi.require_version("Gio", "2.0")
from gi.repository import Gio, GLib  # noqa: E402

NM = "org.freedesktop.NetworkManager"
NOTE = "org.freedesktop.Notifications"
XML = """<node><interface name='org.freedesktop.NetworkManager.AgentManager'><method name='RegisterWithCapabilities'>
<arg type='s' direction='in'/><arg type='u' direction='in'/></method></interface>
<interface name='org.freedesktop.Notifications'><method name='Notify'><arg type='s' direction='in'/><arg type='u' direction='in'/>
<arg type='s' direction='in'/><arg type='s' direction='in'/><arg type='s' direction='in'/><arg type='as' direction='in'/>
<arg type='a{sv}' direction='in'/><arg type='i' direction='in'/><arg type='u' direction='out'/></method></interface></node>"""
D = tempfile.mkdtemp()
fail = 0
agents, notes = [], []


def check(ok, what, more=""):
    global fail
    print(("ok   " if ok else "FAIL ") + what + ("" if ok else "   %r" % (more,)), flush=True)
    fail |= not ok


def until(f, secs=8):
    end = time.monotonic() + secs
    while not f() and time.monotonic() < end:
        GLib.MainContext.default().iteration(False)
        time.sleep(.005)
    return f()


def pause(secs):
    until(lambda: False, secs)


def bus():
    return Gio.DBusConnection.new_for_address_sync(
        os.environ["DBUS_SESSION_BUS_ADDRESS"],
        Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT | Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION, None, None)


def called(conn, sender, path, iface, method, v, inv):
    if method == "Notify":
        notes.append(v.unpack())
        inv.return_value(GLib.Variant("(u)", (len(notes),)))
    else:
        agents.append((sender, v.unpack()))
        inv.return_value(None)


info = Gio.DBusNodeInfo.new_for_xml(XML)


def network_manager():
    b = bus()
    b.register_object("/org/freedesktop/NetworkManager/AgentManager", info.interfaces[0], called, None, None)
    Gio.bus_own_name_on_connection(b, NM, Gio.BusNameOwnerFlags.NONE, None, None)
    return b


shell = bus()
shell.register_object("/org/freedesktop/Notifications", info.interfaces[1], called, None, None)
Gio.bus_own_name_on_connection(shell, NOTE, Gio.BusNameOwnerFlags.NONE, None, None)
nm = network_manager()
with open(D + "/settings", "w") as f:
    f.write('#!/bin/sh\nprintf "%%s|" "$@" >> %s/opened\necho >> %s/opened\n' % (D, D))
os.chmod(D + "/settings", 0o755)
env = dict(os.environ, GLASSINE_NM_BUS="session", GLASSINE_SETTINGS=D + "/settings", GLASSINE_UPDATE_RESULT=D + "/result",
           GLASSINE_UPDATE_CONF=D + "/conf", GLASSINE_UPDATE_SEEN=D + "/state/seen", GLASSINE_UPDATE_POLL="1")


def opened():
    try:
        with open(D + "/opened") as f:
            return f.read().splitlines()
    except OSError:
        return []


def signal(name, *a):
    shell.emit_signal(None, "/org/freedesktop/Notifications", NOTE, name, GLib.Variant({"ActionInvoked": "(us)", "NotificationClosed": "(uu)"}[name], a))


def ask(ssid, flags, setting="802-11-wireless-security", by=None, uuid=None, kind="802-11-wireless", method="GetSecrets", key="wpa-psk"):
    con = {"connection": {"uuid": GLib.Variant("s", uuid or "u-" + ssid), "id": GLib.Variant("s", ssid), "type": GLib.Variant("s", kind)},
           "802-11-wireless": {"ssid": GLib.Variant("ay", ssid.encode())}, "802-11-wireless-security": {"key-mgmt": GLib.Variant("s", key)}}
    v = {"GetSecrets": lambda: GLib.Variant("(a{sa{sv}}osasu)", (con, "/c/1", setting, [], flags)),
         "CancelGetSecrets": lambda: GLib.Variant("(os)", ("/c/1", setting)), "SaveSecrets": lambda: GLib.Variant("(a{sa{sv}}o)", (con, "/c/1")),
         "DeleteSecrets": lambda: GLib.Variant("(a{sa{sv}}o)", (con, "/c/1"))}[method]()
    got = []

    def done(c, r):
        try:
            c.call_finish(r)
            got.append("")
        except GLib.Error as e:
            got.append(Gio.DBusError.get_remote_error(e))
    (by or nm).call(agents[-1][0], "/org/freedesktop/NetworkManager/SecretAgent", NM + ".SecretAgent", method, v, None, Gio.DBusCallFlags.NONE, 5000, None, done)
    until(lambda: got)
    pause(.15)
    return (got or ["no answer"])[0].rsplit(".", 1)[-1]


p = subprocess.Popen([sys.argv[1]], env=env)
check(until(lambda: agents) and agents[0][1] == ("org.glassine.nm-agent", 0), "the agent registers with NetworkManager", agents)
check(ask("Home", 1) == "NoSecrets" and len(notes) == 1, "a password is needed: no secrets, one notice", notes)
n = notes[0] if notes else [None] * 8
check((n[0], *n[2:6], n[6].get("desktop-entry"), n[7]) == ("Wi-Fi", "network-wireless-symbolic", "Home needs its password", "Tap to enter it.", ["default", "Enter password"], "org.glassine.Settings", 0), "what it says", n)
check(ask("Home", 3) == "NoSecrets" and len(notes) == 1, "asked again while it is on the screen: no second one", notes)
ask("Office", 3)
check(notes[-1][3:5] == ("Office refused the password", "Tap to enter the new one."), "a refused password", notes[-1])
ask("eduroam", 1, "802-1x")
check(notes[-1][3:5] == ("eduroam needs your login", "Tap to enter the user name and password."), "a login", notes[-1])
ask("Enterprise", 3, key="wpa-eap")
check(notes[-1][3] == "Enterprise needs your login", "a login by its key management", notes[-1])
c = len(notes)
check([ask("Back", 0), ask("Tunnel", 1, "vpn"), ask("Wire", 1, "802-1x", kind="802-3-ethernet")] == ["NoSecrets"] * 3 and len(notes) == c, "in the background, a VPN, a cable: no secrets, no notice", notes[c:])
check([ask("Home", 0, method=m) for m in ("CancelGetSecrets", "SaveSecrets", "DeleteSecrets")] == [""] * 3, "cancel, save and delete are answered")
check(ask("Mallory", 1, by=shell) == "AccessDenied" and len(notes) == c, "another program than NetworkManager is refused", notes[c:])
signal("ActionInvoked", 1, "other")
signal("ActionInvoked", 99, "default")
pause(.3)
check(opened() == [], "another action, another program's notice: nothing opens", opened())
signal("ActionInvoked", 1, "default")
check(until(lambda: len(opened()) == 1) and opened() == ["wifi-ask|Home|--uuid|u-Home|"], "a tap opens Settings on the network", opened())
signal("ActionInvoked", 3, "default")
check(until(lambda: len(opened()) == 2) and opened()[1] == "wifi-ask|eduroam|--eap|--uuid|u-eduroam|", "and on the login", opened())
signal("NotificationClosed", 2, 2)
signal("ActionInvoked", 2, "default")
pause(.3)
check(len(opened()) == 2, "put away: nothing opens", opened())
ask("Office", 3)
check(len(notes) == c + 1, "asked again after it was put away: a new notice", notes[c:])
nm.close_sync(None)
pause(.3)
nm = network_manager()
check(until(lambda: len(agents) == 2), "NetworkManager started again: registered again", agents)
check(ask("Home", 1) == "NoSecrets" and notes[-1][3] == "Home needs its password", "and heard", notes[-1])
check(p.poll() is None, "it still runs", p.poll())
p.terminate()
p.wait()

notes.clear()
os.unlink(D + "/opened")


def put(name, text):
    with open(D + "/new", "w") as f:
        f.write(text)
    os.replace(D + "/new", D + "/" + name)


p = subprocess.Popen([sys.argv[2]], env=env)
pause(3)
check(notes == [], "no result of an update: nothing", notes)
put("result", "result=available\nnewest=b3\n")
pause(1.5)
check(notes == [], "available, and it is fetched by itself: nothing", notes)
put("conf", "notify\n")
check(until(lambda: notes) and notes[0][3:6] == ("Update available", "Open Settings to download it.", ["default", "Open Settings"]), "Notify only: said", notes)
pause(1.5)
check(len(notes) == 1, "once", notes)
put("result", "result=staged\nstaged=b3\nnewest=b3\n")
n = until(lambda: len(notes) == 2) and notes[1]
check(n and (n[0], *n[2:5]) == ("System update", "system-software-update", "Update ready", "Restart to update."), "ready", notes)
signal("ActionInvoked", 7, "default")
pause(.3)
check(opened() == [], "another program's notice: nothing opens", opened())
signal("ActionInvoked", 2, "default")
check(until(opened) == ["about|"], "a tap opens About", opened())
p.terminate()
p.wait()
with open(D + "/state/seen") as f:
    check(f.read() == "staged:b3\n", "which one it was is kept")
p = subprocess.Popen([sys.argv[2]], env=env)
pause(3.5)
check(len(notes) == 2, "a new session: not said again", notes)
p.terminate()
p.wait()
sys.exit(fail)
