"""glassine-update-notice: which notice is due from the result file and the policy (spec 021).
   updnotice.py REPO"""
import importlib.machinery
import importlib.util
import sys

path = sys.argv[1] + "/rootfs/usr/bin/glassine-update-notice"
spec = importlib.util.spec_from_loader("n", importlib.machinery.SourceFileLoader("n", path))
n = importlib.util.module_from_spec(spec)
spec.loader.exec_module(n)
fail = 0


def check(what, got, want):
    global fail
    if got == want:
        print("ok   " + what)
    else:
        print("FAIL %s\n     got:  %r\n     want: %r" % (what, got, want))
        fail = 1


check("a run that staged it: Update ready", n.decide(n.kv("result=staged\nstaged=b2\nnewest=b2\n"), "automatic"),
      ("staged:b2", "Update ready", "Restart to update."))
check("also on Notify only and Off (a person staged it)", n.decide(n.kv("result=staged\nstaged=b2\n"), "off")[0], "staged:b2")
check("a later run that finds it staged: the same key (no second notice)",
      n.decide(n.kv("result=up-to-date\nreason=staged\nnewest=b2\n"), "automatic")[0], "staged:b2")
check("a restore point went for it: said", n.decide(n.kv("result=staged\nstaged=b2\nrestore_removed=1\n"), "automatic")[2],
      "Restart to update. An old restore point was removed to make room. Your files and apps were not touched.")
check("no room: said once per update", n.decide(n.kv("result=failed\nreason=no-room\nnewest=b2\nshort_kib=9\n"), "automatic"),
      ("room:b2", "An update needs more space", "Open Settings to see how much."))
check("up to date: nothing", n.decide(n.kv("result=up-to-date\nreason=current\nnewest=b2\n"), "automatic"), None)
check("available on Notify only: Update available", n.decide(n.kv("result=available\nnewest=b3\n"), "notify"),
      ("available:b3", "Update available", "Open Settings to download it."))
check("available on Automatic or Off: nothing (the job fetches it, or nobody asked)",
      [n.decide(n.kv("result=available\nnewest=b3\n"), m) for m in ("automatic", "off")], [None, None])
check("failed, waiting, skipped, no file: nothing", [n.decide(n.kv(t), "automatic") for t in
      ("result=failed\nreason=network\n", "result=waiting\nreason=metered\n", "result=skipped\n", "")], [None] * 4)
check("policy words", [n.policy(x) for x in ("", "automatic\n", "off\n", "notify\n", "daily\n")], ["automatic", "automatic", "off", "notify", "notify"])
sys.exit(fail)
