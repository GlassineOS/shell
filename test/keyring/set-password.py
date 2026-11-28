# Sets PASSWORD on the empty-password login keyring, as a later device unlock would
import sys
from gi.repository import Gio, GLib
bus = Gio.bus_get_sync(Gio.BusType.SESSION)
N, P = "org.freedesktop.secrets", "/org/freedesktop/secrets"
_, s = bus.call_sync(N, P, "org.freedesktop.Secret.Service", "OpenSession", GLib.Variant("(sv)", ("plain", GLib.Variant("s", ""))),
                     GLib.VariantType("(vo)"), 0, 10000, None).unpack()
bus.call_sync(N, P, "org.gnome.keyring.InternalUnsupportedGuiltRiddenInterface", "ChangeWithMasterPassword",
              GLib.Variant("(o(oayays)(oayays))", ("/org/freedesktop/secrets/collection/login", (s, b"", b"", "text/plain"),
                                                  (s, b"", sys.argv[1].encode(), "text/plain"))), None, 0, 10000, None)
