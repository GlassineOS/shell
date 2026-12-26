"""The pages of glassine-settings (the design's renderVals): each builds its title, back/refresh and blocks from the app state
(ui) and the backend (be). Sub-pages open inside the card with a back button to
their topic. Long pages are collapsed/paged by app.fit, not here (a collapsed
section opens as its own sub-page, "eink#1"). A choice row (the design's CH)
opens the "pick" page: its options as radio rows.
"""
from . import blocks as B
from .theme import NAMES
from .backend import KBD_LAYOUTS, app_content
import os
import time
from . import packages
from . import accounts
from . import predict
from . import outputs
from . import displays
from . import penink

def _panel():
    """an e-ink panel is in use: /etc/glassine/display.conf says anything but kind=drm (spec 016)"""
    try:
        for ln in open(os.environ.get("GLASSINE_DISPLAY_CONF", "/etc/glassine/display.conf"), encoding="utf-8"):
            if ln.strip() == "kind=drm":
                return False
    except OSError:
        pass
    return True


PANEL = _panel()
# the tabs on the card's right edge: (page, icon, label); the E-ink tab only with a panel
TABS = [t for t in [("eink", "contrast", "E-ink"), ("apps", "apps", "Apps"), ("power", "battery_5_bar", "Power"),
        ("appearance", "palette", "Appearance"), ("pen", "draw", "Pen"), ("wifi", "wifi", "Wi-Fi"), ("sound", "volume_up", "Sound"),
        ("light", "light_mode", "Light"), ("bt", "bluetooth", "Bluetooth"), ("accounts", "calendar_month", "Accounts"),
        ("keyboard", "keyboard", "Keyboard"),
        ("gestures", "swipe", "Gestures"), ("time", "schedule", "Date & time"), ("storage", "hard_drive", "Storage"), ("about", "info", "About")]
        if PANEL or t[0] != "eink"]
FIRST = TABS[0][0]       # the page Settings opens on
PARENT = {"wifi-net": "wifi", "wifi-new": "wifi", "bt-dev": "bt", "bt-add": "bt", "app": "apps", "origins": "apps", "render-apps": "eink",
          "light-range": "light", "screen-size": "appearance", "time-zone": "time", "time-city": "time-zone",
          "packages": "apps", "pkg-search": "packages", "pkg": "packages", "pkg-changes": "packages",
          "pkg-updates": "packages", "pkg-output": "packages", "kb-langs": "keyboard", "kb-words": "keyboard"}
PARENT.update(accounts.PARENT)
SHORT = {"keyboard": "Keyboard", "apps": "Apps", "gestures": "Gestures", "wifi": "Wi-Fi", "bt": "Bluetooth", "light": "Light", "eink": "E-ink",
         "time": "Date", "time-zone": "Regions", "appearance": "Appearance", "pen": "Pen",
         "accounts": "Accounts", "account": "Account"}
REFRESH = ("wifi", "bt-add", "power", "storage", "about")
FREEZES = [("off", "Off"), ("auto", "Auto"), ("always", "Always")]
FREEZE_SUB = {"off": "Keeps running on other screens",
              "auto": "Frozen when idle on another screen, but not while it plays audio",
              "always": "Frozen as soon as its screen is hidden. Thawed when you return"}
SIG = ["", "network_wifi_1_bar", "network_wifi_2_bar", "network_wifi_3_bar", "signal_wifi_4_bar"]
SIG_TXT = ["", "Weak", "Fair", "Good", "Excellent"]
# Dithering: one picker, Off + the three patterns, each a tile with a preview
DPATS = [("off", "Off"), ("bayer", "Bayer"), ("blue", "Blue"), ("dizzy", "Dizzy")]
DPAT_SUB = {"off": "Images show in flat greys, with visible banding",
            "bayer": "Regular grid pattern; steady while things move",
            "blue": "Fine, even grain; best for photos",
            "dizzy": "Diffused grain; sharpest detail, may shimmer in motion"}
GREYS = [("luminance", "Luminance"), ("luma", "Luma")]
GREY_SUB = {"luminance": "Colours keep their lightness: green stays light, blue dark",
            "luma": "The old formula: strong colours turn dark"}
# E-ink > Fluidity (backend.FLUIDS): HOW moving content is painted, one step per frame budget.
# (Apps > Content says WHAT counts as motion; the texts keep the two apart)
FLUID_OPTS = [("fluid", "Fluid"), ("balanced", "Balanced"), ("clear", "Clear"), ("calm", "Calm")]
FLUID_SUB = {"fluid": "How motion is drawn: up to 42 light updates a second. Smoothest scrolling and video",
             "balanced": "How motion is drawn: up to 21 firmer updates a second. A fainter trail behind moving content",
             "clear": "How motion is drawn: up to 10 full updates a second. Crisp, but scrolling moves in steps",
             "calm": "How motion is drawn: in full quality, one refresh at a time. Slow, but never faint"}
# where apps come from (the design's originInfo): label, icon, what it means, where it
# updates, can it be removed
ORIGINS = {"core": ("Core", "lock", "Runs the tablet", "With the system", False),
           "system": ("System", "inventory_2", "Comes with GlassineOS", "With the system", True),
           "package": ("Package", "package_2", "Added by you from Packages or a pack", "Packages › Updates", True),
           "flatpak": ("Flatpak", "storefront", "From Software (Flathub)", "In Software", True),
           "android": ("Android", "android", "Inside Android apps (Waydroid)", "In Android", True)}
# Apps > an app > Content (backend.CONTENTS): WHAT counts as motion for the app
CONTENT_OPTS = [("normal", "Normal"), ("pages", "Pages"), ("moving", "Moving")]
CONTENT_SUB = {"normal": "What counts as motion: scrolling, dragging and fast changes. Everything else gets one full-quality refresh",
               "pages": "For readers. A new page is not motion: one full-quality refresh, a full flash every 6th page. Only real scrolling uses Fluidity",
               "moving": "For games and video. Every change is motion, even slow ones with no finger down. Sharpens once the app pauses"}
CONTENT_NOTE = "Fluidity says how motion is drawn. Content says what counts as motion."
# Keyboard > Typing (spec 006 FR-007a): email and web-address fields
ADDRS = [("off", "Off"), ("suggest", "Suggest"), ("learn", "Suggest & learn")]
ADDR_SUB = {"off": "No suggestions in these fields", "suggest": "Suggestions, but nothing typed there is learned",
            "learn": "Learned like any other field"}
FP_UPDATES = [("automatic", "Automatic"), ("notify", "Notify only"), ("off", "Off")]
FP_UPDATES_SUB = {"automatic": "Flatpak apps for everyone update on their own, about once a day while online",
                  "notify": "Nothing installs by itself; the apps with an update are listed here",
                  "off": "Flatpak apps stay as they are until you update them"}


def fp_updates_sub(mode, pending):
    sub = FP_UPDATES_SUB[mode]
    if mode == "notify" and pending:
        sub = "%d app%s ha%s an update. Update them in your app store" % (pending, "" if pending == 1 else "s", "s" if pending == 1 else "ve")
    return sub


UPDATES = [("automatic", "Automatic"), ("notify", "Notify only"), ("off", "Off")]
UPDATES_SUB = {"automatic": "The system looks for an update by itself and prepares it. It installs the next time you restart",
               "notify": "The system looks for an update and tells you. Nothing downloads until you ask",
               "off": "The system never looks by itself. You can check here"}
UPD_WHY = {"network": "The update server could not be reached", "download": "The update could not be downloaded",
           "stage": "The update could not be prepared. Nothing was changed, and it is tried again later",
           "packages": "Packages you added do not work with the new system yet. Nothing was changed, and it is tried again later",
           "signature": "The download was refused and not installed", "serial": "The download was refused and not installed",
           "wrong-channel": "The download was refused and not installed", "malformed": "The download was refused and not installed",
           "sha256": "The download was refused and not installed", "size": "The download was refused and not installed",
           "receive": "The download was refused and not installed",
           "no-stream": "This update has nothing to download yet"}


def upd_size(n):
    """a download size: "380 MB", "4.3 MB", "900 KB" """
    try:
        n = int(n)
    except (TypeError, ValueError):
        return ""
    if n < 1e6:
        return "%d KB" % max(1, round(n / 1e3))
    if n < 1e7:
        return "%.1f MB" % (n / 1e6)
    return _gb(n)


def upd_short(res):
    """the room missing for the update ("1.5 GB"), "" when there is enough or it is not known"""
    try:
        k = int(res.get("short_kib") or 0)
    except ValueError:
        return ""
    return upd_size(k * 1024) if k > 0 else ""


