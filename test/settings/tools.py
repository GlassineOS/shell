# SPDX-License-Identifier: GPL-2.0-or-later
"""The settings tool provider (glassine-settings tools, org.glassine.Settings): every tool with
prepare and run, prepare changes nothing, bad input, the managed light, failures of nmcli and of
the writes, and the declaration. Runs as root in a container: it writes /etc/glassine and /run.
Exit 1 on a failed check.   tools.py PROGRAM DECLARATION"""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time

PROGRAM, DECLARATION = sys.argv[1:]
fail = 0


def check(what, got, want):
    global fail
    if got == want:
        print("ok   " + what)
    else:
        print("FAIL %s\n     got:  %r\n     want: %r" % (what, got, want))
        fail = 1


T = tempfile.mkdtemp()


PLACES = {"power.conf": "/etc/glassine/power.conf", "light-run": "/run/glassine-light"}
BL = "sys/class/backlight/onyx_bl_"


def path(name):
    return PLACES.get(name, T + "/" + name)


def put(name, text):
    p = path(name)
    os.makedirs(os.path.dirname(p), exist_ok=True)
    with open(p, "w") as f:
        f.write(text)
    return p


def get(name):
    try:
        with open(path(name)) as f:
            return f.read().strip()
    except OSError:
        return None


# nmcli: the radio is a file; $T/nm-broken: every call fails; $T/nm-stuck: a change is ignored
put("bin/nmcli", '''#!/bin/sh
echo "$*" >> %(t)s/nmcli.log
[ -e %(t)s/nm-broken ] && { echo "Error: broken" >&2; exit 8; }
case "$*" in
"radio wifi") cat %(t)s/radio ;;
"radio wifi on") [ -e %(t)s/nm-stuck ] || echo enabled > %(t)s/radio ;;
"radio wifi off") [ -e %(t)s/nm-stuck ] || echo disabled > %(t)s/radio ;;
*"dev wifi list"*) printf ' :Other\\n*:Example\\\\:Net\\n' ;;
esac
''' % {"t": T})
put("bin/glassine-theme-apply", '#!/bin/sh\necho "$*" >> %s/theme.log\n' % T)
for n in ("nmcli", "glassine-theme-apply"):
    os.chmod(T + "/bin/" + n, 0o755)

CONF = "# the power settings\npower_key=suspend\nlight_br=11\nlight_ct=12\n"


def reset():
    """light 40 % by hand, Wi-Fi on, text 100 %, battery 69 %"""
    put("power.conf", CONF)
    put(BL + "br/max_brightness", "28\n")
    put(BL + "ct/max_brightness", "24\n")
    put(BL + "br/brightness", "11\n")
    put(BL + "ct/brightness", "12\n")
    put("sys/class/power_supply/bat/type", "Battery\n")
    put("sys/class/power_supply/bat/capacity", "69\n")
    put("sys/class/power_supply/bat/status", "Charging\n")
    put("radio", "enabled\n")
    for n in ("home/.config/glassine/text-size", "nm-broken", "nm-stuck", "light-run", "theme.log", "nmcli.log"):
        if os.path.exists(path(n)):
            os.unlink(path(n))


ENV = dict(os.environ, GLASSINE_SYSFS=T + "/sys", HOME=T + "/home", XDG_CONFIG_HOME=T + "/home/.config",
           XDG_RUNTIME_DIR=T + "/run", PATH=T + "/bin:" + os.environ["PATH"])


def send(data):
    p = subprocess.run([PROGRAM, "tools"], input=data, env=ENV,
                       capture_output=True, text=True, timeout=15)
    if p.returncode or p.stderr:
        return {"exit": p.returncode, "stderr": p.stderr}
    return json.loads(p.stdout)


def ask(op, tool, args=None, said=""):
    return send(json.dumps({"version": 1, "op": op, "tool": tool, "arguments": args or {}, "said": said}))


def state():
    """everything a change could touch"""
    return tuple(get(n) for n in ("power.conf", BL + "br/brightness", BL + "ct/brightness", "radio",
                                  "home/.config/glassine/text-size", "theme.log"))


def both(tool, summary, result, args=None, said=""):
    """prepare (changes nothing), then run with what it resolved"""
    before = state()
    p = ask("prepare", tool, args, said)
    check(tool + " prepare: summary", (p.get("ok"), p.get("summary") or p.get("error")), (True, summary))
    check(tool + " prepare: nothing changed", state(), before)
    r = ask("run", tool, p.get("arguments"))
    check(tool + " run", r, {"ok": True, "result": result})


