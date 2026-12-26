#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-2.0-or-later
"""live.py OUT PROGRAM measure|flow WxH SCALE: both Settings in a headless sway.
measure: time from start to the first picture, pictures drawn while starting, memory with the page open.
flow: the same taps and keys in both, a screenshot after each step, compared."""
import json
import os
import re
import signal
import statistics
import subprocess
import sys
import time

out, prog, what, mode, scale = sys.argv[1:6]
os.makedirs(out, exist_ok=True)
run = os.environ["XDG_RUNTIME_DIR"] = "%s/run-%s-%s" % (out, what, mode)
os.makedirs(run, mode=0o700, exist_ok=True)
for f in os.listdir(run):
    if f.startswith(("wayland", "sway")):
        os.unlink(run + "/" + f)
PY, RS = ["python3", "/src/rootfs/usr/bin/glassine-settings"], [prog]
env = dict(os.environ, WLR_BACKENDS="headless", WLR_RENDERER="pixman", WLR_LIBINPUT_NO_DEVICES="1", PYTHONPYCACHEPREFIX=out + "/pyc")
conf = run + "/config"
open(conf, "w").write("output HEADLESS-1 mode %s scale %s\ndefault_border none\noutput * bg #ffffff solid_color\n" % (mode, scale))
sway = subprocess.Popen(["sway", "-c", conf], env=env, stdout=subprocess.DEVNULL, stderr=open(run + "/sway.log", "w"))
for _ in range(100):
    s = [f for f in os.listdir(run) if re.fullmatch(r"wayland-\d+", f)]
    i = [f for f in os.listdir(run) if f.startswith("sway-ipc")]
    if s and i:
        break
    time.sleep(.05)
env.update(WAYLAND_DISPLAY=s[0], SWAYSOCK=run + "/" + i[0], GDK_BACKEND="wayland")
time.sleep(.5)


def msg(*a):
    return subprocess.run(["swaymsg", "-r", *a], env=env, capture_output=True, text=True).stdout


def stop(p):
    p.terminate()
    p.wait()


def start_time(cmd):
    t0 = time.monotonic()
    p = subprocess.Popen(cmd, env=dict(env, WAYLAND_DEBUG="client"), stderr=subprocess.PIPE, stdout=subprocess.DEVNULL)
    os.set_blocking(p.stderr.fileno(), False)
    first, n, attached, buf = None, 0, False, b""
    while time.monotonic() - t0 < 2.5:
        time.sleep(.001)
        d = p.stderr.read()
        if not d:
            continue
        now, buf = time.monotonic() - t0, buf + d
        *lines, buf = buf.split(b"\n")
        for l in lines:
            if b"wl_surface" in l and b".attach(" in l and b"nil" not in l and b"null" not in l:
                attached = True
            elif b"wl_surface" in l and b".commit(" in l and attached:
                attached, n = False, n + 1
                first = first or now
    stop(p)
    return first * 1000, n


def memory(cmd):
    p = subprocess.Popen(cmd, env=env, stderr=subprocess.DEVNULL, stdout=subprocess.DEVNULL)
    time.sleep(3)
    r = {k: int(v) / 1024 for k, v in re.findall(r"^(\w+): +(\d+) kB", open("/proc/%d/smaps_rollup" % p.pid).read(), re.M)}
    stop(p)
    return dict(rss=r["Rss"], pss=r["Pss"], own=r["Private_Clean"] + r["Private_Dirty"], pictures=r.get("Pss_Shmem", 0))