def upd_load(res):
    """what the update downloads: the system's steps (none when it is here already) and the added packages"""
    n = 0
    for key in ("bytes", "package_bytes") if res.get("path") in ("deltas", "full") else ("package_bytes",):
        try:
            n += int(res.get(key) or 0)
        except ValueError:
            pass
    return upd_size(n) if n else ""


def needs_room(res):
    """the update waits for room the person has to make"""
    return (res.get("result") == "failed" and res.get("reason") == "no-room") or \
        (res.get("result") == "available" and bool(upd_short(res)))


def upd_when(at, now=None):
    """the time of a check: "today at 14:05", else "3 Dec at 14:05" """
    try:
        t = int(at)
    except (TypeError, ValueError):
        return ""
    day = time.strftime("%Y-%m-%d", time.localtime(t))
    if day == time.strftime("%Y-%m-%d", time.localtime(now)):
        return time.strftime("today at %H:%M", time.localtime(t))
    return time.strftime("%-d %b at %H:%M", time.localtime(t))


def upd_status(up, busy, now=None):
    """the System update section's status row: (words, detail) in plain words from the last result"""
    if busy:
        return ("Looking for an update…" if busy == "check" else "Downloading the update…", "This can take a few minutes")
    res = up["res"] if up else {}
    if not res.get("result"):
        return ("Not checked yet", "")
    last = "Last checked " + upd_when(res.get("at"), now)
    r, why = res["result"], res.get("reason", "")
    if r == "staged" and not up.get("staged"):         # applied since (a restart): nothing is waiting any more
        r, why = "up-to-date", "current"
    if r == "up-to-date" and why == "staged" and not up.get("staged"):
        why = "current"
    if r == "up-to-date":
        return ("Your system is up to date", last)
    if needs_room(res):
        short = upd_short(res)
        return ("This update needs %s more space" % short if short else "This update needs more space",
                "Remove files or apps you don’t need, then check again. Nothing was changed. " + last)
    if r == "available":
        size = upd_load(res)
        return ("An update is available", last + (" · Download size " + size if size else ""))
    if r == "staged":
        return ("The update is ready", last)
    if r == "waiting":
        big = upd_load(res) if why != "kernel" else ""       # kernel: already received
        return ("The update is waiting", {"metered": "The connection is metered", "battery": "The battery is low",
                                          "kernel": "It waits for a newer kernel"}.get(why, "Not now")
                + (" · Download size " + big if big else ""))
    if r == "unavailable":                              # boot: exit 11, no target marker or no published channel
        return ("No updates are published for this device yet", last)
    if r == "skipped" and why == "declined":
        return ("You chose not to install this update", "You can still download it. " + last)
    if r == "skipped":
        return ("The new version did not start", "The device went back to the one before. This update is not tried again. " + last)
    if r == "failed":
        return ("The last check did not work" if why in ("network", "no-stream") else "The update was not installed",
                UPD_WHY.get(why, "Something went wrong. Nothing was changed") + ". " + last)
    return ("Not checked yet", "")


RESTORE_GONE = "An old restore point was removed to make room. Your files and apps were not touched."


def restore_point(ui, be, add):
    """Storage > Restore point (spec 021 FR-008): the system before the last update, going back to it, removing it"""
    rp = be.upd.get("restore") if be.upd else None
    if not rp:
        return
    size = upd_size(rp["bytes"]) if rp["bytes"] else ""
    add(B.Head("Restore point"))
    add(B.Item("From " + rp["day"], "The system, your added packages and settings as they were then. Your files are not part of it.",
               icon="history", val=size or None))
    if rp["usable"]:
        add(B.Item("Go back to " + rp["day"], "Packages and system settings you changed since then are undone. "
                   "Your files stay as they are now.", act="Go back", act_fn=ui.sheet_restore_back))
    if not rp["pinned"]:
        add(B.Item("Remove it", ("Frees " + size + ". " if size else "") + "The next update makes a new one",
                   act="Remove", act_fn=ui.sheet_restore_remove))


def system_update(ui, be, add):
    """About > System update (spec 021, GlassineOS/boot spec 014 FR-022): the system and its date, the last
    check, a check now, the prepared update with Restart to update and Don't install, and the policy"""
    up = be.upd
    if up is None:                                      # this system has no system updates
        return
    busy = be.upd_busy
    add(B.Head("System update"))
    ver = up["version"] or "–"
    add(B.KV("System", ver))
    if up["since"]:
        add(B.KV("Installed", up["since"]))
    words, detail = upd_status(up, busy)
    res = up["res"]
    if up["staged"]:
        v = up["staged_version"]
        soft = up["restart"] == "soft"
        add(B.Item("Update ready" + (" (" + v + ")" if v else ""),
                   "Restart to install it. " + ("The apps close and the system starts again." if soft
                                                else "The device restarts."),
                   icon="system_update", act="Restart to update", act_fn=be.upd_restart, primary=True))
        add(B.Item("Not now", "Removes the prepared update. You can get it again later",
                   act="Don't install", act_fn=be.upd_drop))
    add(B.Item(words, detail, icon="refresh", act="Check now", act_fn=be.upd_check, act_off=bool(busy)))
    if res.get("restore_removed"):                         # also when the update failed after all
        add(B.Note(RESTORE_GONE))
    if needs_room(res) and not busy:
        add(B.Item("Make room", "See what takes the space", icon="hard_drive", act="Storage", act_fn=lambda: ui.go("storage")))
    elif (res.get("result") == "available" or (res.get("result") == "skipped" and res.get("reason") == "declined")) \
            and not up["staged"] and not busy:
        add(B.Item("Download and prepare it", "It installs the next time you restart", icon="download",
                   act="Download", act_fn=be.upd_install))
    add(B.Segments("Updates", UPDATES_SUB[be.upd_mode], UPDATES, be.upd_mode, be.set_upd_mode))

AHEADS = [("predict", "Predict"), ("run", "Early"), ("off", "After read")]
AHEAD_SUB = {"predict": "Sway draws so its frame lands just before the panel needs it",
             "run": "Sway draws the next frame as soon as one arrives",
             "off": "Sway draws after the panel took its frame. Less GPU contention"}
# an app's render profile (glassine-app-render, levers L1, L6)
RENDERS = [("gpu", "GPU"), ("short", "GPU, short jobs"), ("l3", "GPU, chunked"), ("cpu", "CPU")]
RENDER_SUB = {"gpu": "The graphics chip, as the desktop",
              "short": "The graphics chip, never chunked, even when chunking is on for all apps",
              "l3": "The graphics chip in small chunks: the panel keeps up beside a heavy game, the app runs a little slower",
              "cpu": "The processor: about one core while the app draws"}
RENDER_NOTE = "Changes apply the next time the app starts. Apps started from a terminal keep the default."
PROFS = [("saver", "Power saver"), ("balanced", "Balanced"), ("performance", "Performance")]
PROF_SUB = {"saver": "Slower memory, no touch boost. Least drain, heavy apps may stutter",
            "balanced": "Memory follows the processor: fast when used, slow while reading",
            "performance": "Memory always at full speed. Fastest, drains quickest"}
HIB_STEPS = [(60, "1 h"), (360, "6 h"), (1440, "1 day"), (4320, "3 days"), (10080, "1 week"), (0, "Never")]