def err(what, answer, text):
    check(what, answer, {"ok": False, "error": text})


# -- status
reset()
check("device_status", ask("run", "device_status"),
      {"ok": True, "result": "Battery: 69 %, charging\nScreen light: 40 %\nText size: 100 %\nWi-Fi: on, connected to Example:Net"})
put("radio", "disabled\n")
put("sys/class/power_supply/bat/status", "Discharging\n")
check("device_status, Wi-Fi off", ask("run", "device_status")["result"].splitlines()[0::3],
      ["Battery: 69 %, not charging", "Wi-Fi: off"])
put("nm-broken", "")
check("device_status, nmcli failing", ask("run", "device_status")["result"].splitlines()[3], "Wi-Fi: unknown")

# -- the light by hand
reset()
both("set_light", "Screen light from 40 % to 60 %", "The screen light is now 60 %.", {"percent": 60})
check("set_light: kept and written", (get("power.conf"), get(BL + "br/brightness")),
      (CONF.replace("light_br=11", "light_br=17").strip(), "17"))
reset()
both("light_brighter", "Screen light from 40 % to 60 %", "The screen light is now 60 %.")
reset()
both("light_darker", "Screen light from 40 % to 20 %", "The screen light is now 20 %.")
reset()
both("set_light", "Screen light from 40 % to off", "The screen light is now off.", {"percent": 0})
check("off: written", get(BL + "br/brightness"), "0")
err("off again", ask("prepare", "set_light", {"percent": 0}), "The screen light is already off.")
err("darker when off", ask("prepare", "light_darker"), "The screen light is already off.")
reset()
err("set_light to what it is", ask("prepare", "set_light", {"percent": 40}), "The screen light is already 40 %.")
both("set_light", "Screen light from 40 % to 4 %", "The screen light is now 4 %.", {"percent": 1})
put("power.conf", CONF.replace("light_br=11", "light_br=28"))
err("brighter at 100", ask("prepare", "light_brighter"), "The screen light is already 100 %.")
reset()
check("said percentage wins", ask("prepare", "set_light", {"percent": 90}, "Licht auf 70 Prozent")["arguments"],
      {"percent": 70})
for said, want in (("70% please", 70), ("set it to 70 percent", 70), ("auf 70 %", 70), ("20 % heller", 90),
                   ("um 20 % erhöhen", 90), ("by 20 percent", 90), ("between 20% and 30%", 90), ("150 %", 90),
                   ("1,5 %", 90), ("seventy", 90), ("", 90)):
    check("said %r" % said, ask("prepare", "set_light", {"percent": 90}, said)["arguments"], {"percent": want})
both("set_light", "Screen light from 40 % to 70 %", "The screen light is now 70 %.", {"percent": 10}, "70 %")
reset()
os.unlink(path(BL + "br/brightness"))
os.mkdir(path(BL + "br/brightness"))          # a node that can't be written
err("light node not writable", ask("run", "set_light", {"percent": 60}), "The screen light couldn't be set.")
os.rmdir(path(BL + "br/brightness"))
shutil.rmtree(T + "/sys/class/backlight")
err("no light", ask("prepare", "light_brighter"), "This device has no screen light.")
check("status without a light", ask("run", "device_status")["result"].splitlines()[1], "Screen light: none on this device")

# -- the managed light: the offset on the schedule, the floor
MANAGED = CONF + "light_managed=1\nlight_b_max=60\n"
reset()
put("power.conf", MANAGED)
put("light-run", "sunrise=-10\nsunset=100\n")       # day at any hour: the schedule is b_max
both("light_brighter", "Screen light from 60 % to 80 %", "The screen light is now 80 %.")
check("managed: the offset is kept, not light_br",
      [l for l in get("power.conf").splitlines() if l.startswith(("light_br", "light_b_off", "light_managed"))],
      ["light_br=11", "light_managed=1", "light_b_off=20"])
check("managed: written", get(BL + "br/brightness"), "22")
both("set_light", "Screen light from 80 % to 10 % (the lowest while it follows the time of day)",
     "The screen light is now 10 %.", {"percent": 0})
err("managed at its lowest", ask("prepare", "light_darker"),
    "The screen light is at 10 %, the lowest it goes while it follows the time of day (Settings, Light).")
