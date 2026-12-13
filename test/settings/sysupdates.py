"""About > System update (spec 021): the result file and the deployment tool's records as Settings reads
them, the words of the status row, the section's rows in each state, the demo backend. Exit 1 on a failed check.
   sysupdates.py REPO"""
import sys
import time

sys.path.insert(0, sys.argv[1] + "/rootfs/usr/lib/glassine")
sys.path.insert(0, "/ui/python")
import os
if os.environ.get("UIPY"):
    sys.path.insert(0, os.environ["UIPY"])
from settings import backend as B, pages, blocks  # noqa: E402

fail = 0


def check(what, got, want):
    global fail
    if got == want:
        print("ok   " + what)
    else:
        print("FAIL %s\n     got:  %r\n     want: %r" % (what, got, want))
        fail = 1


for raw, want in ((None, "automatic"), ("", "automatic"), ("automatic\n", "automatic"), ("off\n", "off"), ("notify\n", "notify"),
                  ("weekly\n", "notify"), ("Off", "notify")):
    check("policy %r reads as %s (the job's rule: another word is notify, never a download)" % (raw, want), B.upd_policy(raw), want)

check("result file: key=value, unknown keys kept, junk lines skipped",
      B.kv_text("format=1\nresult=staged\nfuture=x=y\nnonsense\n\nreason=\n"), {"format": "1", "result": "staged", "future": "x=y", "reason": ""})

INFO = ("glassine-deploy 1\ntype=status\tformat=1\tcurrent=d1\tstaged=d2\trestart=soft\n"
        "glassine-deploy 1\ntype=deployment\tid=d1\tstate=current\tbase=b1\tversion=2026.12.10\tcreated=2026-12-03T08:15:00Z\n"
        "type=deployment\tid=d2\tstate=staged\tbase=b2\tversion=2026.12.17\tcreated=2026-12-17T08:15:00Z\n"
        "glassine-deploy 1\ntype=restart\trestart=cold\trestart_reason=not-healthy\tfuture=1\n")
st = B.upd_state("result=staged\nat=1\n", INFO)
check("state: the system, its date, the staged one, soft or cold",
      (st["version"], st["since"], st["staged"], st["staged_version"], st["restart"], st["res"]["result"]),
      ("2026.12.10", "3 Dec 2026", True, "2026.12.17", "cold", "staged"))
st = B.upd_state("", INFO.replace("staged=d2", "staged="))
PREV = "type=deployment\tid=d0\tstate=previous\tbase=b0\tbase_present=%s\tcreated=2026-11-27T22:57:38Z\town_kib=%s\tcurrent_until=%s\tpinned=%s\n"
noon = int(time.mktime((2026, 12, 12, 12, 0, 0, 0, 0, -1)))
rp = B.restore_state({r["id"]: r for r in B.porcelain(PREV % ("yes", "3125000", noon, "no"))}, noon)
check("restore point: the day it was last current, what removing it frees", rp,
      dict(id="d0", day="12 December", bytes=3200000000, pinned=False, usable=True))
rp = B.restore_state({r["id"]: r for r in B.porcelain(PREV % ("no", "", "", "yes"))}, noon + 400 * 86400)
check("restore point: another year named, no size, pinned, its system gone", rp,
      dict(id="d0", day="27 November 2026", bytes=0, pinned=True, usable=False))
check("restore point: none", (st["restore"], B.upd_state("", INFO + PREV % ("yes", "1", noon, "no"))["restore"]["id"]), (None, "d0"))
check("state: nothing staged", (st["staged"], st["staged_version"], st["res"]), (False, "", {}))
check("no records (no tool here): no section", B.upd_state("result=staged", ""), None)
check("a date that is no date stays as it is", B.upd_date("soon"), "soon")