def hib_label(n):
    """minutes -> whole days, else whole hours, else minutes"""
    if n % 1440 == 0:
        return "1 day" if n == 1440 else "%d days" % (n // 1440)
    if n % 60 == 0:
        return "%d h" % (n // 60)
    return "%d min" % n


def hib_steps(cur):
    """HIB_STEPS, with a value set by hand as one more step at its place by minutes (Never stays last)"""
    if cur <= 0 or cur in dict(HIB_STEPS):
        return HIB_STEPS
    steps = [s for s in HIB_STEPS if 0 < s[0] < cur] + [(cur, hib_label(cur))]
    return steps + [s for s in HIB_STEPS if s[0] > cur] + [HIB_STEPS[-1]]


PKEYS = [("suspend", "Sleep", "The page stays on screen, a press wakes it"), ("ignore", "Nothing", "The key is ignored")]
# Gestures: the actions a swipe can run ("#" = a group head on the pick page)
GA = [("nothing", "Nothing", "The swipe is ignored"), ("refresh", "Full refresh", "Flashes the panel to clear ghosting"),
      ("#", "Screens", ""),
      ("screen-next", "Next screen", "Shows the screen to the right"),
      ("screen-prev", "Previous screen", "Shows the screen to the left"),
      ("move-next", "Window to next screen", "Moves the window under your fingers and follows it"),
      ("move-prev", "Window to previous screen", "Moves the window under your fingers and follows it"),
      ("overview", "Overview", "Opens the screen switcher"),
      ("#", "Window", ""),
      ("minimize", "Minimize window", "Hides it until you reopen it. An immersive window leaves immersive first"),
      ("fullscreen", "Immersive", "The window covers the whole screen, the top bar too"),
      ("unfullscreen", "Leave immersive", "Brings the top bar and the other windows of the screen back"),
      ("show-bar", "Show bar", "The top bar over an immersive app for a few seconds"),
      ("swap", "Swap tiled windows", "Trades places with its neighbour"),
      ("close", "Close app", "Closes the window under your fingers"),
      ("#", "Keys", ""),
      ("page-up", "Page up", "Scrolls the window under your fingers up a page"),
      ("page-down", "Page down", "Scrolls the window under your fingers down a page"),
      ("#", "Open", ""),
      ("home", "Home", "Shows or hides Home"), ("quick", "Quick settings", "The quick settings popup"),
      ("notices", "Notifications", "Your notices")]
GA_NAME = {a: n for a, n, _ in GA if a != "#"}
# a two-finger tap: a right click first, then what a swipe can do
GT = [("right-click", "Right click", "Opens the menu an app shows on a mouse right click")] + \
     [(a, n, "The tap is ignored" if a == "nothing" else s) for a, n, s in GA]
GA_NAME["right-click"] = "Right click"
GDIRS = [("up", "Up", "swipe_up"), ("down", "Down", "swipe_down"), ("left", "Left", "swipe_left"), ("right", "Right", "swipe_right")]
# the edge swipes (spec 001 FR-060): a finger from that edge inward; the icon the way it moves
GEDGES = [("top", "Top edge", "swipe_down"), ("bottom", "Bottom edge", "swipe_up"),
          ("left", "Left edge", "swipe_right"), ("right", "Right edge", "swipe_left")]
# an app's preferred mode (FR-063)
APP_MODES = [("tiled", "Tiled"), ("immersive", "Immersive")]
APP_MODE_SUB = {"tiled": "Its windows open in a tile of the screen, under the top bar",
                "immersive": "Its windows open over the whole screen, the top bar too; its dialogs stay as they are"}


def top_of(page):
    """the tab a page is under (a section's sub-page, "light#1": its topic's)"""
    page = page.split("#")[0]
    while page in PARENT:
        page = PARENT[page]
    return page


def city_name(c):
    return c.split("/")[-1].replace("_", " ")


class Page:
    def __init__(self, title, blocks, back=None, refresh=False):
        self.title, self.blocks, self.back, self.refresh = title, blocks, back, refresh


def hm(x):
    """hours (may be <0 or >24) -> HH:MM"""
    m = round(x * 60) % (24 * 60)
    return "%02d:%02d" % (m // 60, m % 60)


def sgn(v):
    return "±0" if v == 0 else "+%d" % v if v > 0 else "−%d" % -v


def phase(be, x):
    """the design's phase line for the hour x"""
    f = be.f_day(x)
    rise, set_ = be.sun
    if f == 0:
        return "Night since %s" % hm(set_ + 0.75) if x > 12 else "Night until %s" % hm(rise - 0.75)
    return "Day" if f == 1 else "Morning, brightening" if x < 12 else "Evening, dimming"


# Pen (spec 023): the default ink where no app or ink area sets a brush (backend.PEN_*)
PEN_OPTS = [("pen", "Pen"), ("brush", "Brush"), ("charcoal", "Charcoal"), ("calligraphy", "Calligraphy")]
PEN_SUB = {"pen": "A hard, round line, thinner when you press lightly",
           "brush": "A fine point that swells and fades out, as a brush's hairs touch and leave the paper",
           "charcoal": "A grainy line with a soft, speckled edge",
           "calligraphy": "A flat nib: thick across it, thin along it"}
PEN_WIDTHS = [(round(v / 10, 1), "%.1f mm" % (v / 10)) for v in list(range(4, 13)) + [14, 16, 18, 20]]
PEN_SOFT = [(20, "Firm"), (50, "Medium"), (80, "Soft")]
PEN_SOFT_SUB = {20: "A crisp edge with a little fade", 50: "The edge fades over half the line", 80: "Mostly fade: a spray-like line"}
PEN_DENSITIES = [(v, "%d %%" % v) for v in range(20, 101, 10)]
PEN_NIBS = [(20, "Broad"), (35, "Medium"), (60, "Round")]
PEN_NIB_SUB = {20: "A wide, flat nib: the line along it is a fifth as thick", 35: "A flat nib: a third",
               60: "A nearly round nib: little contrast"}
PEN_ANGLES = [(a, "%d°" % a) for a in range(0, 180, 15)]
PEN_PPM = 4.5                    # design px per mm without a measured display: the Note Air's panel (9 px/mm at factor 2)


def snap(opts, v):
    """the option value nearest to v (the file may hold any number)"""
    return min((o[0] for o in opts), key=lambda x: abs(x - v))


def pen_summary(pen):
    """Appearance's row for the page: the kind and the width"""
    return "%s · %.1f mm" % (dict(PEN_OPTS)[pen["kind"]], pen["width"])


def choice(ui, label, sub, opts, cur, set_fn, icon=None, title=None, key=None):
    """the design's CH: a row with the current choice (wide: on the right; below
    360 px: in the sub line) that opens its options as a page. opts [(value,
    text, sub)], value "#": a group head"""
    v = next((t for x, t, _ in opts if x == cur), str(cur))
    if ui.L.cw < 360:
        it = B.Item(label, (sub + ": " + v) if sub else v, icon=icon, chev=True, sum_txt=v)
    else:
        it = B.Item(label, sub, icon=icon, val=v, chev=True, sum_txt=v)
    it.fn = lambda: ui.open_pick(title or label, opts, cur, set_fn)
    it.pick_key = key
    return it


def rng(lo, hi):
    return [(v, "%d %%" % v) for v in range(0, 101, 10) if lo < v < hi]


def global_dither(be):
    """the E-ink page's picker value: "off" or the pattern"""
    return be.dpat if be.dither else "off"


def set_global_dither(be, v):
    if v == "off":
        be.set_dither(False)
        return
    if v != be.dpat:
        be.set_dpat(v)
    if not be.dither:
        be.set_dither(True)


def idle_txt(ms):
    return "%g s" % (ms / 1000) if ms >= 1000 else "%d ms" % ms


def app_own(ui, a, key, differs):
    """an "Own ..." row is on when the value differs from the default or was just turned on"""
    return differs or (a["id"], key) in ui.own


def app_changes(ui, a):
    """how many of an app's settings are its own"""
    return sum((a["fluid"] is not None, app_content(a) != "normal", bool(a.get("dither")),
                a.get("render", "gpu") != "gpu", a["freeze"] != "auto", a.get("mode", "tiled") != "tiled"))


def app_summary(ui, a):
    """an app row's sub line (the design's ovTxt)"""
    n = app_changes(ui, a)
    return ("1 setting changed" if n == 1 else "%d settings changed" % n) if n else "Follows the defaults"


def build(ui, be):
    """the page for ui.page; a section's sub-page ("eink#1") builds its topic
    (app.fit shows the one section)"""
    p = ui.page.split("#")[0]
    back = PARENT.get(p)
    bl = []
    add = bl.append
    title = ""

    if p in accounts.PAGES:                     # Accounts (spec 014)
        return accounts.build(ui, p)

    if p in packages.PAGES:                     # Apps > Packages
        title, blabel, back, bl = packages.build(ui, p)
        pg = Page(title, bl, back=back, refresh=False)
        pg.back_label = blabel
        return pg

    if p == "wifi":
        title = "Wi-Fi"
        add(B.Toggle("Wi-Fi", "Switching…" if be.wifi_busy else "Radio on" if be.wifi else "Radio off", be.wifi,
                     lambda: be.set_wifi(not be.wifi)))
        if be.wifi:
            add(B.Head("Networks", ("Scanned at %s, strongest first" % be.scan_at) if be.scan_at else "Scanning…"))
            nets = sorted(be.nets, key=lambda n: (n["ssid"] != be.conn, -n["sig"], n["ssid"].lower()))
            for n in nets:
                c = n["ssid"] == be.conn
                add(B.Item(n["ssid"], "Connected" if c else "Saved" if n["known"] else "Secured" if n["lock"] else "Open",
                           icon=SIG[n["sig"]], lock=n["lock"], bold=c, chev=True, fn=(lambda n=n: ui.open_net(n))))
            if not be.nets and be.scan_at:
                add(B.Note("No networks found. Tap Refresh to scan again."))
        else:
            add(B.Note("Turn Wi-Fi on to scan for networks."))

    elif p == "wifi-net":
        n = ui.net_obj(be)
        title = ui.net or ""
        if n:
            c = n["ssid"] == be.conn
            info = ui.net_info
            add(B.Head("Status"))
            add(B.KV("Connection", "Connected" if c else "Saved, not connected"))
            add(B.KV("Security", n["sec"]))
            add(B.KV("Signal", SIG_TXT[n["sig"]]))
            if c:
                add(B.KV("IP address", info.get("ip") or "–"))
                add(B.KV("MAC address", info.get("mac") or "–"))
            add(B.Toggle("Connect automatically", "When this network is in range", info.get("auto", True),
                         lambda: ui.set_net_auto(not info.get("auto", True))))
            if not c:
                add(B.Button("Connect", "wifi", True, lambda: ui.connect(n["ssid"])))
            add(B.Button("Forget network", "delete", False, lambda: ui.sheet_forget_net()))

    elif p == "wifi-new":
        n = ui.net_obj(be)
        title = ui.net or ""
        add(B.Head("Secured network", "WPA Enterprise" if ui.eap else n["sec"] if n else ""))
        if ui.asked:                                    # from glassine-nm-agent's notice
            add(B.Note("The network refused the saved login, or none is saved. Connect stores the new one."
                       if ui.eap else "The network refused the saved password, or none is saved. Connect stores the new one."))
        hint = "Type here"
        if ui.eap:
            add(B.Field("User name", ui.user, "" if ui.user or ui.fld != "user" else hint,
                        caret=ui.fld == "user", on=lambda: ui.focus("user")))
        add(B.Field("Password", ui.pw if ui.show_pw else "•" * len(ui.pw), "" if ui.pw or ui.fld != "pw" else hint,
                    caret=not ui.eap or ui.fld == "pw", on=(lambda: ui.focus("pw")) if ui.eap else None))
        add(B.Toggle("Show password", "", ui.show_pw, ui.flip_show_pw))
        add(B.Button("Connect", "wifi", True, lambda: ui.connect(ui.net, ui.pw, ui.user if ui.eap else None),
                     disabled=not ui.secret_ok()))

    elif p == "admin-auth":
        a = ui.auth or {}
        title = "Password"
        # the field first: in a small window the keyboard leaves room for little else
        add(B.Field(a.get("why") or "Administrator password", ui.pw if ui.show_pw else "•" * len(ui.pw),
                    "" if ui.pw else "Type here", caret=True))
        add(B.Button("Checking…" if a.get("busy") else "Continue", "key", True, ui.auth_submit, disabled=a.get("busy") or not ui.pw))
        add(B.Note(a.get("err") or "Enter an administrator’s password. It stays valid for 5 minutes."))
        add(B.Toggle("Show password", "", ui.show_pw, ui.flip_show_pw))

    elif p == "bt":
        title = "Bluetooth"
        add(B.Toggle("Bluetooth", "Switching…" if be.bt_busy and not be.bt else 'Visible as “%s”' % ui.hostname if be.bt else "Adapter off",
                     be.bt, lambda: be.set_bt(not be.bt)))
        if be.bt:
            add(B.Head("Paired devices"))
            for d in be.devs:
                add(B.Item(d["name"], "Connected" if d["conn"] else "Not connected", icon=d["icon"], bold=d["conn"],
                           act="Disconnect" if d["conn"] else "Connect", primary=not d["conn"],
                           act_fn=(lambda d=d: be.dev_connect(d["id"], not d["conn"])), chev=True,
                           fn=(lambda d=d: ui.go("bt-dev", dev=d["id"]))))
            if not be.devs:
                add(B.Note("No paired devices."))
            add(B.Button("Add device", "add", False, lambda: ui.go("bt-add")))

    elif p == "bt-dev":
        d = next((x for x in be.devs if x["id"] == ui.dev), None)
        title = d["name"] if d else ""
        if d:
            add(B.Head("Device"))
            add(B.KV("Type", d["type"]))
            add(B.KV("Address", d["addr"]))
            add(B.KV("Status", "Connected" if d["conn"] else "Not connected"))
            if d["conn"] and d.get("battery") is not None:
                add(B.KV("Battery", "%d %%" % d["battery"]))
            add(B.Toggle("Connect automatically", "When the device is turned on", d.get("trusted", True),
                         lambda: be.set_trusted(d["id"], not d.get("trusted", True))))
            add(B.Button("Forget device", "delete", False, lambda: ui.sheet_forget_dev(d)))

    elif p == "bt-add":
        title = "Add device"
        add(B.Head("Nearby", "Scanning…" if be.bt_busy else ("Scanned at %s" % be.bt_scan_at) if be.bt_scan_at else ""))
        for d in be.near:
            add(B.Item(d["name"], d["type"], icon=d["icon"], act="Pair", act_fn=(lambda d=d: ui.pair(d)),
                       fn=(lambda d=d: ui.pair(d))))
        if not be.near and not be.bt_busy:
            add(B.Note("No devices found. Put the device in pairing mode, then tap Refresh."))
        elif be.near:
            add(B.Note("Put the device in pairing mode, then tap Refresh if it is missing."))

    elif p == "sound":
        title = "Sound"
        if not be.sound_ok:
            add(B.Note("No sound output (PipeWire is not running)."))
        add(B.Slider("Volume", be.vol, be.set_vol))
        add(B.Toggle("Mute", "Silences all output", be.mute, lambda: be.set_mute(not be.mute)))
        add(B.Head("Output"))
        for o in be.outs[:4]:
            add(B.Radio(o["name"], o["sub"], o["id"] == be.out, (lambda o=o: be.set_out(o["id"])), disabled=not o.get("ok", True)))
        if not be.outs:
            add(B.Note("No outputs found."))
        add(B.Head("Input"))
        add(B.Slider("Microphone", be.mic, be.set_mic))

    elif p == "light":
        title = "Light"
        nar = ui.L.narrow
        add(B.Toggle("Managed light" if nar else "Managed brightness & warmth",
                     "" if nar else "Follows the time of day" if be.managed else "Set by hand",
                     be.managed, lambda: be.set_managed(not be.managed)))
        if be.managed:
            x = be.now_hour()
            lim = be.lim
            day = [be.sched(i + 0.5) for i in range(24)]
            add(B.Head("Today", phase(be, x), inline=True))    # the curve draws its own title
            add(B.Curve("Today", phase(be, x), [
                ("Brightness", "%d–%d %%" % (lim["b_min"], lim["b_max"]), [d[0] for d in day]),
                ("Warmth", "%d–%d %%" % (lim["w_min"], lim["w_max"]), [d[1] for d in day])], x))
            sb, sw = be.sched(x)
            cb, cw = be.cur_light()
            add(B.Head("Now", "Shifts the schedule up or down"))
            for label, k, sv, cur in (("Brightness", "b", sb, cb), ("Warmth", "w", sw, cw)):
                v = be.off[k]
                add(B.Offset(label, "Schedule %d %%" % sv + (" · " + sgn(v) if v else ""), "%d %%" % cur, v,
                             (lambda v, k=k: be.set_light_off(k, v))))
            add(B.Head("Schedule", "Follows the sun in " + city_name(be.zone[1]) if be.located else "No location for this time zone"))
            add(B.Item("Range & schedule", "Brightness %d–%d %% · warmth %d–%d %%" % (lim["b_min"], lim["b_max"], lim["w_min"], lim["w_max"]),
                       chev=True, fn=lambda: ui.go("light-range")))
        else:
            add(B.Head("Front light"))
            add(B.Slider("Brightness", be.light, lambda v: be.set_light(light=v)))
            add(B.Slider("Warmth", be.warm, lambda v: be.set_light(warm=v)))

    elif p == "light-range":
        title = "Range & schedule"
        lim = be.lim
        add(B.Head("Brightness"))
        add(B.Stepper("At night", "Lowest, after dark", rng(-1, lim["b_max"]), lim["b_min"], lambda v: be.set_light_lim("b_min", v)))
        add(B.Stepper("By day", "Highest, at midday", rng(lim["b_min"], 101), lim["b_max"], lambda v: be.set_light_lim("b_max", v)))
        add(B.Head("Warmth"))
        add(B.Stepper("By day", "Coolest, at midday", rng(-1, lim["w_max"]), lim["w_min"], lambda v: be.set_light_lim("w_min", v)))
        add(B.Stepper("At night", "Warmest, after dark", rng(lim["w_min"], 101), lim["w_max"], lambda v: be.set_light_lim("w_max", v)))
        zone = "%s / %s" % (be.zone[0], city_name(be.zone[1]))
        rise, set_ = be.sun
        if be.located:
            add(B.Note("Day runs from sunrise (%s) to sunset (%s) in %s, with a 90-minute fade at each end." % (hm(rise), hm(set_), zone)))
        else:
            add(B.Note("The time zone %s has no location, so day runs from %s to %s, with a 90-minute fade at each end."
                       % (zone, hm(rise), hm(set_))))

    elif p == "eink":
        title = "E-ink"
        add(B.Head("Motion", "Scrolling, video, games"))
        add(B.Segments("Fluidity", FLUID_SUB[be.fluid], FLUID_OPTS, be.fluid, be.set_fluid))
        add(B.Head("Dithering", "For images and video"))
        cur = global_dither(be)
        add(B.Dither("Pattern", DPAT_SUB[cur], DPATS, cur, lambda v: set_global_dither(be, v)))
        if cur == "dizzy" or any(a.get("dither") == "dizzy" for a in be.apps):
            add(B.Toggle("Dots follow scrolling", "Dizzy: moved content keeps its dots instead of new ones (experimental)",
                         be.dzreuse, lambda: be.set_dzreuse(not be.dzreuse)))
        add(B.Head("Refresh", summary="After %s idle · Anti-ghosting %s" % (idle_txt(be.idle_ms), "on" if be.payback else "off")))
        add(B.Stepper("Idle before full refresh", "Clears ghosting after typing stops",
                      [(150, "150 ms"), (250, "250 ms"), (400, "400 ms"), (600, "600 ms"), (800, "800 ms"),
                       (1000, "1 s"), (1500, "1.5 s"), (2000, "2 s")], be.idle_ms, be.set_idle))
        add(B.Stepper("Wait for animations to settle", "Paints a short transition once, not its first frame",
                      [(0, "Off"), (40, "40 ms"), (70, "70 ms"), (100, "100 ms"), (150, "150 ms")],
                      be.debounce_ms, be.set_debounce))
        if be.debounce_ms:
            add(B.Toggle("Also with the keyboard up", "Letters you type appear a little later",
                         be.debounce_osk, lambda: be.set_debounce_osk(not be.debounce_osk)))
        add(B.Toggle("Soft refresh", "Changes settle into their greys without a black flash; faint traces can stay a little longer",
                     be.soft, lambda: be.set_soft(not be.soft)))
        add(B.Toggle("Anti-ghosting", "Predicts and cancels the ghosting fast paints leave",
                     be.payback, lambda: be.set_payback(not be.payback)))
        add(B.Toggle("Rail hammer", "Black and white get a little extra drive when they land: less ghosting while scrolling",
                     be.hammer, lambda: be.set_hammer(not be.hammer)))
        add(B.Head("Advanced"))
        add(B.Segments("Colours to grey", GREY_SUB[be.grey], GREYS, be.grey, be.set_grey))
        add(B.Toggle("Mouse pointer", "Shows the pointer of a mouse or touchpad on the panel (the pen and touch hide it)",
                     be.pointer, lambda: be.set_pointer(not be.pointer)))
        add(B.Toggle("Full CPU speed while scrolling", "The CPU stays at its top clock while a scroll glides on: a little smoother (24 instead of 22 fps), more power",
                     be.boost_run, lambda: be.set_boost_run(not be.boost_run)))
        add(B.Segments("Next frame", AHEAD_SUB.get(be.ahead, ""), AHEADS, be.ahead, be.set_ahead))
        add(B.Head("Rendering"))
        add(B.Toggle("Panel on the GPU", "Graphics chip draws the panel; less CPU", be.gpu_panel,
                     lambda: be.set_gpu_panel(not be.gpu_panel)))
        armed = be.desk_is_armed()
        if armed:
            apps = [ui.app_name(a) for a in be.desk_closes]
            sub = "Tap again to restart. " + ("Closes " + ", ".join(apps) if apps else "No apps open")
        elif be.gpu_fallback and be.gpu_desk:
            sub = "On the CPU since a GPU crash at %s. Back on the GPU after a reboot" % be.gpu_fallback
        else:
            sub = "Apps use the graphics chip. Restarts the desktop"
        # armed or not is decided at the tap (a stale page must not switch on one tap)
        add(B.Toggle("Desktop on the GPU", sub, be.gpu_desk,
                     lambda: be.set_gpu_desk(not be.gpu_desk) if be.desk_is_armed() else be.arm_desk(),
                     armed=armed, sub_ink=not armed and bool(be.gpu_fallback) and be.gpu_desk))
        nr = sum(1 for a in be.apps if a.get("render", "gpu") != "gpu")
        add(B.Item("Apps' drawing", ("%d app%s not on the plain GPU" % (nr, "" if nr == 1 else "s")) if nr else "All on the GPU",
                   chev=True, fn=lambda: ui.go("render-apps")))

    elif p == "render-apps":
        title = "Drawing"
        add(B.Note(RENDER_NOTE))
        for a in be.apps:
            if a.get("desk"):
                r = a.get("render", "gpu")
                add(B.Segments(a["name"], RENDER_SUB[r], RENDERS, r, lambda v, a=a: be.set_app_render(a["id"], v)))

    elif p == "origins":
        title = "App sources"
        for label, icon, means, upd, can in ORIGINS.values():
            add(B.Item(label, means + (" · updates " + upd.lower() if can else " · can’t be removed"), icon=icon))

    elif p == "apps":
        title = "Apps"
        shown = [a for a in be.apps if not a.get("removed")]
        custom = [a for a in shown if be.customised(a)]
        rest = [a for a in shown if not be.customised(a)]
        newer = {x[0] for x in ui.pk.d.newer}

        def row(a):
            org = be.origin(a)
            origin_label, ic = ORIGINS[org[0]][:2]
            sub = ("Newer than the system · " if org[1] in newer else "") + app_summary(ui, a)
            if ui.L.cw < 380:                   # no room for the pill: the word leads the line
                sub = origin_label + " · " + sub
            return B.Item(a["name"], sub, icon=a["icon"], chev=True, frame=True, fn=lambda a=a: ui.go("app", app=a["id"]),
                          badge=(origin_label, ic))
        # Packages at the top of Apps, the Apps tab stays lit
        add(B.Item("Packages", "Alpine packages, also software without a store page", icon="deployed_code", chev=True,
                   fn=lambda: ui.go("packages"), sum_txt="Packages"))
        add(B.Segments("Flatpak updates", fp_updates_sub(be.fp_updates, be.fp_pending), FP_UPDATES, be.fp_updates, be.set_fp_updates))
        add(B.Item("Where apps come from", " · ".join(o[0] for o in ORIGINS.values()), icon="help", chev=True,
                   fn=lambda: ui.go("origins")))
        if custom:
            add(B.Head("Customised", list_=True))
            bl.extend(row(a) for a in custom)
        if rest:
            add(B.Head("All apps", "%d installed" % len(shown), list_=True))
            bl.extend(row(a) for a in rest)
        if not be.apps:
            add(B.Note("No apps found."))

    elif p == "app":
        a = be.app(ui.app)
        title = a["name"] if a else "Apps"
        if not a:                               # removed, and the list was read again
            add(B.Note("This app has been removed."))
        if a:
            st = packages.status_block(ui.pk.d)
            if st:
                add(st)
            def toggle_own(key, differs, off):
                """an Own row: off puts the default back; on shows the control, the value still the default"""
                def fn():
                    if app_own(ui, a, key, differs):
                        ui.own.discard((a["id"], key))
                        off()
                    else:
                        ui.own.add((a["id"], key))
                    ui.redraw()
                return fn
            own_f, ct = a["fluid"], app_content(a)
            dflt = dict(FLUID_OPTS)[be.fluid]
            gd, dp = global_dither(be), a.get("dither")
            gname = "Off" if gd == "off" else dict(DPATS)[gd]
            add(B.Head("E-ink", as_row="Own fluidity %s · Own dithering %s" % (
                "on · " + dict(FLUID_OPTS)[own_f] if own_f else "off", "on · " + dict(DPATS).get(dp, dp) if dp else "off")))
            # Own fluidity: on starts as a copy of the default
            add(B.Toggle("Own fluidity", "Default is " + dflt if own_f else "Follows the default: " + dflt, bool(own_f),
                         lambda: be.set_app_fluid(a["id"], None if own_f else be.fluid)))
            if own_f:
                add(B.Segments("Fluidity", FLUID_SUB[own_f], FLUID_OPTS, own_f, lambda v: be.set_app_fluid(a["id"], v)))
            # Own dithering: on starts from the global pattern (Blue when that is
            # Off: starting at the default would change nothing)
            add(B.Toggle("Own dithering", "Default is " + gname if dp else "Follows the default: " + gname, bool(dp),
                         lambda: be.set_app_dither(a["id"], None if dp else gd if gd != "off" else "blue")))
            if dp:
                add(B.Dither("Pattern", DPAT_SUB.get(dp, ""), DPATS, dp, lambda v: be.set_app_dither(a["id"], v)))
            # Content: motion=always (a slow scene in a game fell back to
            # full refreshes) or pages=on (KOReader); one choice since
            # they contradict
            add(B.Segments("Content", CONTENT_SUB[ct], CONTENT_OPTS, ct, lambda v: be.set_app_content(a["id"], v)))
            calm = (a["fluid"] or be.fluid) == "calm"
            add(B.Note(CONTENT_NOTE + (" With Calm, motion is drawn in full quality anyway, so Moving changes little." if calm and ct == "moving" else "")))
            if a.get("desk"):
                r = a.get("render", "gpu")
                on = app_own(ui, a, "render", r != "gpu")
                add(B.Head("Rendering"))
                add(B.Toggle("Own rendering", "Default is GPU" if on else "Follows the default: GPU", on,
                             toggle_own("render", r != "gpu", lambda: be.set_app_render(a["id"], "gpu"))))
                if on:
                    add(B.Segments("Draws with", RENDER_SUB[r], RENDERS, r, lambda v: be.set_app_render(a["id"], v)))
                add(B.Note(RENDER_NOTE))
            if a.get("desk"):
                m = a.get("mode", "tiled")
                add(B.Head("Window"))
                add(B.Segments("Opens", APP_MODE_SUB[m], APP_MODES, m, lambda v: be.set_app_mode(a["id"], v)))
            if a["proc"]:
                on = app_own(ui, a, "freeze", a["freeze"] != "auto")
                add(B.Head("Background"))
                add(B.Toggle("Own freezing", "Default is Auto" if on else "Follows the default: Auto", on,
                             toggle_own("freeze", a["freeze"] != "auto", lambda: be.set_app_freeze(a["id"], "auto"))))
                if on:
                    add(B.Segments("Freeze in background", FREEZE_SUB[a["freeze"]], FREEZES, a["freeze"],
                                   lambda v: be.set_app_freeze(a["id"], v)))
            if a.get("desk"):
                add(B.Head("Home"))
                add(B.Toggle("Favourite", "Listed under Favourite apps on Home", a["fav"],
                             lambda: be.set_fav(a["id"], not a["fav"])))

                def reset():
                    be.reset_app(a["id"])
                    if a["fav"]:
                        be.set_fav(a["id"], False)
                    ui.own -= {k for k in ui.own if k[0] == a["id"]}
                add(B.Item("Reset to defaults", "Clear every setting for this app", act="Reset", act_fn=reset,
                           act_off=not (be.customised(a) or a["fav"])))
                org = be.origin(a)
                origin_label, _ic, means, upd, can = ORIGINS[org[0]]
                gone = a.get("removed")
                add(B.Head("Source", summary="%s · %s%s" % (origin_label, org[1], " · removed" if gone else "")))
                add(B.KV("Comes from", origin_label + " · " + means))
                add(B.KV("App id" if org[0] in ("flatpak", "android") else "Package", org[1]))
                if org[2]:
                    add(B.KV("Pack", org[2]))
                add(B.KV("Updates", upd))
                running = ui.pk.d.run is not None
                if gone:
                    add(B.KV("Status", "Removed"))
                else:
                    add(B.Item("Remove " + a["name"], "Runs the tablet; can’t be removed" if not can else packages.BUSY if running
                               else "Shows what goes with it before anything changes", act="Remove",
                               act_fn=ui.pk.ask("uninstall", a["id"]) if can else None, act_off=not can or running))

    elif p == "power":
        title = "Power & sleep"
        bt = be.batt
        add(B.Head("Battery", ("Read at %s" % be.batt_at) if be.batt_at else ""))
        if bt["pct"] >= 0:
            add(B.Meter("%d %%" % bt["pct"], bt["status"], bt.get("health", ""), bt["pct"]))
        else:
            add(B.Note("No battery found."))
        add(B.Head("Power mode"))
        if be.prof_ok:
            add(B.Segments("Profile", PROF_SUB.get(be.prof, ""), PROFS, be.prof, be.set_prof))
        else:
            add(B.Note("This system image has no memory-speed control, so it always runs at full speed."))
        add(B.Head("Buttons & cover"))
        add(choice(ui, "Power key", "A short press", PKEYS, be.pkey, lambda v: be.set_power("pkey", v), key="pkey"))
        add(B.Toggle("Sleep when the cover closes", "", be.cover, lambda: be.set_power("cover", not be.cover)))
        add(B.Head("Timers"))
        add(B.Stepper("Sleep after", "Without a touch or key press",
                      [(0, "Never"), (1, "1 min"), (2, "2 min"), (5, "5 min"), (10, "10 min"), (15, "15 min"), (30, "30 min"), (60, "1 h")],
                      be.sleep, lambda v: be.set_power("sleep", v)))
        add(B.Stepper("Wi-Fi off after", "While asleep",
                      [(0, "At once"), (5, "5 min"), (15, "15 min"), (30, "30 min"), (60, "1 h"), (-1, "Never")],
                      be.wifi_off, lambda v: be.set_power("wifi_off", v)))
        if be.hib_ok:                       # (hibernation set up: backend.hibernate_ready)
            add(B.Stepper("Hibernate after", "While asleep on battery", hib_steps(be.hib_after),
                          be.hib_after, lambda v: be.set_power("hib_after", v)))
            add(B.Note("When the device has slept on battery this long, it saves your session and turns off. "
                       "The power key resumes it."))

    elif p == "keyboard":
        title = "Keyboard"
        add(B.Head("On-screen keyboard layout"))
        add(B.Radio("German", "QWERTZ", be.osk == "german", lambda: be.set_osk("german")))
        add(B.Radio("US English", "QWERTY", be.osk == "us", lambda: be.set_osk("us")))
        layout_dict_note(ui, be, add)
        same = "German" if be.osk == "german" else "US English"
        add(B.Head("Hardware keyboard layout"))
        add(B.Radio("As the on-screen keyboard", same, be.kbd == "", lambda: be.set_kbd("")))
        for code, name, kind in KBD_LAYOUTS:
            add(B.Radio(name, kind, be.kbd == code, lambda code=code: be.set_kbd(code)))
        add(B.Head("Behaviour"))
        add(B.Toggle("Show on text focus", "Opens when a text field is tapped" +
                     ", unless a keyboard is connected", be.osk_auto, lambda: be.set_osk_auto(not be.osk_auto)))
        typing_section(ui, be, add)
        if be.shortcuts:
            add(B.Head("Keyboard shortcuts", "With a connected keyboard"))
            for keys, label in be.shortcuts:
                add(B.KV(label, keys))

    elif p == "kb-langs":
        title = "Languages"
        d = ui.pk.d
        d.ensure()                                      # (the package indexes, read on the first visit)
        running = d.run is not None
        st = packages.status_block(d)
        if st:
            add(st)
        add(B.Note("Suggestions come from every language that is on, in one row, leaning to the language you are "
                   "writing in. A word you pick or type is learned into its language."))
        if not be.kb_dicts():
            add(B.Note("No language that is on has a dictionary, so suggestions come only from learned words. "
                       "Install one below" + (" or turn on an installed one." if be.kb_models else ".")))
        add(B.Head("On the keyboard", list_=True))
        for code, name, n, on in be.kb_lang_rows():     # (the order they are written in)
            add(B.Toggle(name, predict.fmt_words(n), on, lambda code=code: be.toggle_kb_lang(code)))
        if not be.kb_models:
            add(B.Note("No language is installed yet."))
        add(B.Head("Add a language", list_=True))
        more = be.kb_to_add(d.names(predict.MODEL_PKG))
        if not more:
            add(B.Note("No other language in the package lists. Check for updates in Packages to read them again."))
        for code, name, pkg, why in more:
            dl = d.info(pkg).get("dl") if pkg else ""
            fn = ui.pk.ask("install", pkg, done=lambda code=code: be.kb_installed(code)) if pkg else None
            sub = packages.BUSY if running and pkg else ("Download " + dl) if dl else ""
            if why:
                sub = "%s · %s" % (LANG_WHY[why], sub if sub else "Install for suggestions" if pkg else "Not in the package lists")
            add(B.Item(name, sub, act="Install", act_fn=fn, act_off=fn is None))
        add(B.Item("All keyboard languages", "In Packages, where installed ones can also be removed", icon="deployed_code",
                   chev=True, fn=lambda: ui.pk.search_for(predict.MODEL_PKG.rstrip("-"))))

    elif p == "kb-words":
        title = "Words"
        add(B.Note("Words the keyboard learned from your typing, kept on this device only. Hold a word in the "
                   "suggestions to remove it. The folder holds them in a plain text file you can edit."))
        words_section(ui, be, add)

    elif p == "appearance":
        title = "Appearance"
        from .theme import THEMES
        cmp = ui.L.cw < 560 or ui.L.avail < 520         # compact: one row per theme
        tiles = [(tid, NAMES[tid], THEMES[tid], tid == be.theme, (lambda tid=tid: be.set_theme(tid)))
                 for tid in THEMES]
        add(B.Head("Theme", "" if cmp else "The screen refreshes once on change"))
        if cmp:
            bl.extend(B.Themes([x], compact=True) for x in tiles)
        else:
            add(B.Themes(tiles))
        add(B.Note("Applies to the top bar, popups and GTK apps. The screen refreshes once." if cmp else
                   "The theme applies to the top bar, popups and every GTK app."))
        if be.autograph():                              # (their handwriting as a font: spec 022)
            add(B.Head("Font"))
            add(B.Segments("Text font", "The whole desktop in your own handwriting. Autograph grows with what you write"
                           if be.font == "autograph" else "The theme’s own, or Autograph, your handwriting as a font",
                           [("voice", "The theme’s own"), ("autograph", "Autograph")], be.font, ui.set_font))
        size_section(ui, be, add)
        add(B.Head("Rotation", "Auto" if be.rot_auto else "Locked"))
        add(B.Toggle("Auto-rotate", "Follows the sensor. Tap an orientation to lock it" if be.rot_auto else
                     "Locked. The T marks the top of the screen", be.rot_auto, lambda: be.set_rot_auto(not be.rot_auto)))
        add(B.Rotation(be.rot_auto, be.rot_lock, be.rot_now, be.set_rot_lock))
        add(B.Head("Windows"))
        add(B.Toggle("Open apps on their own screen", "An app opened from the drawer gets a new screen" if be.own_ws else
                     "An app opened from the drawer joins the current screen (up to 4 windows)",
                     be.own_ws, lambda: be.set_own_ws(not be.own_ws)))
        add(B.Head("Pen"))
        add(B.Item("Pen", "The default ink of the pen", icon="draw", val=pen_summary(be.pen), chev=True,
                   fn=lambda: ui.go("pen"), sum_txt=pen_summary(be.pen)))
        # displays of unknown size (spec 011; none on a tablet's panel). A section of one
        # link row shows without its head (fit), so a lone display's row says "Screen size"
        if be.screens:
            add(B.Head("Screen size", "For handwriting"))
        for x in be.screens:
            st = ("%s pixels per mm" % outputs.fmt(x["density"])) if x["density"] else "Not measured"
            one = len(be.screens) == 1
            add(B.Item("Screen size" if one else x["name"], "%s · %s" % (x["name"], st) if one else st,
                       chev=True, fn=(lambda x=x: ui.go("screen-size", screen=x["key"]))))

    elif p == "pen":
        title = "Pen"
        pen = be.pen
        d = be.display()
        ppm = d["density"] / d["factor"] if d and d.get("density") and d.get("factor") else PEN_PPM
        add(B.Note("The ink for apps that set no pen of their own, from the next stroke on."))
        add(penink.PenSample(pen, ppm))
        add(penink.PenTray(ui.tryout, pen, ppm))
        add(B.Segments("Kind", PEN_SUB[pen["kind"]], PEN_OPTS, pen["kind"], lambda v: be.set_pen(kind=v)))
        add(B.Stepper("Width", "The line at full pressure", PEN_WIDTHS, pen["width"], lambda v: be.set_pen(width=v)))
        if pen["kind"] == "charcoal":
            sv = snap(PEN_SOFT, pen["soft"])
            add(B.Segments("Softness", PEN_SOFT_SUB[sv], PEN_SOFT, sv, lambda v: be.set_pen(soft=v)))
            add(B.Stepper("Density", "How much of the line is ink: the rest is grain", PEN_DENSITIES,
                          snap(PEN_DENSITIES, pen["density"]), lambda v: be.set_pen(density=v)))
        elif pen["kind"] == "calligraphy":
            nv = snap(PEN_NIBS, pen["nib"])
            add(B.Segments("Nib", PEN_NIB_SUB[nv], PEN_NIBS, nv, lambda v: be.set_pen(nib=v)))
            add(B.Stepper("Angle", "The nib’s slope on the page, from horizontal, rising to the right", PEN_ANGLES,
                          snap(PEN_ANGLES, pen["angle"]), lambda v: be.set_pen(angle=v)))

    elif p == "screen-size":
        x = be.screen(ui.screen)
        title = x["name"] if x else "Screen size"
        if x:
            v = x["density"]
            cur = v or outputs.START
            add(B.Head("Ruler", "Measured" if v else "Not measured"))
            if x["here"]:
                mm, per, card = outputs.ruler(cur, x["scale"], ui.L.cw)
                add(B.Note("Hold a bank card against the screen at the line’s left end, or a ruler at its 0, and make "
                           "the line as long as the card’s long edge." if card else
                           "Hold a ruler against the screen at the line’s 0 and make the line as long as %d cm on it."
                           % round(mm / 10)))
                add(B.Ruler(mm, per, card, lambda d, k=x["key"], cur=cur: be.set_density(k, outputs.step(cur, d))))
            else:
                add(B.Note("Settings is on another display. Move it to %s to measure there, or type the number." % x["name"]))
            edit = ui.ppm_edit
            add(B.Field("Pixels per millimetre", ui.ppm_txt if edit else outputs.fmt(v) if v else "",
                        "Type here" if edit else "", caret=edit, on=ui.focus_ppm))
            if edit:
                add(B.Button("Keep", "check", True, lambda: ui.key("done"), disabled=outputs.parse(ui.ppm_txt) is None))
            add(B.Note(ui.ppm_err or ("About %d pixels per inch. Handwriting uses it on this display." % round(v * 25.4) if v else
                                      "Until it is measured, handwriting assumes a typical size here.")))
            add(B.Button("Forget", "delete", False, lambda k=x["key"]: be.set_density(k, None), disabled=v is None))

    elif p == "gestures":
        title = "Gestures"
        add(choice(ui, "Two-finger tap", "Both fingers down and up together", GT, be.gestures.get((2, "tap"), "right-click"),
                   (lambda v: be.set_gesture(2, "tap", v)), icon="mouse",
                   title="Two fingers · tap", key="g2Tap"))
        for n, lbl in ((3, "Three fingers"), (4, "Four fingers")):
            add(B.Head(lbl))
            for d, dn, icon in GDIRS:
                add(choice(ui, "Swipe " + d, "", GA, be.gestures.get((n, d), "nothing"),
                           (lambda v, n=n, d=d: be.set_gesture(n, d, v)), icon=icon,
                           title=("Swipe " + d) if ui.L.cw < 360 else "%s · %s" % (lbl, d), key="g%d%s" % (n, dn)))
        # one finger from an edge inward (FR-060): an edge set to Nothing leaves its touches to the apps
        add(B.Head("Edges", "One finger from the edge of the screen inward"))
        for e, en, icon in GEDGES:
            add(choice(ui, en, "", GA, be.gestures.get(("edge", e), "nothing"),
                       (lambda v, e=e: be.set_gesture("edge", e, v)), icon=icon,
                       title=en, key="gEdge" + e.capitalize()))

    elif p == "pick" and ui.pick:
        title, back = ui.pick["title"], ui.pick["from"]
        for v, label, sub in ui.pick["opts"]:
            if v == "#":
                add(B.Head(label, sub))
            else:
                add(B.Radio(label, sub, v == ui.pick["cur"], (lambda v=v: ui.picked(v))))

    elif p == "time":
        title = "Date & time"
        add(B.Head("Clock"))
        add(B.Item("Time zone", "%s / %s" % (be.zone[0], city_name(be.zone[1])), chev=True,
                   fn=lambda: ui.go("time-zone", region=be.zone[0])))
        add(B.Toggle("24-hour clock", ui.clock(True) if be.h24 else ui.clock(False), be.h24, lambda: be.set_h24(not be.h24)))
        add(B.Toggle("Network time", ("Last synced " + be.synced) if be.ntp and be.synced else "When online" if be.ntp else "Set by hand",
                     be.ntp, lambda: be.set_ntp(not be.ntp)))

    elif p == "time-zone":
        title = "Time zone"
        add(B.Head("Region"))
        zones = be.zones()
        for r in sorted(zones):
            cur = r == be.zone[0]
            add(B.Item(r, ("Current: " + city_name(be.zone[1])) if cur else "%d cities" % len(zones[r]), bold=cur, chev=True,
                       fn=(lambda r=r: ui.go("time-city", region=r))))

    elif p == "time-city":
        title = ui.region or ""
        add(B.Head("City"))
        cities = be.zones().get(ui.region, [])
        for c in cities:
            on = be.zone == (ui.region, c)
            add(B.Radio(city_name(c), c.split("/")[0].replace("_", " ") if "/" in c else "", on,
                        (lambda c=c: ui.set_zone(ui.region, c))))

    elif p == "storage":
        title = "Storage"
        add(B.Head("Space", ("Measured at %s" % be.space_at) if be.space_at else "Measuring…"))
        for name, used, total in be.space:
            pct = round(used * 100 / total) if total else 0
            add(B.Meter(name, "%s used of %s" % (_gb(used), _gb(total)), "%d %%" % pct, pct))
        restore_point(ui, be, add)
        add(B.Head("Largest folders in /home"))
        if be.folders is None:
            add(B.Note("Measuring the folders…"))
        else:
            for name, size in be.folders:
                add(B.KV(name, _gb(size) if size >= 1e9 else "%d MB" % round(size / 1e6)))

    elif p == "about":
        title = "About"
        system_update(ui, be, add)
        add(B.Head("Device"))
        for k, v in be.about():
            add(B.KV(k, v))

    return Page(title, bl, back=back, refresh=p in REFRESH)


LANG_WHY = {"layout": "Your keyboard layout", "on": "Turned on, not installed"}


def layout_dict_note(ui, be, add):
    """Keyboard: the layout's language has no dictionary but the package indexes have one:
    a note with Install (the Languages page's flow; nothing is installed on its own)"""
    lay = be.kb_layout_lang()
    if lay in be.kb_models:
        return
    d = ui.pk.d
    d.ensure()                                          # (the package indexes, read once)
    pkg = predict.missing_layout(be.kb_models, lay, d.names(predict.MODEL_PKG))
    if not pkg:
        return
    now = [predict.lang_name(c) for c in be.kb_dicts()]
    dl = d.info(pkg).get("dl")
    fn = ui.pk.ask("install", pkg, done=lambda: be.kb_installed(lay))
    add(B.Item("No dictionary for %s" % predict.lang_name(lay),
               packages.BUSY if fn is None else "%s for now%s" % ("Suggestions in " + " · ".join(now) if now else "Learned words only",
                                                                 " · Download " + dl if dl else ""),
               act="Install", act_fn=fn, act_off=fn is None))


def typing_section(ui, be, add):
    """Keyboard > Typing (spec 006 FR-006 to FR-008a, the design's keyboard page)"""
    add(B.Head("Typing"))
    add(B.Toggle("Suggestions", "Three words above the keys, from the text before the cursor", be.kb_sugg,
                 lambda: be.set_kb_sugg(not be.kb_sugg)))
    names = [predict.lang_name(c) for c in be.kb_dicts()]
    sub = " · ".join(names) + (" · mixed in one row" if len(names) > 1 else "") if names else "No dictionary · learned words only"
    add(B.Item("Suggestion languages", sub, icon="translate", chev=True, fn=lambda: ui.go("kb-langs"),
               sum_txt=", ".join(names) if names else "Learned words only"))
    add(B.Segments("Email & web addresses", ADDR_SUB[be.kb_addr], ADDRS, be.kb_addr, be.set_kb_addr))
    add(B.Toggle("Handwriting", "A pen tap on an empty field lays a sheet of paper over it", be.kb_hw,
                 lambda: be.set_kb_hw(not be.kb_hw)))
    add(B.Toggle("Learn as I go", "New words and corrected handwriting, kept on this device only", be.kb_learn,
                 lambda: be.set_kb_learn(not be.kb_learn)))
    nw, ng, nh = len(be.kb_words or ()), len(be.kb_gone), be.kb_hw_n or 0
    if be.kb_err:
        sub = be.kb_err
    elif be.kb_words is None:
        sub = "Reading…"
    elif nw:
        sub = "%s%s" % (predict.fmt_count(nw), " · %d removed" % ng if ng else "")
    else:
        sub = "%d removed" % ng if ng else "None yet"
    add(B.Item("Learned words", sub, icon="menu_book", chev=True, fn=lambda: ui.go("kb-words")))
    what = ["%d word%s" % (nw, "" if nw == 1 else "s")]
    if be.kb_hw_n is not None:          # the recognizer's samples, once there is one to ask
        what.append("%d handwriting sample%s" % (nh, "" if nh == 1 else "s"))
    if ng:
        what.append("%d removed" % ng)
    some = bool(nw or ng or nh)
    add(B.Item("Erase what was learned", " · ".join(what) if some else "Nothing learned", act="Erase",
               act_fn=ui.sheet_erase_learned if some and not be.kb_err else None, act_off=not some or bool(be.kb_err)))
    if be.kb_hw_writers:                # spec 006 FR-008: guest writers' samples stay in their app
        n = be.kb_hw_writers
        add(B.Note("Handwriting of %d other writer%s is kept in the Handwriting samples app, and removed there."
                   % (n, "" if n == 1 else "s")))


def size_section(ui, be, add):
    """Appearance > Size and text (spec 012 FR-010 to FR-015, FR-024, FR-033): the display
    the control sets (ui.ui_disp, else the one Settings is on), its interface size with the
    step's millimetres on it, the text size of every display"""
    from glassine_ui import voices
    d = be.display(ui.ui_disp) or be.display()
    pct = d["percent"] if d else 100
    add(B.Head("Size and text", "%s · %s" % (d["name"], displays.dens_text(d)) if d else "",
               summary="%s · text %d %%" % (next(n for n, p in displays.STEPS if p == pct), be.text_size)))
    if len(be.displays) > 1:
        add(B.Segments("Display", displays.row_text(d), [(x["key"], x["name"]) for x in be.displays], d["key"],
                       ui.pick_display))
    if d:
        tmm, bmm = displays.step_mm(d, pct, voices.voice(be.theme if be.theme in NAMES else "white"), be.text_size)
        add(B.Segments("Interface size · " + d["name"], "Text %.1f mm · buttons %.1f mm" % (tmm, bmm),
                       [(p, n) for n, p in displays.STEPS], pct, lambda v, k=d["key"]: ui.set_ui_size(k, v)))
    add(B.Slider("Text size · every display", displays.text_pos(be.text_size),
                 lambda v: ui.set_text_size(displays.text_at(v)), text="%d %%" % be.text_size))
    if ui.size_note == 1:
        add(B.Note("Apps that are already open may follow the new size only when they next start."))


def words_section(ui, be, add):
    """Keyboard > Words (spec 006 FR-008a): what was learned, counted; the folder; Forget"""
    there = be.kb_dir_there
    if be.kb_err:
        add(B.Head("Learned words"))
        add(B.Note(be.kb_err))
        if there:                                       # (a hand edit can break the first line)
            add(B.Note("If the file was edited by hand, its first line must stay as it was: "
                       "glassine-words, the version and a number."))
    elif be.kb_words is None:
        add(B.Head("Learned words"))
        add(B.Note("Reading the learned words…"))
    else:
        rows, total, last = predict.stats(be.kb_words, be.kb_active(), be.kb_models)
        add(B.Head("Learned words", predict.fmt_count(total) if total else ""))
        for code, name, n in rows:
            add(B.KV(name, predict.fmt_count(n)))
        if len(rows) > 1:
            add(B.KV("In all", predict.fmt_count(total)))
        add(B.KV("Removed", predict.fmt_count(len(be.kb_gone))))
        add(B.KV("Last learned", predict.fmt_day(last) if last is not None else "Nothing yet"))
    add(B.Head("Word folder"))
    if not be.kb_dir or not there:
        add(B.Note("No words are learned yet. Their folder is made when the first word is learned."))
    elif be.kb_opener:
        add(B.Item("Open the word folder", predict.short_path(be.kb_dir), icon="folder", chev=True, fn=be.kb_open_folder))
    else:
        copied = ui.copied == be.kb_dir
        add(B.Item("Word folder", be.kb_dir, act="Copied" if copied else "Copy", act_fn=lambda: ui.copy_text(be.kb_dir)))
        add(B.Note("Nothing on this system opens folders. The words are in the file “words” there; a text editor opens it."))
    some = there and not be.kb_err and bool(be.kb_words or be.kb_gone)
    add(B.Head("Forget"))
    add(B.Item("Forget all learned words", "The learned words and the removed list" if some else
               "The learned words can’t be read" if be.kb_err and there else "Nothing learned",
               act="Forget", act_fn=ui.sheet_forget_words if some else None, act_off=not some))


def _gb(b):
    if b < 1e9:
        return "%d MB" % round(b / 1e6)
    g = "%.1f" % (b / 1e9)
    return (g[:-2] if g.endswith(".0") else g) + " GB"  # "52 GB", "18.2 GB" as in the design