put("power.conf", MANAGED.replace("b_max=60", "b_max=30"))
both("set_light", "Screen light from 30 % to 5 % (the lowest while it follows the time of day)",
     "The screen light is now 5 %.", {"percent": 0})
before = state()
err("managed: a confirmed level out of reach", ask("run", "set_light", {"percent": 100}),
    "The screen light can't be set to 100 % now.")
check("out of reach: nothing changed", state(), before)
check("status, managed", ask("run", "device_status")["result"].splitlines()[1],
      "Screen light: 5 % (follows the time of day)")

# -- text size
reset()
both("text_bigger", "Text size from 100 % to 105 %", "The text size is now 105 %.")
for _ in range(100):                       # it goes on by itself
    if get("theme.log"):
        break
    time.sleep(0.05)
check("text size: written, theme applied", (get("home/.config/glassine/text-size"), get("theme.log")), ("105", "white"))
both("text_smaller", "Text size from 105 % to 100 %", "The text size is now 100 %.")
err("smallest", ask("prepare", "text_smaller"), "The text is already at its smallest size (100 %).")
put("home/.config/glassine/text-size", "150\n")
err("largest", ask("prepare", "text_bigger"), "The text is already at its largest size (150 %).")

# -- Wi-Fi
reset()
both("wifi_off", "Turn Wi-Fi off", "Wi-Fi is now off.")
err("already off", ask("prepare", "wifi_off"), "Wi-Fi is already off.")
both("wifi_on", "Turn Wi-Fi on", "Wi-Fi is now on.")
err("already on", ask("prepare", "wifi_on"), "Wi-Fi is already on.")
put("nm-stuck", "")
err("the radio doesn't change", ask("run", "wifi_off"), "Wi-Fi didn't turn off.")
put("nm-broken", "")
err("nmcli failing: prepare", ask("prepare", "wifi_off"), "NetworkManager didn't answer.")
err("nmcli failing: run", ask("run", "wifi_off"), "Wi-Fi couldn't be turned off.")

# -- bad input
reset()
before = state()
for what, data in (("no JSON", "hello"), ("a list", "[]"), ("another version", '{"version": 2, "op": "run", "tool": "wifi_off"}'),
                   ("another op", '{"version": 1, "op": "do", "tool": "wifi_off"}'),
                   ("an unknown tool", '{"version": 1, "op": "run", "tool": "reboot"}'),
                   ("a tool that is a list", '{"version": 1, "op": "run", "tool": []}')):
    err(what, send(data), "Bad request.")
for tool, args in (("wifi_off", {"percent": 1}), ("set_light", {}), ("light_brighter", {}), ("text_bigger", {}),
                   ("set_light", {"percent": 50, "x": 1})):
    err("run %s %r" % (tool, args), ask("run", tool, args), "Bad arguments.")
for v in (101, -1, 50.0, "50", True):
    err("run set_light %r" % v, ask("run", "set_light", {"percent": v}), "percent must be a whole number from 0 to 100.")
err("run text_bigger 200", ask("run", "text_bigger", {"percent": 200}), "percent must be a whole number from 100 to 150.")
err("run text_bigger 103", ask("run", "text_bigger", {"percent": 103}), "Bad arguments.")
check("bad input changed nothing", state(), before)

# -- the opposite guard
err("opposite: prepare fails", ask("prepare", "wifi_on", said="WLAN aus"), "The person asked for the opposite: Wi-Fi off.")
# -- light_off, and light_darker where the words say off
reset()
both("light_off", "Screen light off", "The screen light is now off.")
check("light_off: written", get(BL + "br/brightness"), "0")
err("light_off when off", ask("prepare", "light_off"), "The screen light is already off.")
for said in ("Mach das Licht aus", "Licht aus bitte", "Mach das Licht aus, ich will schlafen", "Turn the light off",
             "turn off the light", "lights off", "ausschalten"):
    reset()
    check("light_darker with %r" % said, ask("prepare", "light_darker", said=said),
          {"ok": True, "summary": "Screen light off", "arguments": {"percent": 0}})
for said in ("Mach das Licht dunkler", "make it darker", "not so bright", "Licht aus? Nein, nur dunkler", ""):
    reset()
    check("light_darker with %r stays a step" % said, ask("prepare", "light_darker", said=said)["arguments"], {"percent": 20})
