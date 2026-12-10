"""Apps > Flatpak updates (spec 020): the policy word as the hourly job reads it, the
count of apps waiting, the row's subtitle, and the demo backend switching the choice.
Exit 1 on a failed check.
   fpupdates.py REPO"""
import os
import sys
import tempfile

sys.path.insert(0, sys.argv[1] + "/rootfs/usr/lib/glassine")
from settings import backend as B, pages  # noqa: E402

fail = 0


def check(what, got, want):
    global fail
    if got == want:
        print("ok   " + what)
    else:
        print("FAIL %s\n     got:  %r\n     want: %r" % (what, got, want))
        fail = 1


for raw, want in ((None, "automatic"), ("", "automatic"), ("automatic\n", "automatic"), ("notify\n", "notify"),
                  ("  off  \n", "off"), ("off\nnotify\n", "off"), ("Off", "automatic"), ("never", "automatic")):
    check("policy %r reads as %s" % (raw, want), B.fp_policy(raw), want)

d = tempfile.mkdtemp()
p = os.path.join(d, "pending")
check("no list: 0 waiting", B.fp_pending_count(p), 0)
open(p, "w").write("org.a.One\n\norg.b.Two\norg.a.One\n")
check("a list: counted without blanks and duplicates", B.fp_pending_count(p), 2)

check("the choices: automatic, notify only, off", [v for v, _ in pages.FP_UPDATES], ["automatic", "notify", "off"])
check("every choice has a line", sorted(pages.FP_UPDATES_SUB), ["automatic", "notify", "off"])
check("notify, none waiting: the plain line", pages.fp_updates_sub("notify", 0), pages.FP_UPDATES_SUB["notify"])
check("notify, one waiting", pages.fp_updates_sub("notify", 1), "1 app has an update. Update them in your app store")
check("notify, three waiting", pages.fp_updates_sub("notify", 3), "3 apps have an update. Update them in your app store")
check("a count shows only for notify", pages.fp_updates_sub("off", 3), pages.FP_UPDATES_SUB["off"])

be = B.Demo() if hasattr(B, "Demo") else None
if be is not None:
    check("the demo starts on automatic", be.fp_updates, "automatic")
    be.set_fp_updates("notify")
    check("the demo switches", be.fp_updates, "notify")
sys.exit(fail)
