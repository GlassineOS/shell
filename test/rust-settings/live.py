#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-2.0-or-later
"""live.py OUT PROGRAM measure|flow|hand|bt|acc|start|setup|fraction WxH SCALE: both Settings in a headless sway.
measure: time from start to the first picture, pictures drawn while starting, memory with the page open.
flow: the same taps and keys in both, a screenshot after each step, compared.
hand: the Rust one alone: writing in the pen's area, and copying.
bt: the Rust one on a small reader's light and radio, pairing with bluez.py's devices.
acc: the Rust one adds an account of pim.py's, typed with im.c's input method and with keys.
start: the Rust one's command line: page names, one window at a time, coming forward; and following the theme.
setup: the first-run setup, from nothing to the desktop account (first_run.py)."""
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
    elif what == "fraction":
        # on the output's own pixels: what is on it is the page as it is drawn without a display
        import cairo
        p = subprocess.Popen(RS + ["wifi", "--demo"], env=env, stderr=subprocess.DEVNULL)
        subprocess.run(RS + ["--demo", "--render", out + "/fraction-want.png", "--page", "wifi", "--px", mode, "--factor", scale], env=env, check=True)
        want = cairo.ImageSurface.create_from_png(out + "/fraction-want.png")
        for _ in range(20):
            time.sleep(.5)
            subprocess.run(["grim", out + "/fraction.png"], env=env, check=True)
            got = cairo.ImageSurface.create_from_png(out + "/fraction.png")
            n = sum(abs(a - b) > 1 for a, b in zip(bytes(got.get_data()), bytes(want.get_data()))) if got.get_width() == want.get_width() else -1
            if n == 0:
                break
        stop(p)
        print("%s a window at scale %s is the page pixel for pixel (%d values differ)" % ("FAIL" if n else "ok  ", scale, n))
        sys.exit(1 if n else 0)
    elif what in ("hand", "bt", "acc", "start", "setup"):
        import cairo
        import numpy as np
        w, h = (str(int(int(v) / float(scale))) for v in mode.split("x"))
        if not os.path.exists(run + "/vptr"):
            os.mkfifo(run + "/vptr")
        ptr = subprocess.Popen([out + "/vptr", run + "/vptr", w, h], env=env)
        bad = 0

        def check(ok, text):
            global bad
            bad += not ok
            print(("ok   " if ok else "FAIL ") + text, flush=True)

        def do(*l, wait=.5):
            for c in l:
                open(run + "/vptr", "w").write(c + "\n")
                time.sleep(.03)
            time.sleep(wait)

        def shot(name):
            subprocess.run(["grim", "%s/hand-%s.png" % (out, name)], env=env, check=True)
            i = cairo.ImageSurface.create_from_png("%s/hand-%s.png" % (out, name))
            return np.frombuffer(i.get_data(), np.uint8).reshape(i.get_height(), i.get_stride()).copy()

        def differ(a, b):
            """x0, y0, x1, y1 in window units, None: the same"""
            ys, xs = np.nonzero(a != b)
            return tuple(round(v / float(scale)) for v in (xs.min() // 4, ys.min(), xs.max() // 4, ys.max())) if len(xs) else None

        def write(x):
            do("move %d 350" % x, "down", *["move %d %d" % (x + 4 * i, 350 + i) for i in range(1, 30)], wait=.4)

        def bus(kind):
            """a bus of our own"""
            open(run + "/bus.conf", "w").write('<busconfig><type>%s</type><listen>unix:path=%s/bus</listen><policy context="default"><allow send_destination="*"/><allow receive_sender="*"/><allow own="*"/></policy></busconfig>' % (kind, run))
            if os.path.exists(run + "/bus"):
                os.unlink(run + "/bus")
            if not any(l.split(":")[2:3] == [str(os.getuid())] for l in open("/etc/passwd")):
                open("/etc/passwd", "a").write("tester:x:%d:%d::/:/bin/sh\n" % (os.getuid(), os.getgid()))
            env["DBUS_%s_BUS_ADDRESS" % kind.upper()] = "unix:path=%s/bus" % run
            b = subprocess.Popen(["dbus-daemon", "--config-file=" + run + "/bus.conf", "--nofork"])
            time.sleep(.3)
            return b

        here = os.path.dirname(os.path.abspath(__file__))
        if what == "setup":
            import first_run

            def windows(n=None):
                n = n or json.loads(msg("-t", "get_tree"))
                me = [(n["app_id"], n["rect"]["width"], n["rect"]["height"])] if n.get("app_id") else []
                return me + [x for c in n["nodes"] + n["floating_nodes"] for x in windows(c)]

            first_run.go(prog, env, windows, do, shot, differ, check, stop)
            sys.exit(bad > 0)
        if what == "start":
            b = bus("session")
            tree = lambda: [(n["pid"], n["app_id"], n["focused"]) for n in walk(json.loads(msg("-t", "get_tree"))) if n.get("app_id")]  # noqa: E731

            def walk(n):
                yield n
                for c in n["nodes"] + n["floating_nodes"]:
                    yield from walk(c)

            def again(*a):
                t = time.monotonic()
                r = subprocess.run(RS + list(a), env=env, timeout=5).returncode
                t = time.monotonic() - t
                time.sleep(.6)
                return r, t

            open(run + "/glassine-shell.theme", "w").write("white\n")
            env["XDG_CONFIG_HOME"] = run + "/config-home"
            home = env["XDG_CONFIG_HOME"] + "/glassine"
            os.makedirs(home, exist_ok=True)
            msg("focus_on_window_activation", "focus")       # (as the session has it)
            p = subprocess.Popen(RS + ["clock"], env=dict(env, WAYLAND_DEBUG="client"), stderr=open(run + "/start.log", "w"))
            time.sleep(1.2)
            clock = shot("start-clock")
            check([x[1] for x in tree()] == ["glassine-settings"], "the window's name is the one the shell knows: %s" % tree())
            r = again("gestures")
            first = shot("start-second")
            check(r[0] == 0 and len(tree()) == 1 and differ(clock, first) is not None, "a second start turns the page of the first, in %d ms" % (r[1] * 1000))
            again("nonsense")
            check(differ(first, shot("start-same")) is None, "what isn't a page leaves it as it is")
            again("app:org.example.Missing")
            check(differ(first, shot("start-app")) is not None, "an app that isn't there: the list of apps")
            again("wifi-ask", "Sample", "--uuid", "x")
            shot("start-ask")
            other = subprocess.Popen(RS + ["about", "--demo"], env=env)
            time.sleep(1.2)
            check(len(tree()) == 2 and [x[0] for x in tree() if x[2]] == [other.pid], "the sample is a program of its own")
            msg("exec", " ".join(RS + ["time"]))            # (sway gives what it starts a token)
            time.sleep(1)
            check([x[0] for x in tree() if x[2]] == [p.pid], "a second start brings the window forward")
            stop(other)
            time.sleep(.5)
            again("gestures")
            before = shot("start-white")
            open(run + "/glassine-shell.theme", "w").write("editorial\n")
            time.sleep(1)
            check(differ(before, shot("start-theme")) is not None, "another theme is shown at once")
            before = shot("start-theme")
            open(home + "/text-size", "w").write("150\n")
            time.sleep(1)
            check(differ(before, shot("start-text")) is not None, "so is another text size")
            os.unlink(home + "/text-size")
            stop(p)
            p = subprocess.Popen(RS, env=env)
            time.sleep(1.2)
            check(p.poll() is None and len(tree()) == 1, "after it has ended it starts anew")
            stop(p)
            stop(b)
            sys.exit(bad > 0)
        if what == "acc":
            b = bus("session")
            serve = lambda: subprocess.Popen(["python3", here + "/pim.py", run + "/pim.log"], env=env)  # noqa: E731
            log = lambda f: open("%s/%s.log" % (run, f)).read().splitlines()  # noqa: E731
            if not os.path.exists(run + "/im"):
                os.mkfifo(run + "/im")
            im = subprocess.Popen([out + "/im", run + "/im", run + "/im.log"], env=env)
            # a keyboard that stays, else the first key of each call can get lost
            kbd = subprocess.Popen(["wtype", "-s", "90000", "-k", "Escape"], env=env)
            time.sleep(.3)

            def say(l, wait=.4):
                open(run + "/im", "w").write(l + "\n")
                time.sleep(wait)

            def keys(*a, wait=.5):
                subprocess.run(["wtype", *a], env=env, check=True)
                time.sleep(wait)

            p = subprocess.Popen(RS + ["accounts"], env=env)
            time.sleep(1.2)
            gone = shot("acc-gone")
            pim = serve()
            time.sleep(1.2)
            check(differ(gone, shot("acc-none")) is not None, "the service comes: its accounts are shown without a tap")
            do("tap 260 180")
            do("tap 260 200")
            shot("acc-address")
            check(log("im")[-1:] == ["on 5 8"], "the address: a web address, small letters: %s" % log("im"))
            say("text exaple")
            say("del 4")
            none = shot("acc-ex")
            say("pre am")
            check(differ(none, shot("acc-pre")) is not None and log("im")[-2:] == ["around exaple", "around ex"], "typed, taken away, composed: %s" % log("im"))
            say("text ample.org")
            check(log("im")[-1] == "around example.org", "the keyboard knows the field's text")
            keys("-k", "Return")
            check(log("im")[-1] == "on 0 8", "Enter: on to the user name, which isn't learned")
            keys("sample")
            keys("-k", "Return")
            check(log("im")[-1] == "on 8 192", "the password: private")
            say("text wrang")
            keys("-k", "BackSpace")
            say("del 2")
            keys("ong")
            check(log("im")[-1] == "on 8 192", "nothing of the password is given to the keyboard")
            keys("-k", "Return", wait=1.5)
            check(log("pim") == ["StartFlow other", "SubmitAddress example.org", "SubmitPassword sample wrong"], "Enter signs in: %s" % log("pim"))
            shot("acc-refused")
            do("tap 260 372")
            say("text right")
            keys("-k", "Return", wait=1.2)
            check(log("pim")[3:] == ["SubmitPassword sample right"], "the right one signs in, in the same flow: %s" % log("pim")[3:])
            shot("acc-choose")
            do("tap 437 259", wait=1)
            shot("acc-leaves")
            do("tap 430 364", wait=1.5)
            check(log("pim")[4:] == ["Choose ['/r/home/'] {'event': '/r/home/'}", "Confirm False"], "chosen and confirmed: %s" % log("pim")[4:])
            added = shot("acc-added")
            pim.send_signal(signal.SIGUSR1)
            time.sleep(.7)
            first = shot("acc-10")
            check(differ(added, first) is not None, "a first sync counts up")
            time.sleep(3)
            check(differ(first, shot("acc-still")) is None, "but not all the time")
            time.sleep(2.5)
            check(differ(first, shot("acc-20")) is not None, "only every five seconds")
            pim.send_signal(signal.SIGUSR2)
            time.sleep(.5)
            before = shot("acc-synced")
            do("tap 432 404")
            check(log("pim")[6:] == ["SyncNow a1"] and differ(before, shot("acc-error")) is not None, "a failed call says so: %s" % log("pim")[6:])
            do("tap 437 710", wait=.8)
            shot("acc-remove")
            do("tap 400 815", wait=.8)
            shot("acc-removed")
            check(log("pim")[7:] == ["GetRemovalInfo a1", "Remove a1 True"], "removing asks, and keeps a copy: %s" % log("pim")[7:])
            stop(pim)
            time.sleep(.5)
            shot("acc-gone-2")
            check(p.poll() is None, "the service goes: the program still runs")
            for x in (p, kbd, im, b):
                stop(x)
            sys.exit(bad > 0)
        if what == "bt":
            sys_, conf = run + "/sys/class/", run + "/home"
            for f, v in (("backlight/bl/brightness", 0), ("backlight/bl/max_brightness", 1000), ("backlight/bl/type", "raw"), ("rfkill/rfkill0/name", "hci0")):
                os.makedirs(os.path.dirname(sys_ + f), exist_ok=True)
                open(sys_ + f, "w").write("%s\n" % v)
            sbus = bus("system")
            env["GLASSINE_SYSFS"] = run + "/sys"
            blz = subprocess.Popen(["python3", here + "/bluez.py", run + "/bluez.log"], env=env)
            log = lambda: open(run + "/bluez.log").read().split("\n")[1:-1]  # noqa: E731
            time.sleep(.7)
            p = subprocess.Popen(RS + ["light"], env=env)
            time.sleep(1.2)
            do("tap 268 199")
            check(open(sys_ + "backlight/bl/brightness").read() == "250\n", "the only light at half: a quarter of its power")
            stop(p)

            def at(page, wait=1.2):
                p = subprocess.Popen(RS + [page], env=env)
                time.sleep(wait)
                return p

            p = at("bt")
            shot("bt")
            do("tap 398 247", wait=1)
            check(log()[-1:] == ["Connect dev_1"], "a paired device connects: %s" % log())
            shot("bt-conn")
            stop(p)
            p = at("bt-add", 12)
            check(log()[-2:] == ["StartDiscovery hci0", "StopDiscovery hci0"], "Add device looks around for ten seconds")
            shot("bt-add")
            do("tap 451 257", wait=1)
            shot("bt-failed")
            check(log()[-1:] == ["Pair dev_3"], "a refused pairing: %s" % log()[-2:])
            stop(p)
            p = at("bt-add")
            do("tap 451 182", wait=1)
            shot("bt-code")
            do("tap 340 815", wait=1)
            shot("bt-cancelled")
            check("refused True" in log() and "confirmed" not in log(), "Cancel refuses the code: %s" % log()[-4:])
            do("tap 451 182", wait=1)
            do("tap 444 815", wait=1.5)
            shot("bt-paired")
            check(log()[-3:] == ["confirmed", "Set dev_2 Trusted True", "Connect dev_2"], "Pair confirms it, then the device is trusted and connected: %s" % log()[-4:])
            stop(p)
            stop(blz)
            stop(sbus)
            sys.exit(bad > 0)
        p = subprocess.Popen(RS + ["pen", "--demo"], env=env)
        time.sleep(1.5)
        start = shot("start")
        write(100)
        live = shot("live")
        d = differ(start, live)
        check(d is not None and d[0] >= 90 and d[1] >= 340 and d[2] <= 230 and d[3] <= 390, "a stroke is drawn while it is written, and only it: %s" % (d,))
        do("up")
        write(300)
        do("up")
        d = differ(live, shot("two"))
        check(d is not None and d[0] >= 285, "the next leaves the first as it is: %s" % (d,))
        do("tap 463 264")
        check(differ(start, shot("clear")) is None, "Clear leaves the page as it was, with the frame's corners")
        write(100)
        do("up", "tap 620 406", "tap 620 338")
        check(differ(start, shot("back")) is None, "another page and back: nothing is kept")
        stop(p)
        p = subprocess.Popen(RS + ["kb-words", "--demo"], env=dict(env, GLASSINE_DEMO_KB="no-opener"))
        time.sleep(1.5)
        do("tap 444 572")
        got = subprocess.run(["wl-paste", "-n"], env=env, capture_output=True, text=True, timeout=5).stdout
        check(got.endswith("/.local/share/glassine/predict"), "Copy puts the folder on the clipboard: %r" % got)
        shot("copied")
        check(p.poll() is None, "it still runs")
        stop(p)
        sys.exit(bad > 0)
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
        # a device with everything: the Rust one has no tab for what isn't there
        for f, v in (("backlight/onyx_bl_br/brightness", 0), ("rfkill/rfkill0/name", "hci0")):
            os.makedirs(os.path.dirname(run + "/sys/class/" + f), exist_ok=True)
            open(run + "/sys/class/" + f, "w").write("%s\n" % v)
        env["GLASSINE_SYSFS"] = run + "/sys"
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
    if what not in ("measure", "fraction"):
        ptr.kill()
    sway.send_signal(signal.SIGTERM)
    sway.wait()
