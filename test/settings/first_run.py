# SPDX-License-Identifier: GPL-2.0-or-later
"""live.py's "setup": the first-run setup on a device that has nothing yet, tapped and typed through to the
desktop account that glassine-setup-apply writes. It changes the system it runs on: only for a container
that is thrown away, as root. nmcli, apk and flatpak are stand-ins."""
import os
import pwd
import subprocess
import time

R = "/src/rootfs"
NMCLI = r"""#!/bin/sh
echo "$*" >> /tmp/nmcli.log
case "$*" in
    *ACTIVE,SSID*) [ ! -e /tmp/joined ] || printf 'no:Other\nyes:Caf\\:e\n' ;;
    *list*) printf 'Caf\\:e:80:WPA2\nOpen:40:\n' ;;
    *connect*) [ "$6" = right-one ] && touch /tmp/joined || { echo "Error: Secrets were required" >&2; exit 4; } ;;
esac
"""


def script(path, text):
    open(path, "w").write(text)
    os.chmod(path, 0o755)


def prepare(prog):
    os.makedirs("/usr/share/glassine/setup", exist_ok=True)
    os.makedirs("/etc/glassine", exist_ok=True)
    subprocess.run(["cp", R + "/usr/share/glassine/setup/packs.conf", "/usr/share/glassine/setup/"], check=True)
    subprocess.run(["install", "-m755", os.path.dirname(prog) + "/glassine-setup-apply", "/usr/sbin/"], check=True)
    script("/usr/bin/doas", '#!/bin/sh\n[ "$1" = -n ] && shift\nexec "$@"\n')
    script("/usr/bin/nmcli", NMCLI)
    script("/tmp/fake", '#!/bin/sh\necho "$@" >> /tmp/fake.log\n')
    script("/usr/bin/glassine-osk", '#!/bin/sh\necho "$@" >> /tmp/osk.log\n')
    script("/usr/bin/glassine-refresh", "#!/bin/sh\n")
    for g in ("input", "video", "audio", "wheel", "desktop"):
        subprocess.run(["addgroup", "-S", g], capture_output=True)
    if not os.path.exists("/usr/bin/glassine-setup"):
        os.symlink(prog, "/usr/bin/glassine-setup")