res = {}
try:
    if what == "measure":
        for name, cmd in (("python", PY + ["--demo"]), ("rust", RS + ["--demo"])):
            page = cmd[:-1] + ["wifi", cmd[-1]]
            start_time(page)                                    # fills the caches
            t = [start_time(page) for _ in range(5)]
            m = [memory(page) for _ in range(3)]
            res[name] = dict(first_ms=round(statistics.median(x[0] for x in t)), spread_ms=[round(min(x[0] for x in t)), round(max(x[0] for x in t))],
                             pictures=[x[1] for x in t], **{k + "_mb": round(statistics.median(x[k] for x in m), 1) for k in m[0]})
        json.dump(res, open("%s/measure-%s.json" % (out, mode), "w"), indent=1)
        print(mode, scale, json.dumps(res, indent=1))
    else:
        import cairo
        import numpy as np
        w, h = (str(int(int(v) / float(scale))) for v in mode.split("x"))
        if not os.path.exists(run + "/vptr"):
            os.mkfifo(run + "/vptr")
        ptr = subprocess.Popen([out + "/vptr", run + "/vptr", w, h], env=env)

        def tap(x, y):
            open(run + "/vptr", "w").write("tap %d %d\n" % (x, y))

        def keys(*a):
            subprocess.run(["wtype", *a], env=env, check=True)

        # (name, what to do): fractions are of the window, whose layout both share
        demo = [("open", None), ("known", lambda: tap(200, 262)), ("forget", lambda: tap(120, 521)), ("cancel", lambda: keys("-k", "Escape")),
                ("back", lambda: tap(80, 58)), ("new", lambda: tap(200, 410)), ("typed", lambda: keys("kranich8")),
                ("rubbed", lambda: keys("-k", "BackSpace")), ("typed-2", lambda: keys("8")),
                ("umlaut", lambda: keys("ä")), ("tab", lambda: keys("-k", "Tab")),
                ("enter", lambda: keys("-k", "Return")), ("off", lambda: tap(460, 132)), ("tabs", lambda: tap(620, 820))]
        real = [("open", None), ("known", lambda: tap(200, 262)), ("back", lambda: tap(80, 58)), ("new", lambda: tap(200, 410)), ("typed", lambda: keys("sample sample")),
                ("enter", lambda: keys("-k", "Return"))]
        bad = 0
        env["PATH"] = "/src/test/rust-settings/bin:" + env["PATH"]
        for back, steps in (("demo", demo), ("nmcli", real)):
            shots = {}
            if back == "nmcli":                                 # the scan's minute is on the page: the same for both
                time.sleep(max(0, 60 - time.time() % 60) if time.time() % 60 > 30 else 0)
            for name, cmd in (("py", PY), ("rs", RS)):
                # a keyboard that stays: wtype's own comes and goes with each call
                kbd = subprocess.Popen(["wtype", "-s", "90000", "-k", "Escape"], env=env)
                log = "%s/nmcli-%s.log" % (run, name)
                open(log, "w").close()
                p = subprocess.Popen(cmd + ["wifi"] + (["--demo"] if back == "demo" else []), env=dict(env, NMCLI_LOG=log),
                                     stderr=open("%s/%s-%s.err" % (out, back, name), "w"), stdout=subprocess.DEVNULL)
                time.sleep(2.2)
                for st, fn in steps:
                    if fn:
                        fn()
                        time.sleep(.7 if back == "demo" else 1.3)
                    f = "%s/%s-%s-%s.png" % (out, back, st, name)
                    subprocess.run(["grim", f], env=env, check=True)
                    shots[st, name] = f
                stop(kbd)
                for _ in range(3):                              # the keyboard goes away with its key down
                    keys("-P", "BackSpace")
                    time.sleep(.15)
                if p.poll() is not None:
                    bad += 1
                    print("FAIL %s %s: it ended when a keyboard went away" % (back, name))
                stop(p)
            last = None
            for st, _ in steps:
                a, b = (np.frombuffer(cairo.ImageSurface.create_from_png(shots[st, n]).get_data(), np.uint8).astype(int) for n in ("py", "rs"))
                d = np.abs(a - b)
                n, still = int((d > 0).sum()), last is not None and (last.shape == b.shape) and not (last != b).any()
                last = b
                bad += n > 0 or still
                print("%s %s %s: %d values differ, by up to %d%s" % ("FAIL" if n or still else "ok  ", back, st, n, d.max(), "; the step changed nothing" if still else ""))
        l = [sorted(open("%s/nmcli-%s.log" % (run, n)).read().splitlines()) for n in ("py", "rs")]
        print("ok   the same nmcli calls (%d)" % len(l[0]) if l[0] == l[1] else "FAIL nmcli calls:\n%s\n%s" % tuple(l))
        sys.exit(1 if bad or l[0] != l[1] else 0)
finally:
    if what == "flow":
        ptr.kill()
    sway.send_signal(signal.SIGTERM)
    sway.wait()
