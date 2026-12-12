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
check("sizes", [pages.upd_size(n) for n in ("900", "420000", "4300000", "380000000", "x")], ["1 KB", "420 KB", "4.3 MB", "380 MB", ""])
words = " ".join(w for l in (pages.UPDATES_SUB.values(), [pages.upd_status({"res": {"result": r, "reason": why}}, "")[0] for r in ("available", "staged", "unavailable") for why in ("",)]) for w in l)
for bad in ("base", "deployment", "delta", "stream", "channel"):
    check("no jargon: %r not in the words" % bad, bad in (words + " ".join(pages.UPD_WHY.values())).lower(), False)


class UI:
    pass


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
