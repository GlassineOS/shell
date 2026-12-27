# SPDX-License-Identifier: GPL-2.0-or-later
"""The Rust Settings by hand, for tests: commands to its test program (rust/settings/src/finger.rs),
which draws the page, finds a text on it and taps there. No display."""
import json
import subprocess
import time


def pump(until, timeout=60):
    end = time.monotonic() + timeout
    while not until():
        if time.monotonic() > end:
            return False
        time.sleep(0.1)
    return True


class Settings:
    """the driver: one command, then the page as it is"""

    def __init__(self, driver, log=None, env=None):
        self.p = subprocess.Popen([driver, "--ignored", "--exact", "finger::drive", "--nocapture"], stdin=subprocess.PIPE,
                                  stdout=subprocess.PIPE, stderr=open(log, "a") if log else None, text=True, env=env)

    def do(self, cmd):
        self.p.stdin.write(cmd + "\n")
        self.p.stdin.flush()
        for line in self.p.stdout:
            if line.startswith("DRIVE "):
                self.s = json.loads(line[6:])
                return self.s
        raise RuntimeError("the driver ended")

    def tap(self, text):
        if not self.do("tap " + text)["ok"]:
            raise RuntimeError("nothing to tap at %r on %s: %r" % (text, self.s["page"], [t[0] for t in self.s["texts"]]))

    def sees(self, text):
        return any(text in t[0] for t in self.do("look")["texts"])

    def offers(self, text):
        return any(t == [text, True] for t in self.do("look")["texts"])

    def switch(self, name):
        """what the switch of that name says"""
        t = [t[0] for t in self.do("look")["texts"]]
        return next((x for x in t[t.index(name):] if x in ("On", "Off")), None)

    def of(self, kind):
        return [r[1] for r in self.do("look")["rows"] if r[0] == kind]

    def comes(self, text, timeout=60):
        ok = pump(lambda: self.sees(text), timeout)
        if not ok:
            print("  (wanted %r; on %s: %r)" % (text, self.s["page"], [t[0] for t in self.s["texts"]]))
        return ok

    def on(self, page, timeout=60):
        ok = pump(lambda: self.do("look")["page"] == page, timeout)
        if not ok:
            print("  (on %s, wanted %s: %r)" % (self.s["page"], page, [t[0] for t in self.s["texts"]]))
        return ok

    def end(self):
        self.p.stdin.close()
        self.p.wait(20)
