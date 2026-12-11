#!/bin/sh
# Every pack that packs.conf offers (status = offered) names only apk packages that exist:
# a glassine-* name must have a recipe in GlassineOS/packages (an APKBUILD in a directory of
# that name); the rest comes from Alpine and is not checked here. A pack that cannot be
# installed fails in the setup (see needs.py: it no longer loops, but the person loses the pack).
# $GLASSINE_PACKAGES, else ../packages beside this repository, else a clone (only when a
# glassine-* name needs it).
set -eu
R=$(cd "$(dirname "$0")/../.." && pwd)
python3 - "$R" <<'PY'
import glob, os, subprocess, sys, tempfile
R = sys.argv[1]
names, cur, status = {}, None, {}
for line in open(R + "/rootfs/usr/share/glassine/setup/packs.conf"):
    line = line.strip()
    if line.startswith("[") and line.endswith("]"):
        cur = line[1:-1]
        names[cur], status[cur] = [], "demo"
    elif cur and "=" in line and not line.startswith("#"):
        k, v = (x.strip() for x in line.split("=", 1))
        if k == "apk":
            names[cur] = v.split()
        elif k == "status":
            status[cur] = v
need = sorted({n for p in names if status[p] == "offered" for n in names[p] if n.startswith("glassine-")})
bad = 0
if need:
    d = os.environ.get("GLASSINE_PACKAGES") or R + "/../packages"
    if not os.path.isdir(d + "/glassine"):
        d = tempfile.mkdtemp()
        subprocess.run(["git", "clone", "-q", "--depth", "1", "https://github.com/GlassineOS/packages", d], check=True)
    have = {os.path.basename(os.path.dirname(f)) for f in glob.glob(d + "/*/*/APKBUILD")}
    for n in need:
        ok = n in have
        print("%s offered package %s has a recipe" % ("ok  " if ok else "FAIL", n))
        bad += not ok
print("ok   %d glassine-* names checked" % len(need))
sys.exit(1 if bad else 0)
PY