now = time.time()
at = str(int(now) - 600)
for res, busy, want in (
        ({}, "", ("Not checked yet", "")),
        ({"result": "up-to-date", "at": at}, "", ("Your system is up to date", "Last checked today at " + time.strftime("%H:%M", time.localtime(int(at))))),
        ({"result": "available", "at": at, "path": "deltas", "bytes": "4300000"}, "", ("An update is available", None)),
        ({"result": "failed", "reason": "network", "at": at}, "", ("The last check did not work", None)),
        ({"result": "up-to-date"}, "check", ("Looking for an update…", "This can take a few minutes")),
        ({"result": "up-to-date"}, "install", ("Downloading the update…", "This can take a few minutes"))):
    got = pages.upd_status({"res": res}, busy, now)
    check("status %s %s" % (res.get("result"), busy or "-"), (got[0], got[1] if want[1] is not None else None), want)
check("available: the download size in the detail", pages.upd_status({"res": {"result": "available", "path": "deltas", "bytes": "4300000", "at": at}}, "", now)[1].endswith("Download size 4.3 MB"), True)
check("available, already received (path local): no size", "Download size" in pages.upd_status({"res": {"result": "available", "path": "local", "bytes": "4300000", "at": at}}, "", now)[1], False)
check("waiting on a metered network, with the size", pages.upd_status({"res": {"result": "waiting", "reason": "metered", "path": "full", "bytes": "380000000"}}, "", now),
      ("The update is waiting", "The connection is metered · Download size 380 MB"))
check("unavailable: no updates are published for this device (not a failure)", pages.upd_status({"res": {"result": "unavailable", "reason": "no-channel", "exit": "11", "at": at}}, "", now)[0], "No updates are published for this device yet")
check("unavailable: the detail is the time of the check", pages.upd_status({"res": {"result": "unavailable", "reason": "no-target", "at": at}}, "", now)[1].startswith("Last checked today at"), True)
check("waiting for the kernel", pages.upd_status({"res": {"result": "waiting", "reason": "kernel", "path": "local", "bytes": "0"}}, "", now),
      ("The update is waiting", "It waits for a newer kernel"))
check("failed: a refused download says it was not installed", pages.upd_status({"res": {"result": "failed", "reason": "sha256", "at": at}}, "", now)[1].startswith("The download was refused and not installed."), True)
check("declined: the person chose", pages.upd_status({"res": {"result": "skipped", "reason": "declined", "at": at}}, "", now)[0], "You chose not to install this update")
def stat(**res):
    return pages.upd_status({"res": dict(res, at=at)}, "", now)


check("available: the packages' download counts", stat(result="available", path="deltas", bytes="4300000", package_bytes="700000000")[1].endswith("Download size 704 MB"), True)
check("available, received already: only the packages", stat(result="available", path="local", bytes="4300000", package_bytes="700000000")[1].endswith("Download size 700 MB"), True)
for res in (dict(result="available", path="deltas", bytes="1", short_kib="1465000"), dict(result="failed", reason="no-room", short_kib="1465000")):
    check("short of room (%s): how much, what to do" % res["result"], (stat(**res)[0], stat(**res)[1].startswith("Remove files or apps you don’t need, then check again. Nothing was changed.")),
          ("This update needs 1.5 GB more space", True))
check("no room, amount unknown", stat(result="failed", reason="no-room", short_kib="")[0], "This update needs more space")
check("enough room: an ordinary update", stat(result="available", path="local", short_kib="0")[0], "An update is available")
check("could not be prepared: not a failed check; nothing was changed", (stat(result="failed", reason="stage")[0], "Nothing was changed" in stat(result="failed", reason="stage")[1]),
      ("The update was not installed", True))
check("added packages don't fit", stat(result="failed", reason="packages")[1].startswith("Packages you added do not work with the new system yet."), True)
check("a reason this Settings doesn't know", stat(result="failed", reason="new")[1].startswith("Something went wrong. Nothing was changed."), True)
check("did not start: blames nothing", stat(result="skipped", reason="failed-before"), ("The new version did not start", "The device went back to the one before. This update is not tried again. Last checked " + pages.upd_when(at, now)))
check("sizes", [pages.upd_size(n) for n in ("900", "420000", "4300000", "380000000", "x")], ["1 KB", "420 KB", "4.3 MB", "380 MB", ""])
words = " ".join(w for l in (pages.UPDATES_SUB.values(), [pages.upd_status({"res": {"result": r, "reason": why}}, "")[0] for r in ("available", "staged", "unavailable") for why in ("",)]) for w in l)
for bad in ("base", "deployment", "delta", "stream", "channel"):
    check("no jargon: %r not in the words" % bad, bad in (words + " ".join(pages.UPD_WHY.values())).lower(), False)