reset()
both("light_darker", "Screen light off", "The screen light is now off.", said="Mach das Licht aus")
reset()
err("run light_off with a level", ask("run", "light_off", {"percent": 50}), "Bad arguments.")
for said in ("Mach das Licht an", "turn on the light"):
    err("light_off against %r" % said, ask("prepare", "light_off", said=said),
        "The person asked for the opposite: the screen light on.")
put("power.conf", MANAGED)
put("light-run", "sunrise=-10\nsunset=100\n")
both("light_off", "Screen light from 60 % to 10 % (the lowest while it follows the time of day)",
     "The screen light is now 10 %.")

# -- the person is asked in the device's language, the model is told in English
if subprocess.run([sys.executable, "/src/tools/i18n", "compile", T + "/locale"]).returncode:
    sys.exit("FAIL the catalogues")
ENV.update(LANG="de_DE.UTF-8", GLASSINE_LOCALEDIR=T + "/locale")
reset()
check("device_status in German", ask("run", "device_status")["result"].splitlines()[:2], ["Battery: 69 %, charging", "Screen light: 40 %"])
both("light_darker", "Bildschirmlicht von 40 % auf 20 %", "The screen light is now 20 %.")
reset()
both("light_off", "Bildschirmlicht aus", "The screen light is now off.")
reset()
check("text_bigger in German", ask("prepare", "text_bigger")["summary"], "Textgröße von 100 % auf 105 %")
check("wifi_off in German", ask("prepare", "wifi_off")["summary"], "WLAN ausschalten")
err("text_smaller in German: what the model is told", ask("prepare", "text_smaller"), "The text is already at its smallest size (100 %).")
del ENV["LANG"]

# -- the subject guard
reset()
before = state()
for tool, said, message in (
        ("wifi_off", "Turn the light off", "The person asked about the screen light, not Wi-Fi."),
        ("wifi_off", "Mach das Licht aus", "The person asked about the screen light, not Wi-Fi."),
        ("light_darker", "WLAN aus", "The person asked about Wi-Fi, not the screen light."),
        ("light_off", "turn off the Wi-Fi", "The person asked about Wi-Fi, not the screen light."),
        ("light_off", "Internet aus", "The person asked about Wi-Fi, not the screen light."),
        ("set_light", "Schrift auf 120 %", "The person asked about the text size, not the screen light."),
        ("text_bigger", "Mehr Helligkeit bitte", "The person asked about the screen light, not the text size."),
        ("wifi_on", "a bigger font", "The person asked about the text size, not Wi-Fi.")):
    err("%s with %r" % (tool, said), ask("prepare", tool, {"percent": 50} if tool == "set_light" else None, said), message)
check("refused: nothing changed", state(), before)

# -- other lights: one backlight of one colour; a screen that shines by itself
shutil.rmtree(T + "/sys/class/backlight")
put("power.conf", "power_key=suspend\n")
for n, v in (("type", "raw"), ("max_brightness", "100"), ("brightness", "25")):
    put("sys/class/backlight/one/" + n, v + "\n")
both("light_brighter", "Screen light from 50 % to 70 %", "The screen light is now 70 %.")
check("one backlight: along the curve, no warmth kept", (get("sys/class/backlight/one/brightness"), get("power.conf")),
      ("51", "power_key=suspend\nlight_br=20"))
ENV["GLASSINE_DISPLAY_CONF"] = T + "/display.conf"
put("display.conf", "kind=drm\n")
both("light_off", "Screen light from 70 % to 5 %", "The screen light is now 5 %.")
err("a screen that shines by itself stays readable", ask("prepare", "light_off"), "The screen light is already 5 %.")

# -- the declaration against the program and the contract
with open(DECLARATION) as f:
    d = json.load(f)
check("declaration: id, version, command", (d["id"], d["version"], d["command"]),
      ("org.glassine.Settings", 1, ["/usr/bin/glassine-settings", "tools"]))
check("declaration: the program knows every tool",
      [t["name"] for t in d["tools"] if ask("prepare", t["name"], {"percent": 60} if t["name"] == "set_light" else None).get("error") == "Bad request."], [])
check("declaration: only device_status changes nothing", [t["name"] for t in d["tools"] if not t["changes"]],
      ["device_status"])
check("declaration: only set_light has arguments",
      [(t["name"], t["parameters"]["required"]) for t in d["tools"] if t["parameters"]["properties"]],
      [("set_light", ["percent"])])

shutil.rmtree(T)
sys.exit(fail)
