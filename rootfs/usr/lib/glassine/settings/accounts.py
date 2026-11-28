"""Accounts: calendars and contacts (spec 014). The client of GlassineOS/pim's account
service (org.glassine.Pim1 on the session bus): the person's accounts with their status,
the pages of adding one (one page per step of the service's connection flow), an
account's page, the versions changed in two places, the entries not accepted, the
changes waiting, and importing a file.

Settings makes no network request for accounts: it shows what the account service says
and passes on what the person types. The service answers the changes and the lists only
to the Settings program itself (pim README "Who may use accounts"), so this runs inside
glassine-settings, never in a helper.

Pages: accounts, acc-kind, the add pages (acc-address acc-finding acc-host acc-cert
acc-browser acc-password acc-choose acc-leaves acc-adding acc-failed), account, acc-ask
(the remove or turn-off question as a page, in a small window), acc-versions,
acc-refused, acc-waiting, acc-import.

Data: Demo (the boards' sample data, an in-process stand-in for the service) or Real
(Gio D-Bus, asynchronous, on the session bus, only once an Accounts page opens).
"""
import os
import time

from gi.repository import Gio, GLib

from . import blocks as B
from glassine_ui import paint as P
from .blocks import Block, gh
from .theme import OFF
from .packages import Para, Mono, Status, Lines

BUS, PATH = "org.glassine.Pim1", "/org/glassine/Pim1"
ACC, STORE, FLOW = BUS + ".Accounts", BUS + ".Store", BUS + ".Flow"
PAGES = ("accounts", "acc-kind", "acc-address", "acc-finding", "acc-host", "acc-cert", "acc-browser", "acc-password",
         "acc-choose", "acc-leaves", "acc-adding", "acc-failed", "account", "acc-ask", "acc-versions", "acc-refused",
         "acc-waiting", "acc-import")
# the add pages: leaving them by any other way ends the flow (FR-038)
ADD = ("acc-kind", "acc-address", "acc-finding", "acc-host", "acc-cert", "acc-browser", "acc-password", "acc-choose",
       "acc-leaves", "acc-adding", "acc-failed")
FIELD_PAGES = ("acc-address", "acc-password", "account")
PARENT = {p: "accounts" for p in PAGES if p != "accounts"}
PARENT.update({"acc-versions": "account", "acc-refused": "account", "acc-waiting": "account", "acc-ask": "account"})
KINDS = [("event", "Events", "events"), ("todo", "To-dos", "to-dos"), ("journal", "Notes", "notes"),
         ("contact", "Contacts", "contacts")]
KIND_WORD = {k: w for k, _, w in KINDS}
# the status's action (pim's code) -> the button on its row (pim 001 FR-050)
ACTIONS = {"sync-now": "Sync now", "sign-in": "Sign in again", "trust": "Trust the new one", "resume": "Resume",
           "show-versions": "Compare", "show-refused": "Show them"}
NEED = ("sign-in", "certificate")              # statuses that need the person: bold, until dealt with
# icons: the icon theme's own names where glassine_ui has no Material name for them
ICON = {"synced": "check", "syncing": "sync", "waiting": "network-offline-symbolic",
        "unreachable": "network-offline-symbolic", "sign-in": "key", "certificate": "security-low-symbolic",
        "conflict": "view-dual-symbolic", "not-kept": "error", "paused": "media-playback-pause-symbolic"}
TAB_ICON = "calendar_month"
ICONS_USED = sorted(set(ICON.values()) | {TAB_ICON, "add", "network-server-symbolic", "web-browser-symbolic",
                                          "document-open-symbolic", "error", "check_circle", "chevron_right"})
# what Settings says under the status, by state (the boards' lines)
MORE = {"waiting": "They go out when the network is back.",
        "paused": "Nothing syncs. Changes made here wait until you resume.",
        "sign-in": "The server no longer accepts this device’s password. Changes wait until you sign in.",
        "certificate": "Syncing stopped. Trust the new certificate only if your provider confirms the change.",
        "not-kept": "They stay on this device unchanged and are tried again when they change.",
        "conflict": "The later change is in use; the other is kept for 30 days."}
FIRST = "The first sync. Every app can be used meanwhile."
STATUS_EVERY = 5.0                              # a status line during a first sync: at most this often (FR-042)
MISSING = "The calendar and contacts service isn’t running, so accounts can’t be shown or changed here."


class Err:
    """a failed call in plain words. kind: missing (no service), method (it lacks the call),
    refused (NotAllowed), or the service's own error"""

    def __init__(self, kind, words):
        self.kind, self.words = kind, words

    def __repr__(self):
        return "Err(%s, %r)" % (self.kind, self.words)


def err_of(e, method=""):
    name = Gio.DBusError.get_remote_error(e) or ""
    msg = e.message or ""
    if name and msg.startswith("GDBus.Error:" + name + ":"):
        msg = msg[len("GDBus.Error:" + name + ":"):]
    msg = msg.strip()
    if name in ("org.freedesktop.DBus.Error.ServiceUnknown", "org.freedesktop.DBus.Error.NameHasNoOwner") or \
            name.startswith("org.freedesktop.DBus.Error.Spawn"):
        return Err("missing", MISSING)
    if name in ("org.freedesktop.DBus.Error.UnknownMethod", "org.freedesktop.DBus.Error.UnknownInterface",
                "org.freedesktop.DBus.Error.UnknownObject", "org.freedesktop.DBus.Error.UnknownProperty"):
        return Err("method", "The calendar and contacts service on this system can’t do this (it has no %s)." % (method or "such call"))
    if name in ("org.freedesktop.DBus.Error.NoReply", "org.freedesktop.DBus.Error.Timeout") or \
            e.matches(Gio.io_error_quark(), Gio.IOErrorEnum.TIMED_OUT):
        return Err("timeout", "The calendar and contacts service didn’t answer.")
    if e.matches(Gio.io_error_quark(), Gio.IOErrorEnum.CLOSED) or e.matches(Gio.io_error_quark(), Gio.IOErrorEnum.NOT_CONNECTED):
        return Err("missing", MISSING)
    if name.endswith(".NotAllowed"):
        return Err("refused", msg or "The calendar and contacts service only answers Settings itself.")
    return Err(name.rsplit(".", 1)[-1].lower() or "failed", msg or "That didn’t work.")