class UI:
    def go(self, page): self.page = page
    def sheet_restore_back(self): self.sheet = "back"
    def sheet_restore_remove(self): self.sheet = "remove"


def rows(kind):
    be = B.Demo()
    be.demo_update(kind)
    out = []
    pages.system_update(UI(), be, out.append)
    return be, out


def heads(out):
    return [(type(b).__name__, getattr(b, "label", "")) for b in out]


be, out = rows("none")
check("no tool: no section at all", out, [])
be, out = rows("current")
check("current: head, system, status with Check now, the policy",
      [(n, l if n != "Segments" else "") for n, l in heads(out)],
      [("Head", "System update"), ("KV", "System"), ("KV", "Installed"), ("Item", "Your system is up to date"), ("Segments", "")])
check("the system rows name the version and the date", (out[1].val, out[2].val), ("2026.12.10", "3 Dec 2026"))
check("Check now is on the status row", (out[3].act, out[3].act_off), ("Check now", False))
be, out = rows("checking")
check("while checking: Check now is off", (out[3].label, out[3].act_off), ("Looking for an update…", True))
be, out = rows("available")
check("available: a Download row after the status row", [l for _, l in heads(out)][3:5], ["An update is available", "Download and prepare it"])
for kind in ("short", "no-room"):
    ui, (be, out) = UI(), rows(kind)
    out = []; pages.system_update(ui, be, out.append)
    check("%s: to Storage instead of Download" % kind, [getattr(b, "act", None) for b in out][3:5], ["Check now", "Storage"])
    out[4].act_fn()
    check("%s: the button opens Storage" % kind, ui.page, "storage")
ui, out = UI(), []
pages.restore_point(ui, be, out.append)
check("Storage: the restore point, go back, remove", [(b.label, getattr(b, "act", None)) for b in out],
      [("Restore point", None), ("From 10 December", None), ("Go back to 10 December", "Go back"), ("Remove it", "Remove")])
check("Storage: its size, and that files are no part of it", (out[1].val, out[1].sub.endswith("as they were then. Your files are not part of it.")), ("3.2 GB", True))
out[2].act_fn(); check("go back asks first", ui.sheet, "back")
out[3].act_fn(); check("remove asks first", ui.sheet, "remove")
be.upd["restore"].update(pinned=True, usable=False); out = []; pages.restore_point(ui, be, out.append)
check("pinned, its system gone: only shown", [getattr(b, "act", None) for b in out], [None, None])
be.restore_remove(); out = []; pages.restore_point(ui, be, out.append)
check("no restore point: nothing", out, [])
be, out = rows("staged-soft"); be.upd["res"]["restore_removed"] = "1"; out = []
pages.system_update(UI(), be, out.append)
check("a restore point went for the prepared update: said", any(type(b).__name__ == "Note" for b in out), True)
be, out = rows("staged-soft")
check("staged: Update ready (Restart to update, primary), Don't install, then the status",
      [(getattr(b, "label", ""), getattr(b, "act", None)) for b in out[3:6]],
      [("Update ready (2026.12.17)", "Restart to update"), ("Not now", "Don't install"), ("The update is ready", "Check now")])
check("staged soft says the apps close", "apps close" in out[3].sub, True)
be, out = rows("staged-cold")
check("staged cold says the device restarts", "The device restarts" in out[3].sub, True)
check("don't install says it can be had again", "again later" in out[4].sub, True)
be, out = rows("current"); be.upd["res"].update(result="skipped", reason="declined")
out = []; pages.system_update(UI(), be, out.append)
check("declined: Download still offered", [getattr(b, "act", None) for b in out], [None, None, None, "Check now", "Download", None])
be.demo_update("staged-cold")
be.upd_drop()
check("demo: dropping leaves the update available, not staged", (be.upd["staged"], be.upd["res"]["result"]), (False, "available"))
be.set_upd_mode("off")
check("demo: the policy switches", be.upd_mode, "off")
sys.exit(fail)