def go(prog, env, windows, do, shot, differ, check, stop):
    prepare(prog)
    env.update(GLASSINE_SETUP_APK="/tmp/fake", GLASSINE_SETUP_FLATPAK="/tmp/fake", GLASSINE_SETUP_NOLIVE="1", GLASSINE_SETUP_NOSLEEP="/tmp/no-sleep")
    ask = lambda *a: subprocess.run(["glassine-setup", *a], env=env, capture_output=True, text=True).stdout.split("\n")[:-1]  # noqa: E731
    log = lambda f: open("/tmp/%s.log" % f).read().splitlines() if os.path.exists("/tmp/%s.log" % f) else []  # noqa: E731
    ANSWERS, CONF = "/etc/glassine/settings-applied", "/etc/glassine/setup.conf"

    # what is missing, and what it opens with
    check(ask("--needs") == ["account", "look", "system", "network", "software"], "nothing there: everything is asked: %s" % ask("--needs"))
    for text, lang, layout in ((None, "en-GB", "en-us"), ("language=de\nkeyboard=de\n", "de", "de"), ("language=en-us\nkeyboard=en-gb\n", "en-US", "en-gb"),
                               ("language=es\nkeyboard=es\n", "es", "en-us"), ("none\n", "en-GB", "en-us")):
        if text:
            open(ANSWERS, "w").write(text)
        got = ask("--prefill")
        check(got[:2] == ["language=" + lang, "layout=" + layout] and "location,keyboard" in got[2], "the installer said %r: opens with %s, %s" % (text, *got[:2]))
    open(CONF, "w").write("language=fr\nlayout=fr\n")
    open(ANSWERS, "w").write("language=de\nkeyboard=de\n")
    check(ask("--prefill")[:2] == ["language=fr", "layout=fr"], "setup.conf wins over the installer")
    os.unlink(CONF)
    os.unlink(ANSWERS)

    # a keyboard that stays, else the first key of each call can get lost
    kbd = subprocess.Popen(["wtype", "-s", "200000", "-k", "Escape"], env=env)
    time.sleep(.3)

    def keys(*a, wait=.4):
        subprocess.run(["wtype", *a], env=env, check=True)
        time.sleep(wait)

    def start():
        p = subprocess.Popen(["glassine-setup"], env=env)
        time.sleep(1.5)
        return p

    def until(what, secs=30):
        for _ in range(secs * 5):
            if what():
                return True
            time.sleep(.2)
        return False

    w, h = windows()[0][1:] if windows() else (702, 884)
    NEXT = "tap %d %d" % (w - 60, h - 42)
    p = start()
    win = windows()
    check(len(win) == 1 and win[0][0] == "glassine-setup" and win[0][1:] == (702, 884), "one window on the whole screen: %s" % win)
    shot("setup-welcome")
    do(NEXT)
    look = shot("setup-look")
    do("tap 340 420")
    check(differ(look, shot("setup-look-2")) is not None, "another voice is shown at once")
    do(NEXT)
    keys("berl")
    shot("setup-location")
    do(NEXT)
    do("tap 200 410")
    shot("setup-keyboard")
    do(NEXT, wait=1)
    shot("setup-network")
    do("tap 200 260")
    check(log("osk")[-1:] == ["field show"], "a tapped field asks for the on-screen keyboard: %s" % log("osk"))
    keys("wrong")
    CONNECT = "tap 590 308"
    do(CONNECT, wait=.8)
    check(log("nmcli")[-1:] == ["dev wifi connect Caf:e password wrong"], "Connect, a network's name with a colon: %s" % log("nmcli")[-1:])
    shot("setup-network-err")
    keys(*["-k", "BackSpace"] * 5)
    keys("right-one")
    do(CONNECT, wait=.8)
    check(os.path.exists("/tmp/joined"), "the right password joins it")
    shot("setup-network-ok")
    do(NEXT)
    shot("setup-account-empty")
    do(NEXT)
    check(differ(shot("setup-account-same"), shot("setup-account-same")) is None, "no account yet")
    keys("Bea Test")
    for y, t in ((306, "bea"), (384, "x"), (436, "Kiefernwald#8"), (488, "Kiefernwald#8")):
        do("tap 400 %d" % y)
        if t == "x":
            keys(*["-k", "BackSpace"] * 40)
            t = "bea-note"
        keys(t)
    shot("setup-account")
    do(NEXT)
    shot("setup-software")
    do(NEXT)
    shot("setup-review")
    do(NEXT, wait=.3)
    check(until(lambda: os.path.exists(CONF) and "language=" in open(CONF).read()), "the apply ran")
    time.sleep(2)
    shot("setup-done")
    conf = open(CONF).read() if os.path.exists(CONF) else ""
    check(all(x in conf for x in ("voice=editorial", "zone=Europe/Berlin", "layout=de-nd", "packs=web")), "setup.conf: %s" % conf.split("\n"))
    check(open(pwd.getpwnam("bea").pw_dir + "/.config/glassine-shell/theme").read().strip() == "editorial", "the account and its look are there")
    check(open("/etc/hostname").read().strip() == "bea-note" if os.path.exists("/etc/hostname") else False, "the device's name")
    do(NEXT, wait=.6)
    check(p.poll() == 0, "Start ends the setup")

    # afterwards: Wi-Fi alone is missing (the stand-in saved no connection), and is skipped
    check(ask("--needs") == ["network", "software"], "a pack of which nothing is installed is asked again: %s" % ask("--needs"))
    os.makedirs("/lib/apk/db", exist_ok=True)
    open("/lib/apk/db/installed", "a").write("\nP:firefox-esr\n")
    check(ask("--needs") == ["network"], "afterwards only Wi-Fi is asked: %s" % ask("--needs"))
    if os.path.exists("/tmp/joined"):
        os.unlink("/tmp/joined")
    p = start()
    do(NEXT, wait=1)
    shot("setup-again")
    do("tap 477 842")                                  # Skip
    shot("setup-again-review")
    do(NEXT, wait=3)
    shot("setup-again-done")
    conf = open(CONF).read()
    check("network=skipped" in conf and "zone=Europe/Berlin" in conf and "voice=editorial" in conf, "Skip is kept, and so is the rest: %s" % conf.split("\n"))
    check(ask("--needs") == [], "nothing is left to ask")
    stop(p)

    # an apply that stops says why, and can be done again
    os.unlink(CONF)
    script("/usr/bin/doas", '#!/bin/sh\necho "step 1 system Language"\necho "fail system the disk is full"\necho "failed system"\n')
    p = start()
    for _ in range(6):
        do(NEXT, wait=.5)
    shot("setup-failed")
    stop(p)
    stop(kbd)