def ago(t, now=None):
    d = int((now or time.time()) - t)
    if d < 60:
        return "just now"
    if d < 3600:
        return "%d minute%s ago" % (d // 60, "" if d // 60 == 1 else "s")
    if d < 86400:
        return "%d hour%s ago" % (d // 3600, "" if d // 3600 == 1 else "s")
    return "%d day%s ago" % (d // 86400, "" if d // 86400 == 1 else "s")


def when(t):
    lt = time.localtime(t)
    if time.strftime("%Y%m%d", lt) == time.strftime("%Y%m%d"):
        return time.strftime("today at %H:%M", lt)
    return time.strftime("on %-d %b at %H:%M", lt)


def host_of(addr):
    """what the person typed -> the host the pages name (example.org for name@example.org)"""
    a = (addr or "").strip()
    for p in ("https://", "http://"):
        if a.lower().startswith(p):
            a = a[len(p):]
    a = a.split("/")[0]
    return a.rsplit("@", 1)[-1] if "@" in a else a


def kinds_note(kinds):
    w = [KIND_WORD.get(k, k) for k in ("event", "todo", "journal", "contact") if k in kinds]
    return " and ".join(w) if len(w) < 3 else ", ".join(w[:-1]) + " and " + w[-1]


ONE = {"event": "event", "todo": "to-do", "journal": "note", "contact": "contact"}


def in_it(n, kinds):
    """what a file holds: 124 events, 1 contact, 12 entries: events and to-dos"""
    if len(kinds) == 1 and kinds[0] in ONE:
        return "%d %s" % (n, ONE[kinds[0]] if n == 1 else KIND_WORD[kinds[0]])
    return "%d entr%s" % (n, "y" if n == 1 else "ies") + (": " + kinds_note(kinds) if kinds else "")


def group_fp(fp):
    """a SHA-256 fingerprint (AB:CD:…) -> four lines of 8 bytes, two groups of 4"""
    h = "".join(ch for ch in (fp or "").upper() if ch in "0123456789ABCDEF")
    by = [h[i:i + 2] for i in range(0, len(h), 2)]
    lines = []
    for i in range(0, len(by), 8):
        row = by[i:i + 8]
        lines.append(" ".join(row[:4]) + ("  " + " ".join(row[4:]) if len(row) > 4 else ""))
    return "\n".join(lines)


def qr_matrix(text):
    """the modules of a QR code for text (py3-qrcode), or None without it"""
    try:
        import qrcode
    except ImportError:
        return None
    q = qrcode.QRCode(error_correction=qrcode.constants.ERROR_CORRECT_M, border=0)
    q.add_data(text)
    q.make(fit=True)
    return q.get_matrix()


# -- an item's text (the versions page): iCalendar and vCard, as text -----------------------

def _unfold(text):
    out = []
    for ln in (text or "").replace("\r\n", "\n").split("\n"):
        if ln[:1] in (" ", "\t") and out:
            out[-1] += ln[1:]
        else:
            out.append(ln)
    return out


def _unescape(v):
    return v.replace("\\n", "\n").replace("\\N", "\n").replace("\\,", ",").replace("\\;", ";").replace("\\\\", "\\")


def _dt(v):
    v = v.strip()
    try:
        if len(v) == 8:
            return time.strftime("%a %-d %b %Y", time.strptime(v, "%Y%m%d"))
        t = time.strptime(v[:15], "%Y%m%dT%H%M%S")
        return time.strftime("%a %-d %b %Y · %H:%M", t) + (" UTC" if v.endswith("Z") else "")
    except ValueError:
        return v


def item_text(text):
    """an entry's lines as text [(line, bold)] and its time (LAST-MODIFIED, DTSTAMP or REV), or 0"""
    props = {}
    inside = None
    for ln in _unfold(text):
        u = ln.upper()
        if u.startswith("BEGIN:") and u[6:] in ("VEVENT", "VTODO", "VJOURNAL", "VCARD") and inside is None:
            inside = u[6:]
            continue
        if u.startswith("END:") and u[4:] == inside:
            break
        if inside is None or ":" not in ln:
            continue
        k, v = ln.split(":", 1)
        props.setdefault(k.split(";")[0].upper(), _unescape(v))
    lines = []
    head = props.get("SUMMARY") or props.get("FN") or "(no title)"
    lines.append((head, True))
    if "DTSTART" in props:
        end = props.get("DTEND", "")
        same = end[:8] == props["DTSTART"][:8] and len(end) > 8
        lines.append((_dt(props["DTSTART"]) + ((" – " + end[9:11] + ":" + end[11:13]) if same else (" – " + _dt(end)) if end else ""), False))
    if "DUE" in props:
        lines.append(("Due " + _dt(props["DUE"]), False))
    for k, lbl in (("LOCATION", "Place"), ("ORG", "Organisation"), ("EMAIL", "Email"), ("TEL", "Phone"),
                   ("DESCRIPTION", "Notes"), ("NOTE", "Notes")):
        if props.get(k):
            lines.append(("%s: %s" % (lbl, props[k]), False))
    t = 0
    for k in ("LAST-MODIFIED", "DTSTAMP", "REV"):
        if props.get(k):
            try:
                t = int(time.mktime(time.strptime(props[k][:15], "%Y%m%dT%H%M%S")) - time.timezone)
                break
            except ValueError:
                pass
    return lines, t


# -- the account service: Real (D-Bus) and Demo (the stand-in) -------------------------------

class Real:
    """org.glassine.Pim1 on the session bus. Calls are asynchronous: done(value, Err|None) on
    the main loop. on_signal(name, args) for the list's, the statuses' and the store's
    signals and the service coming and going"""

    def __init__(self):
        self.conn = None
        self.on_signal = None
        self.subs = []
        self.watch_id = 0
        self.pending = 0

    def _bus(self):
        if self.conn is None:
            self.conn = Gio.bus_get_sync(Gio.BusType.SESSION, None)
        return self.conn

    def call(self, iface, method, sig, args, done, path=PATH):
        try:
            conn = self._bus()
        except GLib.Error:
            GLib.idle_add(lambda: (done(None, Err("missing", MISSING)), False)[1])
            return
        params = GLib.Variant("(" + sig + ")", tuple(args)) if sig else None
        self.pending += 1

        def back(c, res):
            self.pending -= 1
            try:
                out = c.call_finish(res).unpack()
            except GLib.Error as e:
                done(None, err_of(e, method))
                return
            done(out[0] if len(out) == 1 else (out if out else None), None)
        conn.call(BUS, path, iface, method, params, None, Gio.DBusCallFlags.NONE, 120000, None, back)

    def watch(self, on_signal):
        self.on_signal = on_signal
        try:
            conn = self._bus()
        except GLib.Error:
            return False
        for iface, name in ((ACC, "AccountsChanged"), (ACC, "StatusChanged"), (STORE, "CollectionsChanged"),
                            (STORE, "DefaultsChanged")):
            self.subs.append(conn.signal_subscribe(BUS, iface, name, PATH, None, Gio.DBusSignalFlags.NONE,
                                                   lambda c, s, p, i, n, a: self.on_signal and self.on_signal(n, a.unpack())))
        self.watch_id = Gio.bus_watch_name_on_connection(conn, BUS, Gio.BusNameWatcherFlags.NONE,
                                                         lambda *a: self.on_signal and self.on_signal("appeared", ()),
                                                         lambda *a: self.on_signal and self.on_signal("vanished", ()))
        return True

    def watch_flow(self, path, cb):
        try:
            conn = self._bus()
        except GLib.Error:
            return 0
        return conn.signal_subscribe(BUS, FLOW, "StateChanged", path, None, Gio.DBusSignalFlags.NONE,
                                     lambda c, s, p, i, n, a: cb(a.unpack()[0]))

    def unwatch_flow(self, sid):
        if sid and self.conn:
            self.conn.signal_unsubscribe(sid)

    def has_chooser(self):
        """the session's file chooser (the portal), for Import"""
        try:
            conn = self._bus()
            r = conn.call_sync("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "ListActivatableNames",
                               None, None, Gio.DBusCallFlags.NONE, 2000, None).unpack()[0]
            n = conn.call_sync("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "ListNames",
                               None, None, Gio.DBusCallFlags.NONE, 2000, None).unpack()[0]
        except GLib.Error:
            return False
        return "org.freedesktop.portal.Desktop" in set(r) | set(n)

    def has_browser(self):
        return Gio.AppInfo.get_default_for_uri_scheme("https") is not None

    def choose_file(self, parent, done):
        """the system's file chooser for iCalendar and vCard files -> done(path or None)"""
        from gi.repository import Gtk
        d = Gtk.FileChooserNative.new("Import a file", parent, Gtk.FileChooserAction.OPEN, "Choose", "Cancel")
        f = Gtk.FileFilter()
        f.set_name("Calendar and contacts files")
        for m in ("text/calendar", "text/vcard", "text/x-vcard", "text/directory"):
            f.add_mime_type(m)
        for p in ("*.ics", "*.ICS", "*.vcf", "*.VCF", "*.ical", "*.vcard"):
            f.add_pattern(p)
        d.add_filter(f)

        def resp(dlg, r):
            path = dlg.get_filename() if r == Gtk.ResponseType.ACCEPT else None
            dlg.destroy()
            done(path)
        d.connect("response", resp)
        self._chooser = d
        d.show()

    def settle(self, timeout=10.0):
        """wait for the calls on their way (--render)"""
        ctx = GLib.MainContext.default()
        end = time.monotonic() + timeout
        while (self.pending or ctx.pending()) and time.monotonic() < end:
            ctx.iteration(False) if ctx.pending() else time.sleep(0.01)


def _status(state, words, action, **kw):
    s = dict(state=state, words=words, action=action, waiting=0, refused=0, conflicts=0, last_sync=0, notes=[])
    s.update(kw)
    return s


class Demo:
    """the stand-in account service: the boards' sample data, the connection flow's states
    worked out from what is typed, kept in memory. Steps that wait (finding, adding, the
    browser) stop until advance() (the tests), or a moment later when auto is on (the
    interactive --demo). The same calls and answers as Real"""

    def __init__(self):
        self.on_signal = None
        self.auto = False
        self.browser = os.environ.get("GLASSINE_DEMO_BROWSER") != "none"
        self.calls = []                         # (method, args): what Settings asked
        self.secrets = {}                       # account id -> its secret
        self.flows = {}
        self.n = 0
        self.missing = set()                    # methods this stand-in lacks (the tests)
        self.down = False                       # no service at all
        now = time.time()
        self.colls = [dict(href="/me/calendar/", type="calendar", name="Calendar", kinds=["event", "todo", "journal"],
                           read_only=False, account="", on_this_device=True, count=182),
                      dict(href="/me/contacts/", type="addressbook", name="Contacts", kinds=["contact"], read_only=False,
                           account="", on_this_device=True, count=48)]
        self.defaults = {"event": "/me/calendar/", "todo": "/me/calendar/", "journal": "/me/calendar/", "contact": "/me/contacts/"}
        self.accounts = {}
        self.order = []
        self.versions, self.refused, self.waiting = {}, {}, {}
        self._add("nc", "nextcloud", "reader@cloud.example.org", "https://cloud.example.org/remote.php/dav/", "cloud.example.org",
                  "reader", _status("synced", "Synced 5 minutes ago", "sync-now", last_sync=now - 300), main=True)
        self._add("club", "other", "club@example.org", "https://dav.example.org/", "dav.example.org", "club",
                  _status("sign-in", "Sign in again", "sign-in", waiting=2, last_sync=now - 86400))

    # the sample accounts
    def _add(self, aid, kind, name, server, host, user, status, main=False, cols=None):
        rc = cols or [dict(remote="/%s/personal/" % user, type="calendar", name="Personal", kinds=["event", "todo"], read_only=False),
                      dict(remote="/%s/work/" % user, type="calendar", name="Work", kinds=["event"], read_only=False),
                      dict(remote="/%s/birthdays/" % user, type="calendar", name="Contact birthdays", kinds=["event"], read_only=True),
                      dict(remote="/%s/contacts/" % user, type="addressbook", name="Contacts", kinds=["contact"], read_only=False),
                      dict(remote="/%s/recent/" % user, type="addressbook", name="Recently contacted", kinds=["contact"], read_only=True)]
        counts = {"Personal": 120, "Work": 42, "Contacts": 48}
        links = []
        for i, c in enumerate(rc):
            href = "/me/%s-%s-%d/" % (aid, c["name"].lower().replace(" ", "-"), i)
            links.append((c["remote"], href))
            self.colls.append(dict(href=href, type=c["type"], name=c["name"], kinds=list(c["kinds"]), read_only=c["read_only"],
                                   account=aid, on_this_device=False, count=counts.get(c["name"], 0) if main else 3))
        self.accounts[aid] = dict(id=aid, kind=kind, name=name, server=server, host=host, user=user, paused=False,
                                  links=links, remote=rc, status=status)
        self.order.append(aid)
        self.secrets[aid] = "demo-secret"
        if main:
            for kd, c in (("event", 0), ("todo", 0), ("contact", 3)):
                self.defaults[kd] = links[c][1]

    def every(self):
        """an account in every status (the boards' "every")"""
        now = time.time()
        for aid in list(self.order):
            if aid != "nc":
                self._drop(aid)
        S = [("school", "nextcloud", "school@cloud.example.net", "cloud.example.net",
              _status("syncing", "Syncing… 120 of 900", "", progress_done=120, progress_total=900)),
             ("work", "other", "Work", "dav.example.com", _status("waiting", "Offline: 3 changes waiting", "", waiting=3, last_sync=now - 7200)),
             ("family", "other", "Family", "family.example.net", _status("paused", "Paused", "resume", waiting=1, last_sync=now - 3600)),
             ("club", "other", "club@example.org", "dav.example.org", _status("sign-in", "Sign in again", "sign-in", waiting=2, last_sync=now - 86400)),
             ("archive", "other", "archive@files.example.org", "files.example.org",
              _status("unreachable", "Can't reach files.example.org. Trying again later.", "sync-now", last_sync=now - 9000)),
             ("home", "other", "Home server", "home.example.org", _status("certificate", "The server's certificate changed", "trust", last_sync=now - 3 * 86400)),
             ("choir", "other", "choir@groups.example.org", "groups.example.org",
              _status("not-kept", "2 entries weren't accepted: too large", "show-refused", refused=2, last_sync=now - 600)),
             ("team", "nextcloud", "team@cloud.example.com", "cloud.example.com",
              _status("conflict", "1 entry was changed in two places", "show-versions", conflicts=1, last_sync=now - 120))]
        for aid, kind, name, host, st in S:
            self._add(aid, kind, name, "https://%s/" % host, host, name.split("@")[0].lower(), st)
        self.refused["choir"] = [dict(title="Choir rehearsal plan", uid="r1", reason="too-large", words="too large",
                                      collection="/me/choir-personal-0/", collection_name="Personal"),
                                 dict(title="Concert poster", uid="r2", reason="too-large", words="too large",
                                      collection="/me/choir-personal-0/", collection_name="Personal")]
        self.versions["team"] = [dict(id="v1", uid="call-1", collection="/me/team-personal-0/", side="device", saved=int(now - 3000),
                                      title="team call", reason="changed in two places", text=DEMO_HERE)]
        self.waiting["work"] = [dict(collection="/me/work-personal-0/", item="/me/work-personal-0/a.ics", time=int(now - 7300 + i * 60))
                                for i in range(3)]

    def one(self, state):
        """only the main account, in one status (the boards' settings.account states)"""
        now = time.time()
        for aid in list(self.order):
            if aid != "nc":
                self._drop(aid)
        host = "cloud.example.org"
        T = {"synced": _status("synced", "Synced 5 minutes ago", "sync-now", last_sync=now - 300),
             "first0": _status("syncing", "Syncing… 0 of 230", "", progress_done=0, progress_total=230),
             "first": _status("syncing", "Syncing… 120 of 900", "", progress_done=120, progress_total=900),
             "syncing": _status("syncing", "Syncing…", "", last_sync=now - 900),
             "waiting": _status("waiting", "Offline: 3 changes waiting", "", waiting=3, last_sync=now - 7200),
             "paused": _status("paused", "Paused", "resume", waiting=1, last_sync=now - 3600),
             "signin": _status("sign-in", "Sign in again", "sign-in", waiting=2, last_sync=now - 86400),
             "unreach": _status("unreachable", "Can't reach %s. Trying again later." % host, "sync-now", last_sync=now - 9000),
             "cert": _status("certificate", "The server's certificate changed", "trust", last_sync=now - 3 * 86400),
             "notkept": _status("not-kept", "2 entries weren't accepted: too large", "show-refused", refused=2, last_sync=now - 600),
             "two": _status("conflict", "1 entry was changed in two places", "show-versions", conflicts=1, last_sync=now - 120),
             "appdata": _status("synced", "Synced 5 minutes ago", "sync-now", last_sync=now - 300,
                                notes=["This server doesn't keep app data, such as handwriting, so other devices syncing with it won't get it."])}
        a = self.accounts["nc"]
        a["status"] = T.get(state, T["synced"])
        a["paused"] = state == "paused"
        if state == "notkept":
            self.refused["nc"] = [dict(title="Holiday photos", uid="r1", reason="too-large", words="too large",
                                       collection=a["links"][0][1], collection_name="Personal"),
                                  dict(title="Scanned letter", uid="r2", reason="too-large", words="too large",
                                       collection=a["links"][0][1], collection_name="Personal")]
        if state == "two":
            self.versions["nc"] = [dict(id="v1", uid="call-1", collection=a["links"][0][1], side="device", saved=int(now - 3000),
                                        title="team call", reason="changed in two places", text=DEMO_HERE)]
        if state in ("waiting", "paused", "signin"):
            self.waiting["nc"] = [dict(collection=a["links"][0][1], item=a["links"][0][1] + "x%d.ics" % i, time=int(now - 7300 + i * 600))
                                  for i in range(a["status"]["waiting"])]

    def _drop(self, aid, keep=False):
        a = self.accounts.pop(aid)
        self.order.remove(aid)
        self.secrets.pop(aid, None)
        hrefs = [h for _, h in a["links"]]
        if keep:
            for c in self.colls:
                if c["href"] in hrefs:
                    c["account"] = ""
        else:
            self.colls = [c for c in self.colls if c["href"] not in hrefs]
        for kd, h in list(self.defaults.items()):
            if h in hrefs and not keep:
                self.defaults[kd] = "/me/contacts/" if kd == "contact" else "/me/calendar/"

    def _desc(self, aid):
        a = self.accounts[aid]
        linked = {r for r, _ in a["links"]}
        return dict(id=aid, kind=a["kind"], name=a["name"], server=a["server"], host=a["host"], user=a["user"], paused=a["paused"],
                    collections=[h for _, h in a["links"]],
                    remote_collections=[dict(c, linked=c["remote"] in linked) for c in a["remote"]], status=dict(a["status"]))

    def emit(self, name, *args):
        if self.on_signal:
            self.on_signal(name, args)

    # the calls (as Real: done(value, err))
    def call(self, iface, method, sig, args, done, path=PATH):
        self.calls.append((method, tuple(args)))
        if self.down:
            done(None, Err("missing", MISSING))
            return
        if method in self.missing:
            done(None, Err("method", "The calendar and contacts service on this system can’t do this (it has no %s)." % method))
            return
        try:
            fn = getattr(self, "_" + method) if path == PATH else getattr(self.flows[path], method)
        except (AttributeError, KeyError):
            done(None, Err("method", "The calendar and contacts service on this system can’t do this (it has no %s)." % method))
            return
        try:
            r = fn(*args)
        except DemoError as e:
            done(None, Err(e.kind, e.words))
            return
        done(r, None)

    def _ListAccounts(self):
        return [self._desc(a) for a in self.order]

    def _GetAccount(self, aid):
        if aid not in self.accounts:
            raise DemoError("notfound", "There's no such account.")
        return self._desc(aid)

    def _ListCollections(self):
        return [dict(c) for c in self.colls]

    def _GetDefaults(self):
        return dict(self.defaults)

    def _StartFlow(self, kind):
        self.n += 1
        f = DemoFlow(self, "%s/Flow/%d" % (PATH, self.n), kind)
        self.flows[f.path] = f
        return f.path

    def _Reconnect(self, aid):
        a = self.accounts[aid]
        self.n += 1
        f = DemoFlow(self, "%s/Flow/%d" % (PATH, self.n), a["kind"], reconnect=aid)
        self.flows[f.path] = f
        return f.path

    def _Rename(self, aid, name):
        if not name.strip():
            raise DemoError("invalid", "The name can't be empty.")
        self.accounts[aid]["name"] = name.strip()
        self.emit("AccountsChanged")

    def _set_status(self, aid, st):
        self.accounts[aid]["status"] = st
        self.emit("StatusChanged", aid, dict(st))

    def _SetPaused(self, aid, paused):
        a = self.accounts[aid]
        a["paused"] = paused
        self.emit("AccountsChanged")
        self._set_status(aid, _status("paused", "Paused", "resume") if paused else _status("syncing", "Syncing…", "", last_sync=time.time() - 600))

    def _SyncNow(self, aid):
        self._set_status(aid, _status("syncing", "Syncing…", "", last_sync=self.accounts[aid]["status"].get("last_sync", 0)))

    def _SetDefault(self, kind, href):
        c = next((c for c in self.colls if c["href"] == href), None)
        if c is None or kind not in c["kinds"]:
            raise DemoError("invalid", "That collection doesn't take this kind of entry.")
        self.defaults[kind] = href
        self.emit("DefaultsChanged", dict(self.defaults))

    def _SetCollectionEnabled(self, aid, remote, on, keep):
        a = self.accounts[aid]
        link = next((h for r, h in a["links"] if r == remote), None)
        if on and not link:
            c = next(c for c in a["remote"] if c["remote"] == remote)
            href = "/me/%s-%s-new/" % (aid, c["name"].lower().replace(" ", "-"))
            a["links"].append((remote, href))
            self.colls.append(dict(href=href, type=c["type"], name=c["name"], kinds=list(c["kinds"]), read_only=c["read_only"],
                                   account=aid, on_this_device=False, count=0))
        elif not on and link:
            a["links"] = [(r, h) for r, h in a["links"] if r != remote]
            if keep:
                for c in self.colls:
                    if c["href"] == link:
                        c["account"] = ""
            else:
                self.colls = [c for c in self.colls if c["href"] != link]
                for kd, h in list(self.defaults.items()):
                    if h == link:
                        self.defaults[kd] = "/me/contacts/" if kd == "contact" else "/me/calendar/"
        self.emit("CollectionsChanged")
        self.emit("AccountsChanged")

    def _GetRemovalInfo(self, aid):
        a = self.accounts[aid]
        return {"waiting": a["status"].get("waiting", 0), "collections": len(a["links"])}

    def _Remove(self, aid, keep):
        self._drop(aid, keep)
        self.emit("AccountsChanged")
        self.emit("CollectionsChanged")
        self.emit("DefaultsChanged", dict(self.defaults))

    def _ListReplaced(self, aid):
        return [dict(v) for v in self.versions.get(aid, [])]

    def _RestoreReplaced(self, aid, vid):
        vs = self.versions.get(aid, [])
        v = next((v for v in vs if v["id"] == vid), None)
        if v is None:
            raise DemoError("notfound", "That version isn't kept any more.")
        vs.remove(v)
        vs.append(dict(v, id=vid + "r", side="server" if v["side"] == "device" else "device", text=DEMO_SERVER,
                       title="team call, room 3", saved=int(time.time())))

    def _ListRefused(self, aid):
        return [dict(r) for r in self.refused.get(aid, [])]

    def _ListWaiting(self, aid):
        return [dict(w) for w in self.waiting.get(aid, [])]

    def _InspectImport(self, path):
        if "bad" in os.path.basename(path):
            raise DemoError("invalid", "The file isn't an iCalendar or vCard file (not UTF-8 text).")
        if path.endswith(".vcf"):
            return {"kinds": ["contact"], "count": 31}
        return {"kinds": ["event"], "count": 124}

    def _Import(self, path, href):
        return (120, 4)

    def watch(self, on_signal):
        self.on_signal = on_signal
        return True

    def watch_flow(self, path, cb):
        f = self.flows.get(path)
        if f:
            f.cbs.append(cb)
        return path

    def unwatch_flow(self, sid):
        f = self.flows.get(sid)
        if f:
            f.cbs.clear()

    def has_chooser(self):
        return True

    def has_browser(self):
        return self.browser

    def choose_file(self, parent, done):
        done(self.next_file)

    next_file = "/tmp/demo/holidays-2027.ics"

    def settle(self, timeout=0):
        pass

    # the tests: the waits end
    def advance(self):
        for f in list(self.flows.values()):
            f.advance()

    def grant(self):
        for f in self.flows.values():
            if f.state == "browser":
                f.granted()


DEMO_HERE = ("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:call-1\r\nDTSTAMP:20261130T091200Z\r\n"
             "LAST-MODIFIED:20261130T091200Z\r\nDTSTART:20261130T100000\r\nDTEND:20261130T103000\r\nSUMMARY:team call\r\n"
             "DESCRIPTION:bring the slides\r\nX-GLASSINE-INK:QUJD\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n")
DEMO_SERVER = DEMO_HERE.replace("team call", "team call\\, room 3").replace("T100000", "T110000").replace("T103000", "T113000")


class DemoError(Exception):
    def __init__(self, kind, words):
        super().__init__(words)
        self.kind, self.words = kind, words


class DemoFlow:
    """the connection flow worked out from the address: cloud.example.org (Nextcloud) signs
    in in the browser; example.net names another host (dav.example.net); self.example.org
    has a certificate nobody trusts; nothing.example.org has no server; http:// is refused;
    the password "wrong" is refused; another address signs in with a password"""

    def __init__(self, svc, path, kind, reconnect=None):
        self.svc, self.path, self.kind, self.reconnect = svc, path, kind, reconnect
        self.state, self.words, self.address, self.user = "address", "", "", ""
        self.host = None
        self.hist = []
        self.cbs = []
        self.pw = None
        self.wait = None                     # what advance() does
        self.accepted = set()
        self.trusted = False
        self.found = None
        self.remote = []
        self.chosen, self.defs = [], {}
        self.extra = {}
        if reconnect:
            a = svc.accounts[reconnect]
            self.address, self.user, self.host = a["host"], a["user"], a["host"]
            self.accepted = {a["host"]}
            self._go("finding")
            self._then(self._probe)

    def _go(self, state, words="", **extra):
        inputs = ("address", "confirm-host", "certificate", "browser", "password", "choose", "leaves")
        if self.state in inputs and state != self.state and state not in ("done", "exists", "cancelled", "failed", "timed-out", "finding", "adding"):
            self.hist.append(self.state)
        self.state, self.words, self.extra = state, words, extra
        st = self.GetState()
        for cb in list(self.cbs):
            cb(st)

    def _then(self, fn):
        self.wait = fn
        if self.svc.auto:
            GLib.timeout_add(700, lambda: (self.advance(), False)[1])

    def advance(self):
        fn, self.wait = self.wait, None
        if fn:
            fn()

    def GetState(self):
        s = dict(state=self.state, kind=self.kind, words=self.words, address=self.address, user=self.user,
                 can_back=bool(self.hist) and self.state not in ("done", "exists", "cancelled", "failed", "timed-out", "finding", "adding"))
        if self.reconnect:
            s["reconnect"] = self.reconnect
        s.update(self.extra)
        if self.state in ("choose", "leaves"):
            on = {c["remote"] for c in self.chosen}
            s["collections"] = [dict(c, on=c["remote"] in on) for c in self.remote]
            s["defaults"] = dict(self.defs)
        if self.state == "leaves":
            s["host"], s["copy_count"] = self.found, 230
        return s

    def _need(self, *states):
        if self.state not in states:
            raise DemoError("wrongstate", "The flow isn't at that step.")

    def SubmitAddress(self, address):
        self._need("address", "failed")
        self.address = address
        if address.strip().lower().startswith("http://"):
            self._go("address", "This address isn't encrypted (http). Only https addresses can be used.")
            return None
        self.host = host_of(address)
        if not self.host or "." not in self.host:
            self._go("address", "That isn't an address. Type the server's address, such as example.org.")
            return None
        self.accepted = {self.host}
        self.hist = ["address"]
        self._go("finding")
        self._then(self._probe)
        return None

    def _probe(self):
        h = self.host
        if h.startswith("nothing."):
            self.hist = []
            self._go("address", "No calendar or contacts service was found at this address. Type the service's full address.")
        elif h == "example.net" and "dav.example.net" not in self.accepted:
            self._go("confirm-host", "The service for this address is at dav.example.net. Go on with it?", host="dav.example.net")
        elif h.startswith("self.") and not self.trusted:
            self._go("certificate", "The system doesn't trust the certificate of %s. Trust this one certificate for this "
                                    "account only if its fingerprint is the one the server's owner gave you." % h,
                     host=h, fingerprint=":".join("3F9A1C07B244E85D700CA9136EF128D4953B0A7CE641BF2218D7639E05AA4FC0"[i:i + 2]
                                                  for i in range(0, 64, 2)))
        elif self.kind == "nextcloud":
            self.login = "https://%s/login/v2/flow/%s" % (h, "k7Q2mXr9Lp4T" * 10)
            self._go("browser", "Sign in in the web browser. This waits for the server to answer.", login_url=self.login)
        else:
            self._go("password", "An app password is better than your main password, where your provider offers one.")

    def AcceptHost(self):
        self._need("confirm-host")
        self.accepted.add(self.extra.get("host"))
        self.host = self.extra.get("host")
        self._go("finding")
        self._then(self._probe)

    def TrustCertificate(self):
        self._need("certificate")
        self.trusted = True
        self._go("finding")
        self._then(self._signed_in if self.pw else self._probe)

    def SubmitPassword(self, user, pw):
        self._need("password")
        if not user.strip() or not pw:
            self._go("password", "Type the user name and the password.")
            return None
        self.user, self.pw = user.strip(), pw
        self.svc.flow_secret = pw
        self._go("finding")
        self._then(self._signed_in)
        return None

    def granted(self):
        self.user, self.pw = "reader", "app-password"
        self.svc.flow_secret = self.pw
        self._go("finding")
        self._then(self._signed_in)

    def timeout(self):
        self._end("timed-out", "Nobody signed in within 20 minutes.")

    def _signed_in(self):
        if self.pw == "wrong":
            self.pw = None
            self.svc.flow_secret = None
            self._go("password", "The server refused the sign-in. Check the user name and the password.")
            return
        if self.reconnect:
            a = self.svc.accounts[self.reconnect]
            self.svc.secrets[self.reconnect] = self.pw
            self.pw = None
            self.svc.flow_secret = None
            self.svc._set_status(self.reconnect, _status("syncing", "Syncing…", "", last_sync=a["status"].get("last_sync", 0)))
            self._end("done", account=self.reconnect)
            return
        for aid, a in self.svc.accounts.items():
            if a["host"] == self.host and a["user"] == self.user:
                self._end("exists", "This account is already there.", account=aid)
                return
        self.found = self.host
        u = self.user
        self.remote = [dict(remote="/%s/personal/" % u, type="calendar", name="Personal", kinds=["event", "todo"], read_only=False, color=""),
                       dict(remote="/%s/work/" % u, type="calendar", name="Work", kinds=["event"], read_only=False, color=""),
                       dict(remote="/%s/birthdays/" % u, type="calendar", name="Contact birthdays", kinds=["event"], read_only=True, color=""),
                       dict(remote="/%s/contacts/" % u, type="addressbook", name="Contacts", kinds=["contact"], read_only=False, color=""),
                       dict(remote="/%s/recent/" % u, type="addressbook", name="Recently contacted", kinds=["contact"], read_only=True, color="")]
        self.chosen = list(self.remote)
        self.defs = {"event": "/%s/personal/" % u, "todo": "/%s/personal/" % u, "contact": "/%s/contacts/" % u}
        self._go("choose")

    def Choose(self, on, defaults):
        self._need("choose")
        by = {c["remote"]: c for c in self.remote}
        chosen = [by[h] for h in on if h in by]
        if not chosen:
            raise DemoError("invalid", "Turn on at least one calendar or address book.")
        for kd, h in defaults.items():
            c = by.get(h)
            if c is None or c not in chosen or kd not in c["kinds"] or c["read_only"]:
                raise DemoError("invalid", "That collection doesn't take new %s." % KIND_WORD.get(kd, kd))
        self.chosen, self.defs = chosen, dict(defaults)
        self._go("leaves")

    def Confirm(self, copy):
        self._need("leaves")
        self.copy = copy
        self._go("adding")
        self._then(self._added)

    def _added(self):
        svc = self.svc
        aid = "acct%d" % (len(svc.accounts) + 1)
        while aid in svc.accounts:
            aid += "x"
        svc._add(aid, self.kind, "%s@%s" % (self.user, self.host), "https://%s/" % self.host, self.host, self.user,
                 _status("syncing", "Syncing… 0 of 230", "", progress_done=0, progress_total=230), cols=self.chosen)
        svc.secrets[aid] = self.pw
        svc.flow_secret = None
        for kd, h in self.defs.items():
            for r, local in svc.accounts[aid]["links"]:
                if r == h:
                    svc.defaults[kd] = local
        self.pw = None
        svc.emit("AccountsChanged")
        svc.emit("CollectionsChanged")
        self._end("done", account=aid)

    def Back(self):
        if self.state in ("done", "exists", "cancelled", "timed-out", "adding"):
            raise DemoError("wrongstate", "The flow can't go back from here.")
        self.wait = None
        prev = self.hist.pop() if self.hist else "address"
        if prev in ("confirm-host", "certificate", "browser") or self.state == "failed":
            prev, self.hist = "address", []
        if prev in ("address", "password"):
            self.pw = None
            self.svc.flow_secret = None
        self.state = None
        self._go(prev)

    def Cancel(self):
        if self.state in ("done", "exists", "cancelled", "failed", "timed-out"):
            return None
        if self.state == "adding":
            raise DemoError("wrongstate", "The account is being added.")
        self._end("cancelled")

    def _end(self, state, words="", **extra):
        self.wait = None
        self.pw = None
        self.svc.flow_secret = None
        self._go(state, words, **extra)


# -- the pages' blocks -----------------------------------------------------------------------

def _pill_w(c, label, primary=False):
    return c.m(label, c.t["btnFont"], weight=600 if primary else None)[0] + 48


def _pill(c, x, y, w, h, label, primary=False, dis=False, fn=None):
    t = c.t
    prim = primary and not dis
    bg, sh = (t["pwrBg"], t["pwrSh"]) if prim else (t["btnBg"], t["btnSh"])
    fg = OFF if dis else t["pwrFg"] if prim else t["ink"]
    P.box(c.cr, x, y, w, h, "999px", bg, sh)
    wt = 600 if prim else None
    lw, lh = c.m(label, t["btnFont"], weight=wt, maxw=w - 48)
    c.txt(label, t["btnFont"], x + (w - lw) / 2, y + (h - lh) / 2, fg, weight=wt, maxw=w - 48)
    if fn and not dis:
        c.hit(x, y, w, h, fn)


class Acts(Block):
    """the page's buttons: pills right-aligned, the primary one last (filled), wrapping
    into more rows when they don't fit. acts [(label, fn, primary, disabled)]"""
    KIND = "acts"

    def __init__(self, acts, pad=(16, 14)):
        self.acts, self.pad = [a for a in acts if a], pad
        self.label = " · ".join(a[0] for a in self.acts)

    def _rows(self, c, w):
        rows, cur, used = [], [], 0
        for a in self.acts:
            pw = min(w, _pill_w(c, a[0], a[2]))
            if cur and used + 12 + pw > w:
                rows.append(cur)
                cur, used = [], 0
            cur.append((a, pw))
            used += (12 if len(cur) > 1 else 0) + pw
        if cur:
            rows.append(cur)
        return rows

    def height(self, c, w):
        ph = gh(48, c.t["btnFont"])
        n = len(self._rows(c, w))
        return self.pad[0] + n * ph + (n - 1) * 12 + self.pad[1] if n else 0

    def draw(self, c, x, y, w):
        ph = gh(48, c.t["btnFont"])
        yy = y + self.pad[0]
        for row in self._rows(c, w):
            rx = x + w - sum(pw for _, pw in row) - 12 * (len(row) - 1)
            for (label, fn, prim, dis), pw in row:
                _pill(c, rx, yy, pw, ph, label, prim, dis, fn)
                rx += pw + 12
            yy += ph + 12

    def summ(self):
        return None


class Field(Block):
    """a typed field: its label, the tray with the value (a password as dots unless shown,
    the keyboard's pending text underlined), the caret when it has the focus, the example
    while empty, an error under it. A tap gives it the focus (and the keyboard)"""
    KIND = "field"

    def __init__(self, name, label, val, ph, focus, on, secret=False, shown=False, err="", preedit=""):
        self.name, self.label, self.val, self.ph, self.focus = name, label, val or "", ph or "", focus
        self.on, self.secret, self.shown, self.err, self.preedit = on, secret, shown, err or "", preedit or ""
        self.rect = None

    def _shown(self):
        return "•" * len(self.val) if self.secret and not self.shown else self.val

    def _eh(self, c, w):
        return c.m(self.err, c.t["dateFont"], maxw=w - 32, wrap=True)[1] if self.err else 0

    def height(self, c, w):
        t = c.t
        lh = c.m(self.label, t["rowFont"])[1]
        return 12 + lh + 8 + gh(52, t["fieldFont"]) + 12 + (8 + max(22, self._eh(c, w)) if self.err else 0) + 2

    def draw(self, c, x, y, w):
        t = c.t
        lh = c.txt(self.label, t["rowFont"], x, y + 12, maxw=w)[1]
        fy = y + 12 + lh + 8
        fh = gh(52, t["fieldFont"])
        bw = "2.5px" if self.focus or self.err else "1.5px"
        P.box(c.cr, x, fy, w, fh, t["trayR"], t["paper"], "inset 0 0 0 %s %s" % (bw, t["ink"]))
        self.rect = (x, fy, w, fh)
        tx, tw = x + 14, w - 28
        s = self._shown()
        if s or self.preedit:
            vw, vh = c.m(s or " ", t["fieldFont"], maxw=tw)
            if s:
                c.txt(s, t["fieldFont"], tx, fy + (fh - vh) / 2, maxw=tw)
            else:
                vw = 0
            if self.preedit:
                pw_, ph_ = c.m(self.preedit, t["fieldFont"], maxw=max(10, tw - vw))
                c.txt(self.preedit, t["fieldFont"], tx + vw, fy + (fh - ph_) / 2, maxw=max(10, tw - vw))
                P.fill(c.cr, tx + vw, fy + (fh + ph_) / 2 - 1, pw_, 1.5, t["ink"])
                vw += pw_
        else:
            vw = 0
            if self.ph:
                ph_ = c.m(self.ph, t["fieldFont"], maxw=tw)[1]
                c.txt(self.ph, t["fieldFont"], tx, fy + (fh - ph_) / 2, t["sub"], maxw=tw)
        if self.focus:
            P.fill(c.cr, min(tx + vw + 1, x + w - 12), fy + (fh - 26) / 2, 2, 26, t["ink"])
        c.hit(x, fy, w, fh, self.on)
        if self.err:
            ey = fy + fh + 12 + 8
            c.icon("error", 22, x + 11, ey + 11)
            c.txt(self.err, t["dateFont"], x + 32, ey + max(0, (22 - c.m("x", t["dateFont"])[1]) / 2), t["ink"], maxw=w - 32, wrap=True)

    def summ(self):
        return self._shown() or None


class Alert(Block):
    """an error that belongs to the page, not to one field (a refused sign-in)"""
    KIND = "alert"

    def __init__(self, text):
        self.label = text

    def height(self, c, w):
        return 4 + max(22, c.m(self.label, c.t["dateFont"], maxw=w - 32, wrap=True)[1]) + 12

    def draw(self, c, x, y, w):
        c.icon("error", 22, x + 11, y + 4 + 11)
        c.txt(self.label, c.t["dateFont"], x + 32, y + 4, c.t["ink"], maxw=w - 32, wrap=True)


class AcctRow(Block):
    """an account on the accounts page: its icon, name and status words (bold when the status
    needs the person), the status's action as a button, the chevron; the button goes under
    the words when the row is narrow. rects: where it was drawn, by account (FR-003)"""
    KIND = "acct"

    def __init__(self, aid, name, words, icon, need, act, act_fn, fn, rects):
        self.aid, self.label, self.sub, self.icon, self.need = aid, name, words, icon, need
        self.act, self.act_fn, self.fn, self.rects = act, act_fn, fn, rects

    def _lay(self, c, w):
        t = c.t
        aw = _pill_w(c, self.act) if self.act else 0
        stack = bool(self.act) and w - 38 - 40 - 14 - aw < 190
        tw = w - 38 - 40 - (aw + 14 if self.act and not stack else 0)
        nh = c.m(self.label, t["rowFont"], maxw=tw)[1]
        sh = c.m(self.sub, t["dateFont"], weight=600 if self.need else None, maxw=tw, wrap=True)[1] if self.sub else 0
        return aw, stack, tw, nh, sh

    def height(self, c, w):
        aw, stack, tw, nh, sh = self._lay(c, w)
        ph = gh(48, c.t["btnFont"])
        body = nh + (5 + sh if self.sub else 0)
        return 26 + (body + 10 + ph if stack else max(body, ph if self.act else 0, 26)) + B._bw(c.t, "sep")

    def draw(self, c, x, y, w):
        t = c.t
        aw, stack, tw, nh, sh = self._lay(c, w)
        h = self.height(c, w)
        ph = gh(48, t["btnFont"])
        body = nh + (5 + sh if self.sub else 0)
        top = y + 12
        mid = top + (body if stack else max(body, ph if self.act else 0, 26)) / 2
        by = top + ((body if stack else max(body, ph if self.act else 0, 26)) - body) / 2
        c.icon(self.icon, 22, x + 12, by + nh / 2 if stack else mid)
        c.txt(self.label, t["rowFont"], x + 38, by, maxw=tw)
        if self.sub:
            c.txt(self.sub, t["dateFont"], x + 38, by + nh + 5, t["ink"] if self.need else t["sub"], weight=600 if self.need else None,
                  maxw=tw, wrap=True)
        c.icon("chevron_right", 26, x + w - 13, mid)
        if self.fn:
            c.hits.insert(0, ((x, y, w, h), self.fn))
        if self.act:
            if stack:
                _pill(c, x + 38, top + body + 10, min(aw, w - 38 - 40), ph, self.act, fn=self.act_fn)
            else:
                _pill(c, x + w - 40 - aw, mid - ph / 2, aw, ph, self.act, fn=self.act_fn)
        P.rule(c.cr, x, y + h, w, t["sep"])
        if self.rects is not None:
            self.rects[self.aid] = ((x - 2, y, w + 4, h + 1), w, h)


class StatusBox(Block):
    """an account's status at the top of its page: a box with the icon, the words (bold),
    what happens next, and the actions the status offers"""
    KIND = "status-box"

    def __init__(self, icon, words, more, acts, rects=None, key=None):
        self.icon, self.label, self.more = icon, words, more
        self.acts = Acts(acts, pad=(12, 0)) if acts else None
        self.rects, self.key = rects, key

    def _lay(self, c, w):
        t = c.t
        tw = w - 32 - 26 - 14
        wh = c.m(self.label, t["rowFont"], weight=600, maxw=tw, wrap=True)[1]
        mh = c.m(self.more, t["dateFont"], maxw=tw, wrap=True)[1] if self.more else 0
        return tw, wh, mh

    def height(self, c, w):
        tw, wh, mh = self._lay(c, w)
        inner = max(26, wh + (5 + mh if self.more else 0)) + (self.acts.height(c, w - 32) if self.acts else 0)
        return 14 + 14 + inner + 14 + 8

    def draw(self, c, x, y, w):
        t = c.t
        tw, wh, mh = self._lay(c, w)
        h = self.height(c, w) - 14 - 8
        P.box(c.cr, x, y + 14, w, h, t["trayR"], None, None, "2px solid " + t["ink"])
        c.icon(self.icon, 26, x + 16 + 13, y + 14 + 14 + 13)
        tx = x + 16 + 26 + 14
        c.txt(self.label, t["rowFont"], tx, y + 28, weight=600, maxw=tw, wrap=True)
        if self.more:
            c.txt(self.more, t["dateFont"], tx, y + 28 + wh + 5, t["sub"], maxw=tw, wrap=True)
        if self.acts:
            self.acts.draw(c, x + 16, y + 28 + max(26, wh + (5 + mh if self.more else 0)), w - 32)
        if self.rects is not None:
            self.rects[self.key] = ((x - 2, y + 12, w + 4, h + 4), w, self.height(c, w))

    def summ(self):
        return self.label


class AskWarn:
    """a sheet's warning: a framed bold line and what follows from it"""

    def __init__(self, title, more):
        self.title, self.more = title, more

    def draw(self, c, x, y, w):
        t = c.t
        tw = w - 32 - 24 - 12
        th = c.m(self.title, t["rowFont"], weight=600, maxw=tw, wrap=True)[1]
        mh = c.m(self.more, t["dateFont"], maxw=tw, wrap=True)[1] if self.more else 0
        h = 12 + th + (4 + mh if self.more else 0) + 12
        P.box(c.cr, x, y, w, h, t["trayR"], None, None, "2px solid " + t["ink"])
        c.icon("warning", 24, x + 16 + 12, y + 12 + 12)
        c.txt(self.title, t["rowFont"], x + 16 + 24 + 12, y + 12, weight=600, maxw=tw, wrap=True)
        if self.more:
            c.txt(self.more, t["dateFont"], x + 16 + 24 + 12, y + 12 + th + 4, t["sub"], maxw=tw, wrap=True)
        return h


class Code(Block):
    """the sign-in link as a code to scan with another device, and as text beside it (under
    it in a narrow page)"""
    KIND = "code"

    def __init__(self, label, link, matrix):
        self.label, self.link, self.m = label, link, matrix

    def _lay(self, c, w):
        qs = min(184, max(140, round(w * 0.36))) if self.m else 0
        col = w < 430 or not self.m
        tw = w if col else w - qs - 16
        th = c.m(self.label, c.t["dateFont"], maxw=tw, wrap=True)[1] + 8 + c.m(self.link, MONO, maxw=tw, wrap=True)[1]
        return qs, col, tw, th

    def height(self, c, w):
        qs, col, tw, th = self._lay(c, w)
        return 14 + (qs + (16 if qs else 0) + th if col else max(qs, th)) + 16

    def draw(self, c, x, y, w):
        t = c.t
        qs, col, tw, th = self._lay(c, w)
        yy = y + 14
        if self.m:
            P.box(c.cr, x, yy, qs, qs, "0", t["paper"], None, "1.5px solid " + t["ink"])
            n = len(self.m)
            sc = c.scale or 1
            cell = max(1, int((qs - 24) * sc // n)) / sc       # whole device pixels a module
            ox, oy = x + (qs - cell * n) / 2, yy + (qs - cell * n) / 2
            c.cr.save()
            c.cr.set_source_rgba(*P.color(t["ink"]))
            for j, row in enumerate(self.m):
                for i, on in enumerate(row):
                    if on:
                        c.cr.rectangle(ox + i * cell, oy + j * cell, cell, cell)
            c.cr.fill()
            c.cr.restore()
        tx, ty = (x, yy + qs + (16 if qs else 0)) if col else (x + qs + 16, yy)
        lh = c.txt(self.label, t["dateFont"], tx, ty, t["sub"], maxw=tw, wrap=True)[1]
        c.txt(self.link, MONO, tx, ty + lh + 8, maxw=tw, wrap=True)


MONO = "400 14.5px/1.45 'IBM Plex Mono',monospace"


class Versions(Block):
    """an entry changed in two places: its title, then each version as text (side by side
    when there is room), the one in use outlined, the other dashed with Use this one"""
    KIND = "versions"

    def __init__(self, title, sides):
        self.label, self.sides = title, sides          # [(head, when, [(text, bold)], btn, fn, in_use)]

    def _side_h(self, c, v, sw):
        t = c.t
        h = 12 + c.m(v[0], t["lblFont"], caps=c.lbl_caps())[1] + 6 + c.m(v[1] or " ", t["dateFont"], maxw=sw, wrap=True)[1]
        for ln, bold in v[2]:
            h += 6 + c.m(ln, t["rowFont"] if bold is not None else t["dateFont"], weight=600 if bold else None, maxw=sw, wrap=True)[1]
        if v[3]:
            h += 12 + gh(48, t["btnFont"])
        return h + 12

    def _lay(self, c, w):
        two = w >= 440 and len(self.sides) == 2
        sw = ((w - 12) / 2 if two else w) - 28
        hs = [self._side_h(c, v, sw) for v in self.sides]
        return two, sw, hs

    def height(self, c, w):
        two, sw, hs = self._lay(c, w)
        th = c.m(self.label, c.t["rowFont"], weight=600, maxw=w)[1]
        return 14 + th + 10 + (max(hs) if two else sum(hs) + 12 * (len(hs) - 1)) + 16

    def draw(self, c, x, y, w):
        t = c.t
        two, sw, hs = self._lay(c, w)
        th = c.txt(self.label, t["rowFont"], x, y + 14, weight=600, maxw=w)[1]
        yy = y + 14 + th + 10
        bh = max(hs) if two else 0
        for k, v in enumerate(self.sides):
            bx = x + (k * ((w - 12) / 2 + 12) if two else 0)
            by = yy if two else yy + sum(hs[:k]) + 12 * k
            bw_ = (w - 12) / 2 if two else w
            hh = bh if two else hs[k]
            P.box(c.cr, bx, by, bw_, hh, t["segR"], None, None, ("2px solid " if v[5] else "1.5px dashed ") + t["ink"])
            tx, ty = bx + 14, by + 12
            ty += c.txt(v[0], t["lblFont"], tx, ty, t["lblCol"], caps=c.lbl_caps(), ls=P.ls_em(t["lblLs"]), maxw=sw)[1] + 6
            ty += c.txt(v[1] or " ", t["dateFont"], tx, ty, t["sub"], maxw=sw, wrap=True)[1]
            for ln, bold in v[2]:
                ty += 6 + c.txt(ln, t["rowFont"] if bold is not None else t["dateFont"], tx, ty + 6,
                                t["ink"] if bold is not None else t["sub"], weight=600 if bold else None, maxw=sw, wrap=True)[1]
            if v[3]:
                pw = min(sw, _pill_w(c, v[3], not v[5]))
                _pill(c, tx, by + hh - 12 - gh(48, t["btnFont"]), pw, gh(48, t["btnFont"]), v[3], primary=not v[5],
                      fn=v[4] if not v[5] else None)


# -- the state the pages keep (ui.acc) -------------------------------------------------------

class State:
    def __init__(self, ui, svc):
        self.ui, self.s = ui, svc
        self.started = False
        self.down = None                    # Err: the service isn't there
        self.loaded = False
        self.accounts, self.colls, self.defaults = [], [], {}
        self.note = None                    # said once on the accounts page
        self.msg = None                     # a call that failed, on the page it was made from
        self.rows = {}                      # account id -> its row's rect as last drawn (FR-003)
        self.last_row = {}                  # account id -> when its line was last redrawn (FR-042)
        self.later = {}
        # adding (the add pages)
        self.kind, self.addr, self.user, self.pw = "nextcloud", "", "", ""
        self.show_pw, self.focus, self.preedit = False, None, ""
        self.flow, self.fs, self.fsub = None, {}, 0
        self.submitted = False              # the password was passed on in this flow
        self.reconnect, self.frm = None, "accounts"
        self.err = None                     # (field, words): under that field (FR-014)
        self.on, self.defs, self.copy = set(), {}, False
        self.link = False                   # Show link
        # an account
        self.sel, self.name = None, None    # the account shown; its name being typed
        self.ask = None                     # the remove or turn-off question: {what, remote, name, count, waiting}
        self.lists = {}                     # (what, id) -> the list the service gave, or Err
        self.imp = {}                       # import: {path, info, to, result, err}
        self.chooser = None
        self.browser = None
        self.flow_cache = {}

    # -- the service
    def ensure(self):
        if self.started:
            return
        self.started = True
        self.chooser = self.s.has_chooser()
        self.s.watch(self.signal)
        self.load()

    def load(self):
        self.s.call(ACC, "ListAccounts", "", (), self._got_accounts)
        self.s.call(STORE, "ListCollections", "", (), self._got_colls)
        self.s.call(STORE, "GetDefaults", "", (), self._got_defaults)

    def _got_accounts(self, v, err):
        if err:
            self.down = err if err.kind in ("missing", "method", "timeout", "refused") else None
            self.msg = None if self.down else err.words
            self.ui.redraw()
            return
        self.down = None
        self.loaded = True
        old = [a["id"] for a in self.accounts]
        self.accounts = list(v)
        new = [a["id"] for a in self.accounts]
        if self.sel and self.ui.page.split("#")[0] in ("account", "acc-versions", "acc-refused", "acc-waiting", "acc-ask") \
                and not self.account(self.sel):
            self.note = "That account was removed."
            self.sel = None
            self.ui.go("accounts")
            return
        if self.added_below(old, new):
            return
        self.ui.redraw()

    def added_below(self, old, new):
        """accounts added after the last row on the accounts page: only from the new row down
        is drawn again (FR-003; what is below it moves down)"""
        if self.ui.page != "accounts" or not old or new[:len(old)] != old or len(new) == len(old) or self.ui.sheet:
            return False
        got, card = self.rows.get(old[-1]), getattr(self.ui, "card", None)
        if not got or not card or any(a not in self.rows for a in old):
            return False
        (x, y, w, h), _, _ = got
        top = y + h - 1
        bottom = card[1] + card[3]
        if bottom - top < 1:
            return False
        self.ui.redraw_rect((x, top, w, bottom - top))
        return True

    def _got_colls(self, v, err):
        if not err:
            here = lambda cs: [(c["type"], c["name"], c.get("count")) for c in cs if c.get("on_this_device")]  # noqa: E731
            same = here(self.colls) == here(v)
            self.colls = list(v)
            if not (same and self.ui.page == "accounts"):     # the accounts page shows only this device's
                self.ui.redraw()

    def _got_defaults(self, v, err):
        if not err:
            self.defaults = dict(v)
            self.ui.redraw()

    def signal(self, name, args):
        if name == "AccountsChanged":
            self.s.call(ACC, "ListAccounts", "", (), self._got_accounts)
        elif name == "StatusChanged":
            aid, st = args
            a = self.account(aid)
            if a is None:
                self.s.call(ACC, "ListAccounts", "", (), self._got_accounts)
                return
            a["status"] = st
            self.status_line(aid)
        elif name == "CollectionsChanged":
            self.s.call(STORE, "ListCollections", "", (), self._got_colls)
            if self.sel:
                self.s.call(ACC, "ListAccounts", "", (), self._got_accounts)
        elif name == "DefaultsChanged":
            self.defaults = dict(args[0])
            self.ui.redraw()
        elif name == "vanished":
            if self.loaded:
                self.down = Err("missing", MISSING)
                self.ui.redraw()
        elif name == "appeared":
            if self.down:
                self.down = None
                self.load()

    def status_line(self, aid):
        """a status changed: redraw only its line (its row, or the status box), during a
        first sync at most once every STATUS_EVERY seconds (FR-003, FR-042)"""
        p = self.ui.page.split("#")[0]
        a = self.account(aid)
        if p == "accounts":
            key, mk = aid, lambda: acct_row(self, a)
        elif p == "account" and self.sel == aid:
            key, mk = ("status", aid), lambda: status_box(self, a)
        else:
            return
        rect = None
        got, c = self.rows.get(key), self.measure()
        if got and c is not None and a is not None and not self.ui.sheet:
            r, w, h = got
            if abs(mk().height(c, w) - h) < 0.01:     # the same height: nothing else on the page moves
                rect = r
        first = a and a["status"].get("progress_total")
        now = time.monotonic()
        wait = self.last_row.get(aid, -1e9) + STATUS_EVERY - now
        if first and wait > 0:
            if aid not in self.later:
                self.later[aid] = GLib.timeout_add(int(wait * 1000) + 1, lambda: (self.later.pop(aid, None), self.status_line(aid), False)[2])
            return
        self.last_row[aid] = now
        if rect:
            self.ui.redraw_rect(rect)
        else:
            self.ui.redraw()

    def measure(self):
        """a context to measure blocks with, in the last draw's theme (the window's own
        context ends with its draw)"""
        c = self.ui.c
        if c is None:
            return None
        import cairo
        m = B.Ctx(cairo.Context(cairo.ImageSurface(cairo.FORMAT_RGB24, 1, 1)), c.t, c.scale)
        for k in ("narrow", "short", "labels"):
            setattr(m, k, getattr(c, k, None))
        return m

    def account(self, aid):
        return next((a for a in self.accounts if a["id"] == aid), None)

    def coll(self, href):
        return next((c for c in self.colls if c["href"] == href), None)

    def call(self, method, sig, args, then=None, iface=ACC, path=PATH):
        """a change: the result's words on the page when it fails"""
        def done(v, err):
            if err:
                self.msg = err.words
                if err.kind == "missing":
                    self.down = err
                self.ui.redraw()
                return
            self.msg = None
            if then:
                then(v)
            self.ui.redraw()
        self.s.call(iface, method, sig, args, done, path=path)

    # -- navigation
    def leaving(self, page):
        """ui.go is about to show page: leaving the add pages by any way but a step of the
        flow ends it (FR-038: nothing is left behind); the field loses the focus"""
        cur = self.ui.page.split("#")[0]
        new = page.split("#")[0]
        if new != cur:
            self.focus = None
            self.preedit = ""
            if cur == "accounts" and new != "accounts":
                self.note = None
            if cur == "account" and self.name is not None:
                self.name = None
        if cur in ADD + ("pick",) and new not in ADD + ("pick",):
            if self.flow:
                self.end_flow(cancel=True)
            self.pw = ""
        if new in PAGES:
            if self.started and new != cur and new in ("accounts", "account"):
                self.s.call(STORE, "ListCollections", "", (), self._got_colls)     # the counts again
            self.ensure()

    def back(self):
        """Back in the header (and Escape): a step of the flow, else the page's parent"""
        if "#" in self.ui.page:                 # a folded section's own page: its page
            self.ui.go(self.ui.page.split("#")[0])
            return
        p = self.ui.page.split("#")[0]
        fs = self.fs or {}
        if p in ("acc-choose", "acc-leaves", "acc-host", "acc-cert", "acc-failed") and self.flow and (fs.get("can_back") or fs.get("state") == "failed"):
            self.msg = None
            self.call("Back", "", (), iface=FLOW, path=self.flow)
            return
        if p == "acc-browser" and self.flow and fs.get("can_back"):
            self.call("Back", "", (), iface=FLOW, path=self.flow)
            return
        if p in ("acc-finding", "acc-browser", "acc-password", "acc-host", "acc-cert", "acc-choose", "acc-leaves", "acc-failed"):
            self.end_flow(cancel=True)
            self.ui.go(self.frm if self.reconnect else "acc-address")
            return
        if p == "acc-address":
            self.end_flow(cancel=True)
            self.ui.go(self.frm if self.reconnect else "acc-kind")
            return
        if p == "acc-ask":
            self.ask = None
            self.ui.go("account")
            return
        self.ui.go(PARENT.get(p, "accounts"))

    # -- adding
    def start_add(self):
        self.kind, self.addr, self.user, self.pw, self.err = "nextcloud", "", "", "", None
        self.reconnect, self.frm, self.show_pw, self.link = None, "accounts", False, False
        self.ui.go("acc-kind")

    def pick_kind(self, kind):
        if kind != self.kind:
            self.addr = self.user = self.pw = ""
        self.kind, self.err = kind, None
        self.ui.go("acc-address")
        self.set_focus("addr")

    def can_go(self):
        if self.err and self.err[0] == "exists":
            return False
        if self.reconnect or self.ui.page.split("#")[0] == "acc-password":
            return bool(self.user.strip() and self.pw)
        if self.kind == "nextcloud":
            return bool(self.addr.strip())
        return bool(self.addr.strip() and self.user.strip() and self.pw)

    def proceed(self):
        """Continue on the address or password page"""
        if not self.can_go():
            return
        self.focus = None
        self.ui.sync_osk()
        st = (self.fs or {}).get("state")
        if self.flow and st == "password" and (self.reconnect or self.fs.get("address") == self.addr.strip()):
            self.submitted = True
            self.err = None
            self.call("SubmitPassword", "ss", (self.user.strip(), self.pw), iface=FLOW, path=self.flow)
            return
        if self.flow and st in ("address", "failed") and not self.reconnect:
            self.err = None
            self.submitted = False
            self.call("SubmitAddress", "s", (self.addr.strip(),), iface=FLOW, path=self.flow)
            return
        if self.reconnect and self.flow and st == "address":
            self.call("SubmitAddress", "s", (self.fs.get("address") or self.addr,), iface=FLOW, path=self.flow)
            return
        self.end_flow(cancel=True)
        self.err = None
        self.submitted = False
        addr = self.addr.strip()

        def started(path):
            self.open_flow(path)
            self.call("SubmitAddress", "s", (addr,), iface=FLOW, path=path)
        self.call("StartFlow", "s", (self.kind,), started)

    def sign_in(self, aid, frm):
        """the status's Sign in again / Trust the new one: the flow from the sign-in step"""
        a = self.account(aid)
        if not a:
            return
        self.end_flow(cancel=True)
        self.kind, self.reconnect, self.frm, self.sel = a["kind"], aid, frm, aid
        self.addr, self.user, self.pw, self.err, self.show_pw, self.link = a.get("host", ""), a.get("user", ""), "", None, False, False
        self.submitted = False
        self.call("Reconnect", "s", (aid,), self.open_flow)

    def open_flow(self, path):
        self.flow = path
        self.fsub = self.s.watch_flow(path, self.flow_state)
        self.s.call(FLOW, "GetState", "", (), lambda v, err: self.flow_state(v) if not err and self.flow == path else None, path=path)

    def end_flow(self, cancel=False):
        if not self.flow:
            return
        path, sub = self.flow, self.fsub
        self.flow, self.fsub, self.fs = None, 0, {}
        self.s.unwatch_flow(sub)
        if cancel:
            self.s.call(FLOW, "Cancel", "", (), lambda v, err: None, path=path)

    def flow_state(self, s):
        """the flow moved: show its step (FR-042: each step a new page)"""
        if not self.flow:
            return
        prev = (self.fs or {}).get("state")
        self.fs = s
        st, words = s.get("state"), s.get("words", "")
        if s.get("address") and not self.reconnect:
            self.addr = s["address"] if st != "address" or not self.addr else self.addr
        if s.get("user") and not self.user:
            self.user = s["user"]
        self.msg = None
        page = None
        if st == "address":
            self.err = ("addr", words) if words else None
            page = "acc-password" if self.reconnect else "acc-address"
        elif st == "finding":
            page = "acc-finding"
        elif st == "confirm-host":
            page = "acc-host"
        elif st == "certificate":
            page = "acc-cert"
        elif st == "browser":
            self.link = not self.s.has_browser()
            page = "acc-browser"
        elif st == "timed-out":
            page = "acc-browser"
        elif st == "password":
            if self.submitted and words:
                self.err = ("pw", words)
                self.submitted = False
                self.pw = ""
            elif self.kind == "other" and not self.reconnect and self.user.strip() and self.pw and not self.submitted and prev != "password":
                self.submitted = True
                self.call("SubmitPassword", "ss", (self.user.strip(), self.pw), iface=FLOW, path=self.flow)
                return
            page = "acc-password" if self.kind != "other" or self.reconnect else "acc-address"
        elif st == "choose":
            if prev != "choose" and prev != "leaves":
                self.on = {c["remote"] for c in s.get("collections", []) if c.get("on", True)}
                self.defs = dict(s.get("defaults", {}))
            page = "acc-choose"
        elif st == "leaves":
            self.copy = False
            page = "acc-leaves"
        elif st == "adding":
            page = "acc-adding"
        elif st == "done":
            aid = s.get("account")
            self.end_flow()
            self.pw, self.err = "", None
            self.sel = aid
            self.s.call(ACC, "ListAccounts", "", (), self._got_accounts)
            page = "account"
        elif st == "exists":
            self.err = ("exists", "This account is already on this device.")
            self.exists = s.get("account")
            self.end_flow()
            self.pw = ""
            page = "acc-password" if self.reconnect else "acc-address"
        elif st == "cancelled":
            self.end_flow()
            page = self.frm
        elif st == "failed":
            page = "acc-failed"
        if page:
            if page == self.ui.page.split("#")[0]:
                self.ui.redraw()
            else:
                self.ui.go(page)

    def try_again(self):
        """timed out: a new flow with what was typed"""
        self.end_flow()
        if self.reconnect:
            self.sign_in(self.reconnect, self.frm)
            return
        self.fs = {}
        self.proceed()

    def choose(self):
        on = [c["remote"] for c in self.fs.get("collections", []) if c["remote"] in self.on]
        defs = {}
        for kd, r in self.defs.items():
            if r and r in self.on:
                defs[kd] = r
        self.call("Choose", "asa{ss}", (on, defs), iface=FLOW, path=self.flow)

    def confirm(self):
        self.call("Confirm", "b", (bool(self.copy),), iface=FLOW, path=self.flow)

    def cancel(self):
        """Cancel on an add page: nothing is added (FR-038)"""
        self.end_flow(cancel=True)
        self.pw, self.err = "", None
        self.ui.go(self.frm)

    # -- typing (the fields: the system's keyboard, or a real one)
    def fields(self):
        p = self.ui.page.split("#")[0]
        if p == "account":
            return ["name"]
        if p == "acc-password":
            return ["user", "pw"]
        if p == "acc-address":
            return ["addr"] if self.kind == "nextcloud" else ["addr", "user", "pw"]
        return []

    def typing(self):
        return self.focus is not None and self.focus in self.fields()

    def set_focus(self, name):
        self.focus = name
        self.preedit = ""
        if name == "name" and self.name is None:
            a = self.account(self.sel)
            self.name = a["name"] if a else ""
        self.ui.sync_osk()
        self.ui.redraw()

    def purpose(self):
        """the focused field's purpose for the keyboard (spec 006): the address a web
        address, the user name a name the keyboard doesn't learn, the password private"""
        return {"addr": "url", "user": "username", "pw": "password", "name": "normal"}.get(self.focus) if self.typing() else None

    def _get(self, f):
        return {"addr": self.addr, "user": self.user, "pw": self.pw, "name": self.name or ""}[f]

    def _set(self, f, v):
        if f == "addr":
            self.addr = v
            if self.err and self.err[0] in ("addr", "exists"):
                self.err = None
        elif f == "user":
            self.user = v
        elif f == "pw":
            self.pw = v
        else:
            self.name = v
        if self.err and self.err[0] == "pw" and f in ("user", "pw"):
            self.err = None

    def insert(self, s):
        if not self.typing():
            return
        self.preedit = ""
        self._set(self.focus, self._get(self.focus) + s.replace("\n", ""))
        self.ui.redraw()

    def delete(self, n=1):
        if self.typing():
            self._set(self.focus, self._get(self.focus)[:-n] if n else self._get(self.focus))
            self.ui.redraw()

    def set_preedit(self, s):
        if self.typing():
            self.preedit = s or ""
            self.ui.redraw()

    def key(self, k):
        if not self.typing():
            return
        if k == "back":
            self.delete(1)
            return
        if k != "done":
            self.insert(k)
            return
        f = self.focus
        if f == "name":
            self.rename()
            return
        fl = self.fields()
        i = fl.index(f)
        if i + 1 < len(fl) and not self._get(fl[i + 1]):
            self.set_focus(fl[i + 1])           # Enter: on to the next empty field
        elif self.can_go():
            self.proceed()
        elif i + 1 < len(fl):
            self.set_focus(fl[i + 1])

    def escape(self):
        """Escape: the keyboard first, then a step back"""
        if self.typing():
            if self.focus == "name":
                self.name = None
            self.focus = None
            self.preedit = ""
            self.ui.sync_osk()
            self.ui.redraw()
            return
        self.back()

    def flip_pw(self):
        self.show_pw = not self.show_pw
        self.ui.redraw()

    # -- an account
    def open(self, aid):
        self.sel, self.name = aid, None
        self.ui.go("account")

    def act(self, aid, action, frm="accounts"):
        """a status's action, on its row or on its page"""
        if action == "sync-now":
            self.call("SyncNow", "s", (aid,))
        elif action == "resume":
            self.call("SetPaused", "sb", (aid, False))
        elif action in ("sign-in", "trust"):
            self.sign_in(aid, frm)
        elif action == "show-versions":
            self.sel = aid
            self.open_list("versions", aid)
        elif action == "show-refused":
            self.sel = aid
            self.open_list("refused", aid)
        elif action == "remove":
            self.sel = aid
            self.ask_remove()

    def rename(self):
        a = self.account(self.sel)
        name, self.name = (self.name or "").strip(), None
        self.focus = None
        self.ui.sync_osk()
        if a and name and name != a["name"]:
            a["name"] = name
            self.call("Rename", "ss", (a["id"], name))
        self.ui.redraw()

    def set_paused(self, on):
        a = self.account(self.sel)
        if a:
            self.call("SetPaused", "sb", (a["id"], bool(on)))

    def set_default(self, kind, href):
        self.call("SetDefault", "ss", (kind, href), iface=ACC)

    def open_list(self, what, aid):
        page = {"versions": "acc-versions", "refused": "acc-refused", "waiting": "acc-waiting"}[what]
        method = {"versions": "ListReplaced", "refused": "ListRefused", "waiting": "ListWaiting"}[what]
        self.lists.pop((what, aid), None)
        self.s.call(ACC, method, "s", (aid,), lambda v, err: (self.lists.__setitem__((what, aid), err or list(v)), self.ui.redraw()))
        self.ui.go(page)

    def restore(self, aid, vid):
        self.call("RestoreReplaced", "ss", (aid, vid),
                  lambda v: self.open_list("versions", aid) if self.ui.page == "acc-versions" and self.sel == aid else None)

    def toggle_coll(self, rc):
        """a collection's switch on the account's page (FR-021): off asks first when it holds
        entries; on links it and syncs it"""
        a = self.account(self.sel)
        if not a:
            return
        if not rc.get("linked"):
            self.call("SetCollectionEnabled", "ssbb", (a["id"], rc["remote"], True, False))
            return
        aid = a["id"]

        def fresh(v, err):                      # the counts as they are now (entries change without a signal)
            if not err:
                self.colls = list(v)
            a_ = self.account(aid)
            if a_ is None:
                return
            local = self.local_of(a_, rc) if not err else None
            n = local["count"] if local else None
            if n == 0:
                self.call("SetCollectionEnabled", "ssbb", (aid, rc["remote"], False, False))
                return
            self.ask = {"what": "off", "remote": rc["remote"], "name": rc["name"], "count": n, "aid": aid}
            self.show_ask()
        self.s.call(STORE, "ListCollections", "", (), fresh)

    def local_of(self, a, rc):
        """the collection on this device a linked remote one syncs with: among the account's,
        the one of its type and name (the service gives no link between the two)"""
        mine = [self.coll(h) for h in a.get("collections", [])]
        same = [c for c in mine if c and c["type"] == rc["type"] and c["name"] == rc["name"]]
        return same[0] if len(same) == 1 else None

    def ask_remove(self):
        a = self.account(self.sel)
        if not a:
            return

        def got(v, err):
            if err:
                self.msg = err.words
                self.ui.redraw()
                return
            self.ask = {"what": "remove", "aid": a["id"], "waiting": int(v.get("waiting", 0)), "name": a["name"]}
            self.show_ask()
        self.s.call(ACC, "GetRemovalInfo", "s", (a["id"],), got)

    def show_ask(self):
        """the question as a card, or as a page of its own in a small window (the card can't page)"""
        L = self.ui.L
        if L.narrow or L.H < 700:
            self.ui.go("acc-ask")
            return
        from .app import Sheet
        q = self.question()
        sh = Sheet(q["title"], None, "Keep a copy on this device", lambda: self.answer(True), icon="delete",
                   parts=[Lines(q["lines"])] + ([AskWarn(q["warn"], q["warn2"])] if q["warn"] else []))
        sh.extra = ("Remove from this device", lambda: self.answer(False))
        sh.on_cancel = self.unask
        self.ui.show(sh)

    def unask(self):
        self.ask = None

    def question(self):
        q = self.ask or {}
        a = self.account(q.get("aid")) or {}
        host = a.get("host", "the server")
        if q.get("what") == "off":
            n = q.get("count")
            held = ("%s holds %d entr%s." % (q["name"], n, "y" if n == 1 else "ies")) if n else ("%s may hold entries." % q["name"])
            return {"title": "Stop syncing %s?" % q["name"],
                    "lines": [(held + " Keep a copy, and they stay on this device as a calendar of their own."
                               if q.get("remote") and self._type_of(a, q["remote"]) == "calendar" else
                               held + " Keep a copy, and they stay on this device as an address book of their own.", False),
                              ("%s on %s is not changed." % (q["name"], host), True)], "warn": "", "warn2": ""}
        w = q.get("waiting", 0)
        return {"title": "Remove this account?",
                "lines": [("Its calendars and address books stop syncing. Keep a copy, and their entries stay on this device.", False),
                          ("Nothing on %s is changed." % host, True)],
                "warn": ("%d change%s haven’t reached the server yet" % (w, "" if w == 1 else "s")).replace("1 change haven’t", "1 change hasn’t") if w else "",
                "warn2": "They stay only in the copy on this device."}

    def _type_of(self, a, remote):
        rc = next((c for c in a.get("remote_collections", []) if c["remote"] == remote), None)
        return rc["type"] if rc else "calendar"

    def answer(self, keep):
        q, self.ask = self.ask, None
        self.ui.sheet = None
        if not q:
            return
        if q["what"] == "off":
            self.call("SetCollectionEnabled", "ssbb", (q["aid"], q["remote"], False, bool(keep)))
            if self.ui.page == "acc-ask":
                self.ui.go("account")
            return
        before = dict(self.defaults)
        a = self.account(q["aid"]) or {}
        mine = set(a.get("collections", []))

        def removed(v):
            fell = [l for kd, l, _ in KINDS if before.get(kd) in mine] if not keep else []
            note = "%s was removed." % q["name"]
            if keep:
                note += " Its calendars and address books stay on this device; new entries still go to them."
            elif fell:
                note += " New %s go to On this device now." % _join([x.lower() for x in fell])
            self.note = note
            self.sel = None
            self.accounts = [x for x in self.accounts if x["id"] != q["aid"]]
            self.ui.go("accounts")
        self.call("Remove", "sb", (q["aid"], bool(keep)), removed)
        self.ui.redraw()

    # -- import (FR-030)
    def start_import(self):
        def chosen(path):
            if not path:
                return
            self.imp = {"path": path}
            self.ui.go("acc-import")

            def got(v, err):
                self.imp["info"] = err or v
                if not err:
                    ok = self.import_targets(v)
                    self.imp["to"] = ok[0]["href"] if ok else None
                self.ui.redraw()
            self.s.call(ACC, "InspectImport", "s", (path,), got)
        win = getattr(self.ui, "window", None)
        self.s.choose_file(win, chosen)

    def import_targets(self, info):
        kinds = set(info.get("kinds", []))
        out = []
        for c in self.colls:
            if c["read_only"] or not kinds or not kinds <= set(c["kinds"]):
                continue
            out.append(c)
        return out

    def do_import(self):
        i = self.imp
        if not i.get("to"):
            return

        def done(v, err):
            i["result"] = err or v
            self.ui.redraw()
        i["busy"] = True
        self.s.call(ACC, "Import", "ss", (i["path"], i["to"]), done)
        self.ui.redraw()


def _join(words):
    return words[0] if len(words) == 1 else ", ".join(words[:-1]) + " and " + words[-1]


# -- the pages --------------------------------------------------------------------------------

class PageOut:
    def __init__(self, title, bl, back=None, back_label=None, back_fn=None):
        self.title, self.blocks, self.back, self.back_label, self.back_fn = title, bl, back, back_label, back_fn
        self.refresh = False


def _bare():
    """a section without a title: its rows stand on their own (never folded)"""
    return B.Head("", inline=True, list_=True)


def status_words(st):
    return st.get("words") or "Status unknown"


def _status_acts(st, aid, frm, page=False):
    a = st.get("action") or ""
    out = []
    if a and not (page and a in ("sync-now", "resume")):     # on its page they are the Sync rows' own
        out.append(a)
    if st.get("state") == "certificate":
        out.append("remove")
    return out


def _label(a):
    return ACTIONS.get(a, "Remove" if a == "remove" else a)


def acct_row(st, a):
    """an account's row on the accounts page"""
    s = a.get("status", {})
    ac = (_status_acts(s, a["id"], "accounts") or [None])[0]
    return AcctRow(a["id"], a["name"], status_words(s), ICON.get(s.get("state"), "sync"), s.get("state") in NEED,
                   _label(ac) if ac else None, (lambda: st.act(a["id"], ac, "accounts")) if ac else None,
                   lambda: st.open(a["id"]), st.rows)


def status_box(st, a):
    """the status at the top of an account's page"""
    s = a.get("status", {})
    state = s.get("state")
    more = []
    if s.get("progress_total") and state == "syncing":
        more.append(FIRST)
    elif MORE.get(state):
        more.append(MORE[state])
    more += list(s.get("notes", []))
    if s.get("last_sync") and state in ("waiting", "sign-in", "unreachable", "certificate"):
        more.append("Last synced " + when(s["last_sync"]) + ".")
    return StatusBox(ICON.get(state, "sync"), status_words(s), " ".join(more),
                     [(_label(x), (lambda x=x: st.act(a["id"], x, "account")), False, False) for x in _status_acts(s, a["id"], "account", True)],
                     st.rows, ("status", a["id"]))


def build(ui, p):
    """-> a page (title, blocks, back) for p"""
    st = ui.acc
    st.ensure()
    bl = []
    add = bl.append
    cw = ui.L.cw
    c = getattr(ui, "c", None)
    title, back, blabel, bfn = "Accounts", None, None, st.back
    if st.msg and p not in ("accounts",):
        add(Alert(st.msg))

    def acts(*a):
        return Acts([x for x in a if x])

    if p == "accounts":
        bfn = None
        if st.msg:
            add(Alert(st.msg))
        if st.down:
            add(Para(st.down.words))
            add(acts(("Try again", lambda: (setattr(st, "down", None), st.load()), True, False)))
            return PageOut("Accounts", bl)
        if st.note:
            add(B.Note(st.note))
        if not st.loaded:
            add(Para("Asking the calendar and contacts service…"))
            return PageOut("Accounts", bl)
        st.rows = {}
        if st.accounts:
            add(B.Head("Accounts", list_=True))
            for a in st.accounts:
                add(acct_row(st, a))
        else:
            add(Para("Your calendars and contacts are kept on this device only."))
        add(_bare())
        add(B.Item("Add an account", "Nextcloud, or any calendar and contacts server", icon="add", chev=True, fn=st.start_add))
        local = [c_ for c_ in st.colls if c_.get("on_this_device")]
        if local:
            add(B.Head("On this device", list_=True))
            for c_ in local:
                n = int(c_.get("count", 0))
                what = ("1 entry" if n == 1 else "%d entries" % n) if c_["type"] == "calendar" else ("1 contact" if n == 1 else "%d contacts" % n)
                add(B.KV("Calendar" if c_["type"] == "calendar" else "Address book", what))
        if st.chooser:
            add(_bare())
            add(B.Item("Import a file", "An iCalendar (.ics) or vCard (.vcf) file", icon="document-open-symbolic", chev=True,
                       fn=st.start_import))
        return PageOut("Accounts", bl)

    if p == "acc-kind":
        add(B.Item("Nextcloud", "Sign in with your Nextcloud server’s own page", icon="web-browser-symbolic", chev=True,
                   fn=lambda: st.pick_kind("nextcloud")))
        add(B.Item("Other server", "Any calendar and contacts server (CalDAV, CardDAV)", icon="network-server-symbolic", chev=True,
                   fn=lambda: st.pick_kind("other")))
        return PageOut("Add an account", bl, back="accounts", back_label="Accounts", back_fn=lambda: ui.go("accounts"))

    fld = lambda name, label, ph, secret=False: Field(  # noqa: E731
        name, label, st._get(name), ph, st.focus == name, lambda: st.set_focus(name), secret=secret, shown=st.show_pw,
        err=st.err[1] if st.err and st.err[0] == ("exists" if name == "addr" and st.err[0] == "exists" else name) and name != "pw" else "",
        preedit=st.preedit if st.focus == name else "")
    host = host_of(st.fs.get("address") or st.addr) or "the server"

    if p in ("acc-address", "acc-password"):
        nc = st.kind == "nextcloud"
        cont = ("Continue", st.proceed, True, not st.can_go())
        cancel = ("Cancel", st.cancel, False, False)
        F = []
        if p == "acc-address":
            title = "Nextcloud" if nc else "Other server"
            F.append(fld("addr", "Server address" if nc else "Address", "cloud.example.org" if nc else "example.org, or name@example.org"))
            if st.err and st.err[0] == "exists":
                ex = getattr(st, "exists", None)
                F.append(acts(("Open that account", lambda: st.open(ex), False, False)) if ex else None)
        else:
            title = "Sign in"
            F.append(B.KV("Server", host))
            if st.err and st.err[0] in ("addr", "exists"):
                F.append(Alert(st.err[1]))
        if p == "acc-password" or not nc:
            F.append(fld("user", "User name", "As your provider gives it"))
            F.append(fld("pw", "Password", "", secret=True))
            F.append(B.Toggle("Show password", "", st.show_pw, st.flip_pw))
            if st.err and st.err[0] == "pw":
                F.append(Alert(st.err[1]))
            F.append(B.Note("An app password from your provider is better than your main password, where they offer one."))
        elif not (st.err and st.err[0] == "exists"):
            F.append(B.Note("Next, your server’s own sign-in page opens in the browser. Your password is typed there, not here."))
        A = acts(cancel, cont)
        F = [x for x in F if x]
        # FR-040: with the keyboard open the focused field and Continue stay above it; when
        # the page doesn't fit, they are shown on their own (the rest is kept)
        if st.focus and c is not None:
            total = sum(b.height(c, cw) + 1 for b in F) + A.height(c, cw) + 1
            if total > ui.L.avail:
                f = next((b for b in F if isinstance(b, Field) and b.name == st.focus), None)
                if f:
                    keep = [f]
                    if st.focus == "pw":
                        tog = next(b for b in F if isinstance(b, B.Toggle))
                        if f.height(c, cw) + tog.height(c, cw) + A.height(c, cw) + 3 <= ui.L.avail:
                            keep.append(tog)
                    F = keep + ([B.Note("The other fields are kept; they show again when the keyboard closes.")]
                                if len(st.fields()) > 1 and sum(b.height(c, cw) + 1 for b in keep) + A.height(c, cw) + 60 <= ui.L.avail else [])
        bl.extend(F)
        add(A)
        return PageOut(title, bl, back_label="Back", back_fn=st.back)

    if p == "acc-finding":
        add(Para("Looking for the calendar at %s…" % host if not st.submitted else "Signing in at %s…" % host))
        add(B.Note("This takes up to a minute. Nothing is added yet."))
        add(acts(("Cancel", st.cancel, False, False)))
        return PageOut("Finding", bl, back_label="Back", back_fn=st.back)

    if p == "acc-host":
        other = st.fs.get("host", "")
        add(Para(st.fs.get("words") or "The service for this address is at %s." % other))
        add(B.Note("Settings goes on with %s only if you agree. Your user name and password go there next." % other))
        add(B.KV("You typed", host))
        add(B.KV("Found", other))
        add(acts(("Back", st.back, False, False), ("Continue", lambda: st.call("AcceptHost", "", (), iface=FLOW, path=st.flow), True, False)))
        return PageOut("Another server", bl, back_label="Back", back_fn=st.back)

    if p == "acc-cert":
        add(Para(st.fs.get("words") or "This system doesn’t trust the certificate of %s." % st.fs.get("host", host)))
        add(B.Note("Compare this fingerprint with the one your provider shows. Trust it only if every group matches; "
                   "Settings then trusts this one certificate for this account only."))
        add(B.Head("SHA-256 fingerprint"))
        add(Mono(group_fp(st.fs.get("fingerprint", ""))))
        add(_bare())
        add(acts(("Back", st.back, False, False),
                 ("Trust this certificate", lambda: st.call("TrustCertificate", "", (), iface=FLOW, path=st.flow), True, False)))
        return PageOut("Certificate", bl, back_label="Back", back_fn=st.back)

    if p == "acc-browser":
        fs = st.fs or st.flow_cache
        if fs.get("state") == "timed-out" or not st.flow and st.fs.get("state") == "timed-out":
            add(Para("The sign-in waited 20 minutes without an answer, so it stopped."))
            add(B.Note((fs.get("words") + " " if fs.get("words") else "") + "Nothing was added. Try again to open the sign-in page once more."))
            add(acts(("Cancel", st.cancel, False, False), ("Try again", st.try_again, True, False)))
            return PageOut("Sign in", bl, back_label="Back", back_fn=st.back)
        link = fs.get("login_url", "")
        if st.link or not st.s.has_browser():
            nob = not st.s.has_browser()
            add(Para("There is no web browser on this system. Sign in on another device: open this link there, or scan the code."
                     if nob else "Sign in on another device: open this link there, or scan the code with a phone."))
            m = qr_matrix(link) if link else None
            add(Code("The link, as text" if m else "The link, as text (no code: this system can’t draw one)", link, m))
            add(B.Note("Settings goes on by itself once %s allows this device." % host))
            add(acts(("Cancel", st.cancel, False, False)))
        else:
            add(Para("Sign in in the browser. Settings goes on when you’re done."))
            add(B.Note("The sign-in page of %s is open in the browser. Your password is typed there, never in Settings." % host))
            add(acts(("Cancel", st.cancel, False, False), ("Show link", lambda: (setattr(st, "link", True), ui.redraw()), False, False)))
        return PageOut("Sign in", bl, back_label="Back", back_fn=st.back)

    if p in ("acc-choose", "acc-leaves", "account"):
        pass
    if p == "acc-choose":
        cols = st.fs.get("collections", [])
        found = host_of(st.fs.get("host") or st.addr) or host
        for typ, head in (("calendar", "Calendars"), ("addressbook", "Address books")):
            mine = [x for x in cols if x["type"] == typ]
            if not mine:
                continue
            add(B.Head(head, found if typ == "calendar" else "", list_=True))
            for x in mine:
                on = x["remote"] in st.on

                def flip(x=x):
                    st.on ^= {x["remote"]}
                    for kd in list(st.defs):
                        if st.defs[kd] == x["remote"] and x["remote"] not in st.on:
                            del st.defs[kd]
                    ui.redraw()
                add(B.Toggle(x["name"], kinds_note(x.get("kinds", [])) + (" · read-only" if x.get("read_only") else ""), on, flip))
        add(B.Head("New entries go to", list_=True))
        stay = []
        for kd, label, word in KINDS:
            offers = [x for x in cols if x["remote"] in st.on and not x.get("read_only") and kd in x.get("kinds", [])]
            here = _here_label(st, kd)
            if not offers:
                add(B.KV(label, here))
                stay.append(word)
                continue
            cur = st.defs.get(kd)
            if cur not in [x["remote"] for x in offers]:
                cur = ""
            opts = [(x["remote"], x["name"], "On " + found) for x in offers] + [("", here, "Where new %s go now" % word)]

            def set_def(v, kd=kd):
                if v:
                    st.defs[kd] = v
                else:
                    st.defs.pop(kd, None)
            add(_choice(ui, label, opts, cur, set_def, "New %s go to" % word))
        if stay:
            add(B.Note("This server’s calendars don’t take %s; %s stay on this device." % (_join(stay).replace(" and ", " or "), _join(stay))
                       if "contacts" not in stay else
                       "This account doesn’t take %s; %s stay on this device." % (_join(stay).replace(" and ", " or "), _join(stay))))
        add(_bare())
        add(acts(("Cancel", st.cancel, False, False), ("Continue", st.choose, True, not st.on)))
        return PageOut("Calendars", bl, back_label="Back", back_fn=st.back)

    if p == "acc-leaves":
        found = st.fs.get("host") or host
        add(Para("Everything written in these calendars and address books, from now on and by any app, handwriting included, goes to %s." % found))
        n = int(st.fs.get("copy_count", 0))
        if n:
            dd = st.fs.get("defaults", {})
            names = [x["name"] for x in st.fs.get("collections", []) if x["remote"] in dd.values()]
            add(B.Toggle("Also copy the %d entr%s already on this device" % (n, "y" if n == 1 else "ies"),
                         ("Into %s on %s" % (_join(names), found)) if st.copy and names else "They stay on this device only",
                         st.copy, lambda: (setattr(st, "copy", not st.copy), ui.redraw())))
        if st.fs.get("words"):
            add(B.Note(st.fs["words"]))
        add(B.Note("Nothing has been added yet. Cancel leaves no account and no password behind."))
        add(acts(("Cancel", st.cancel, False, False), ("Start syncing", st.confirm, True, False)))
        return PageOut("Before syncing", bl, back_label="Back", back_fn=st.back)

    if p == "acc-adding":
        add(Para("Adding the account…"))
        add(B.Note("Its calendars and address books are linked; the first sync starts next."))
        return PageOut("Adding", bl, back_fn=None)

    if p == "acc-failed":
        add(Para(st.fs.get("words") or "The account couldn’t be added."))
        add(B.Note("Nothing was added."))
        add(acts(("Cancel", st.cancel, False, False), ("Back", st.back, True, False)))
        return PageOut("Not added", bl, back_label="Back", back_fn=st.back)

    a = st.account(st.sel)
    if p in ("account", "acc-ask", "acc-versions", "acc-refused", "acc-waiting") and a is None:
        add(B.Note("This account isn’t on this device any more." if st.loaded else "Asking the calendar and contacts service…"))
        return PageOut("Account", bl, back_label="Accounts", back_fn=lambda: ui.go("accounts"))

    if p == "account":
        s = a.get("status", {})
        state = s.get("state")
        st.rows = {}
        add(status_box(st, a))
        add(B.Head("Account", summary="%s · %s" % (a["name"], a.get("host", ""))))
        add(Field("name", "Name", st.name if st.name is not None else a["name"], a["name"], st.focus == "name", lambda: st.set_focus("name"),
                  preedit=st.preedit if st.focus == "name" else ""))
        if st.focus == "name":
            add(acts(("Cancel", st.escape, False, False), ("Rename", st.rename, True, not (st.name or "").strip())))
        add(B.KV("Server", a.get("host", "")))
        add(B.KV("Kind", "Nextcloud" if a.get("kind") == "nextcloud" else "Other server"))
        paused = bool(a.get("paused")) or state == "paused"
        busy = state == "syncing"
        add(B.Head("Sync", list_=True))
        add(B.Toggle("Sync", "Paused: apps keep working on this device" if paused else "Every 15 minutes, and when something changes",
                     not paused, lambda: st.set_paused(not paused)))
        last = ("Last synced " + when(s["last_sync"])) if s.get("last_sync") else "Not synced yet"
        add(B.Item("Sync now", "Turn on Sync first" if paused else "Syncing now" if busy else last, act="Sync now",
                   act_fn=lambda: st.call("SyncNow", "s", (a["id"],)), act_off=paused or busy))
        rcs = a.get("remote_collections", [])
        for typ, head in (("calendar", "Calendars"), ("addressbook", "Address books")):
            mine = [x for x in rcs if x["type"] == typ]
            if mine:
                add(B.Head(head, list_=True))
                for x in mine:
                    add(B.Toggle(x["name"], kinds_note(x.get("kinds", [])) + (" · read-only" if x.get("read_only") else ""),
                                 bool(x.get("linked")), lambda x=x: st.toggle_coll(x)))
        add(B.Head("New entries go to", summary=" · ".join("%s: %s" % (lbl, _coll_name(st, st.defaults.get(kd))) for kd, lbl, _ in KINDS)))
        mine = [st.coll(h) for h in a.get("collections", [])]
        for kd, label, word in KINDS:
            offers = [x for x in mine if x and not x["read_only"] and kd in x["kinds"]]
            here = next((x for x in st.colls if x.get("on_this_device") and kd in x["kinds"]), None)
            cur = st.defaults.get(kd)
            opts = [(x["href"], x["name"], "On " + a.get("host", "")) for x in offers]
            if here:
                opts.append((here["href"], "On this device", "Kept here, not synced"))
            if cur and cur not in [o[0] for o in opts]:
                opts.append((cur, _coll_name(st, cur), "Another account’s"))
            if len(opts) <= 1:
                add(B.KV(label, opts[0][1] if opts else _coll_name(st, cur)))
                continue
            add(_choice(ui, label, opts, cur, lambda v, kd=kd: st.set_default(kd, v), "New %s go to" % word))
        w, r, cf = int(s.get("waiting", 0)), int(s.get("refused", 0)), int(s.get("conflicts", 0))
        add(B.Head("Changes", summary="%d waiting · %d not accepted" % (w, r)))
        add(B.Item("Waiting", "Not on the server yet" if w else "Nothing waiting", val=str(w), chev=bool(w),
                   fn=(lambda: st.open_list("waiting", a["id"])) if w else None))
        add(B.Item("Not accepted", "Kept on this device" if r else "None", val=str(r), chev=bool(r),
                   fn=(lambda: st.open_list("refused", a["id"])) if r else None))
        # always there: the service counts the last sync's, the versions are kept 30 days
        add(B.Item("Changed in two places", "Compare the two versions" if cf else "The versions kept for 30 days",
                   val=str(cf) if cf else None, chev=True, fn=lambda: st.open_list("versions", a["id"])))
        add(_bare())
        add(B.Item("Remove account", "Asks first; the server isn’t changed", act="Remove", act_fn=st.ask_remove))
        return PageOut(st.name if st.focus == "name" and st.name else a["name"], bl, back_label="Accounts",
                       back_fn=lambda: ui.go("accounts"))

    if p == "acc-ask":
        if not st.ask:
            add(B.Note("Nothing to answer."))
            return PageOut("Account", bl, back_label="Account", back_fn=lambda: ui.go("account"))
        q = st.question()
        add(Para(q["title"]))
        for t_, sub in q["lines"]:
            add(B.Note(t_) if sub else Para(t_))
        if q["warn"]:
            add(Alert(q["warn"] + ". " + q["warn2"]))
        add(acts(("Cancel", lambda: (st.unask(), ui.go("account")), False, False),
                 ("Remove from this device", lambda: st.answer(False), False, False),
                 ("Keep a copy on this device", lambda: st.answer(True), True, False)))
        return PageOut("Remove account" if st.ask.get("what") == "remove" else "Stop syncing", bl, back_label="Account",
                       back_fn=lambda: (st.unask(), ui.go("account")))

    if p == "acc-versions":
        got = st.lists.get(("versions", a["id"]))
        add(B.Note("Each entry here was changed on this device and on %s before they synced; the later change is in use. "
                   "Settings shows each version’s text; handwriting and other app data go with the version you choose." % a.get("host", "the server")))
        if isinstance(got, Err):
            add(Alert(got.words))
        elif got is None:
            add(Para("Asking the calendar and contacts service…"))
        elif not got:
            add(Para("Nothing was changed in two places."))
        else:
            add(B.Head("%d entr%s" % (len(got), "y" if len(got) == 1 else "ies"), "Kept for 30 days", list_=True))
            for v in got:
                lines, t = item_text(v.get("text", ""))
                kept = "On this device" if v.get("side") == "device" else "On the server"
                use = "On the server" if v.get("side") == "device" else "On this device"
                sides = [(use + " · in use", "The version your apps show now", [("Its text isn’t given by the calendar service; open the entry in its app.", None)],
                          None, None, True),
                         (kept, "Changed %s" % when(t or v.get("saved", 0)), lines, "Use this one",
                          lambda v=v: st.restore(a["id"], v["id"]), False)]
                add(Versions(v.get("title") or lines[0][0], sides))
        return PageOut("Versions", bl, back_label="Account", back_fn=lambda: ui.go("account"))

    if p == "acc-refused":
        got = st.lists.get(("refused", a["id"]))
        add(B.Note("The server didn’t accept these entries. They stay on this device unchanged and are tried again when they change."))
        if isinstance(got, Err):
            add(Alert(got.words))
        elif got is None:
            add(Para("Asking the calendar and contacts service…"))
        elif not got:
            add(Para("Every entry was accepted."))
        else:
            add(B.Head("Not accepted", "%d" % len(got), list_=True))
            for e in got:
                add(B.Item(e.get("title") or "(no title)", "%s · %s" % (e.get("collection_name") or "—", e.get("words") or e.get("reason", ""))))
        return PageOut("Not accepted", bl, back_label="Account", back_fn=lambda: ui.go("account"))

    if p == "acc-waiting":
        got = st.lists.get(("waiting", a["id"]))
        add(B.Note("Changes made on this device that haven’t reached %s yet. They go out with the next sync." % a.get("host", "the server")))
        if isinstance(got, Err):
            add(Alert(got.words))
        elif got is None:
            add(Para("Asking the calendar and contacts service…"))
        elif not got:
            add(Para("Nothing is waiting."))
        else:
            by = {}
            for e in got:
                by.setdefault(e.get("collection", ""), []).append(int(e.get("time", 0)))
            add(B.Head("Waiting", "%d change%s" % (len(got), "" if len(got) == 1 else "s"), list_=True))
            for href, ts in by.items():
                add(B.Item(_coll_name(st, href), "%d change%s, the last %s" % (len(ts), "" if len(ts) == 1 else "s", when(max(ts)))))
        return PageOut("Waiting", bl, back_label="Account", back_fn=lambda: ui.go("account"))

    if p == "acc-import":
        i = st.imp
        name = os.path.basename(i.get("path") or "")
        res, info = i.get("result"), i.get("info")
        done = lambda: (setattr(st, "imp", {}), ui.go("accounts"))  # noqa: E731
        if isinstance(res, Err) or isinstance(info, Err):
            e = res if isinstance(res, Err) else info
            add(Status("Nothing was imported", name, icon="error"))
            add(Para(e.words))
            add(acts(("Back", done, False, False), ("Choose another file", st.start_import, True, False)))
        elif res is not None:
            added, existing = res
            add(Status("%d added, %d %s already there" % (added, existing, "was" if existing == 1 else "were"),
                       "%s → %s" % (name, _coll_name(st, i.get("to"))), icon="check_circle"))
            add(B.Note("The file wasn’t changed. Entries that were already there were left as they are."))
            add(acts(("Done", done, True, False)))
        elif info is None:
            add(B.KV("File", name))
            add(Para("Reading the file…"))
        else:
            n, kinds = int(info.get("count", 0)), info.get("kinds", [])
            add(B.KV("File", name))
            add(B.KV("In it", in_it(n, kinds)))
            ok = st.import_targets(info)
            if not ok:
                add(Para("No calendar or address book here takes %s." % (kinds_note(kinds) or "these entries")))
                add(acts(("Back", done, False, False)))
            else:
                add(B.Head("Import into", "Takes " + (kinds_note(kinds) or "them"), list_=True))
                for x in ok:
                    a_ = st.account(x.get("account")) if x.get("account") else None
                    where = "On this device" if x.get("on_this_device") or not a_ else "On " + a_.get("host", "")
                    add(B.Radio(x["name"], where, x["href"] == i.get("to"), lambda x=x: (i.__setitem__("to", x["href"]), ui.redraw())))
                add(_bare())
                add(B.Note("Entries already in your calendars are left as they are."))
                add(acts(("Cancel", done, False, False), ("Importing…" if i.get("busy") else "Import", st.do_import, True, bool(i.get("busy")))))
        return PageOut("Import a file", bl, back_label="Accounts", back_fn=done)

    return PageOut("Accounts", bl, back_fn=lambda: ui.go("accounts"))


def _here_label(st, kind):
    """the choice that keeps a kind where it goes now (pim: a kind left out keeps its default)"""
    cur = st.coll(st.defaults.get(kind)) if st.defaults.get(kind) else None
    if cur is None or cur.get("on_this_device") or not cur.get("account"):
        return "On this device"
    return cur["name"] + " (as now)"


def _coll_name(st, href):
    c = st.coll(href) if href else None
    if c is None:
        return "On this device" if not href or href in ("/me/calendar/", "/me/contacts/") else href
    return "On this device" if c.get("on_this_device") else c["name"]


def _choice(ui, label, opts, cur, set_fn, title):
    """a "New entries go to" row: the current choice, its options as a page of their own"""
    v = next((t for x, t, _ in opts if x == cur), opts[-1][1] if opts else "")
    if ui.L.cw < 360:
        it = B.Item(label, v, chev=True, sum_txt=v)
    else:
        it = B.Item(label, "", val=v, chev=True, sum_txt=v)
    it.fn = lambda: ui.open_pick(title, opts, cur, set_fn)
    return it


# -- the boards' states for the host renders (Demo data) ------------------------------------

def preset(ui, name):
    """the boards' acc-* states: none two every removed kind nc nc-typing exists dav dav-typing
    dav-addr-typing notfound refused http finding other-host cert browser browser-link
    browser-timeout browser-none choose choose-pick leaves leaves-copy adding failed password
    remove remove-waiting turn-off versions refused-list waiting-list import import-done
    import-bad, account-STATE (synced first0 first syncing waiting paused signin unreach cert
    notkept two appdata)"""
    st, d = ui.acc, ui.acc.s
    st.ensure()

    def flow(kind, addr, user="", pw="", focus=None):
        st.kind, st.addr, st.user, st.pw = kind, addr, user, pw
        ui.go("acc-address")
        if addr:
            st.proceed()
        st.focus = focus

    def typed(kind, addr="", user="", pw="", focus=None):
        st.kind, st.addr, st.user, st.pw = kind, addr, user, pw
        ui.go("acc-address")
        st.focus = focus
        ui.sync_osk()
    if name == "none":
        for aid in list(d.order):
            d._drop(aid)
        st.load()
        ui.go("accounts")
    elif name in ("two", ""):
        ui.go("accounts")
    elif name == "every":
        d.every()
        st.load()
        ui.go("accounts")
    elif name == "removed":
        st.sel = "nc"
        st.ask = {"what": "remove", "aid": "nc", "waiting": 0, "name": "reader@cloud.example.org"}
        st.answer(False)
    elif name == "kind":
        st.start_add()
    elif name == "nc":
        typed("nextcloud")
    elif name == "nc-typing":
        typed("nextcloud", "cloud.example.org", focus="addr")
    elif name == "exists":
        flow("nextcloud", "cloud.example.org")
        d.advance()
        d.grant()
        d.advance()
    elif name == "dav":
        typed("other")
    elif name == "dav-typing":
        typed("other", "example.org", "club", "mantel-ruby-4", focus="pw")
    elif name == "dav-addr-typing":
        typed("other", "example.org", focus="addr")
    elif name == "notfound":
        flow("other", "nothing.example.org", "club", "mantel-ruby-4")
        d.advance()
    elif name == "refused":
        flow("other", "example.org", "club", "wrong")
        d.advance()
        d.advance()
        st.pw = "mantel-ruby-4"
    elif name == "http":
        flow("other", "http://example.org", "club", "mantel-ruby-4")
    elif name == "finding":
        flow("other", "example.org", "club", "mantel-ruby-4")
    elif name == "other-host":
        flow("other", "example.net", "club", "mantel-ruby-4")
        d.advance()
    elif name == "cert":
        flow("other", "self.example.org", "club", "mantel-ruby-4")
        d.advance()
    elif name in ("browser", "browser-link", "browser-timeout", "browser-none"):
        if name == "browser-none":
            d.browser = False
        flow("nextcloud", "cloud.example.net")
        d.advance()
        if name == "browser-link":
            st.link = True
        if name == "browser-timeout":
            next(iter(d.flows.values())).timeout()
    elif name in ("choose", "choose-pick", "leaves", "leaves-copy", "adding"):
        flow("nextcloud", "cloud.example.net")
        d.advance()
        d.grant()
        d.advance()
        if name == "choose-pick":
            row = next(b for b in build(ui, "acc-choose").blocks if getattr(b, "label", "") == "Events")
            row.fn()
        if name in ("leaves", "leaves-copy", "adding"):
            st.choose()
            st.copy = name == "leaves-copy"
        if name == "adding":
            st.confirm()
    elif name == "failed":
        flow("other", "example.org", "club", "mantel-ruby-4")
        f = next(iter(d.flows.values()))
        f.wait = None
        f._go("failed", "The account couldn't be added: the store didn't make the collection (507).")
    elif name == "password":
        d.one("signin")
        st.load()
        st.sign_in("nc", "accounts")
        d.accounts["nc"]["kind"] = "other"
        st.kind = "other"
        f = next(iter(d.flows.values()))
        f.kind = "other"
        d.advance()
    elif name.startswith("account-"):
        d.one(name[8:])
        st.load()
        st.open("nc")
    elif name in ("remove", "remove-waiting", "turn-off"):
        d.one("waiting" if name == "remove-waiting" else "synced")
        st.load()
        st.open("nc")
        if name == "turn-off":
            a = st.account("nc")
            st.toggle_coll(next(x for x in a["remote_collections"] if x["name"] == "Work"))
        else:
            st.ask_remove()
    elif name == "versions":
        d.one("two")
        st.load()
        st.open("nc")
        st.open_list("versions", "nc")
    elif name == "refused-list":
        d.one("notkept")
        st.load()
        st.open("nc")
        st.open_list("refused", "nc")
    elif name == "waiting-list":
        d.one("waiting")
        st.load()
        st.open("nc")
        st.open_list("waiting", "nc")
    elif name in ("import", "import-done", "import-bad"):
        if name == "import-bad":
            d.next_file = "/tmp/demo/members-bad.vcf"
        st.start_import()
        if name == "import-done":
            st.do_import()
    else:
        ui.go("accounts")
