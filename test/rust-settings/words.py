# SPDX-License-Identifier: GPL-2.0-or-later
"""The learned words and predict.conf on Settings' Keyboard pages, with the glassine-predict of this
repository and stand-ins for the handwriting recognizer, xdg-mime and xdg-open.
    python3 words.py DRIVER      (DRIVER: see driver.py)"""
import os
import shutil
import subprocess
import sys
import tempfile

from driver import Settings, pump

fail = 0


def check(what, ok):
    global fail
    print(("ok   " if ok else "FAIL ") + what, flush=True)
    fail |= not ok


T = tempfile.mkdtemp()
H, CONF, STORE, BIN = T + "/home", T + "/config/glassine/predict.conf", T + "/data/glassine/predict", T + "/bin"
for d in (H, os.path.dirname(CONF), BIN, T + "/models"):
    os.makedirs(d)
SRC = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../src/")
subprocess.run(["gcc", "-O1", "-o", BIN + "/glassine-predict"] + [SRC + f for f in ("glassine-predict.c", "predict/store.c", "predict/judge.c")] + ["-lm"], check=True)
for c, n in (("en", 40000), ("de", 30000)):
    with open(T + "/models/%s.gpm" % c, "wb") as f:
        f.write(b"GLPM" + (1).to_bytes(4, "little") + c.encode().ljust(8, b"\0") + n.to_bytes(4, "little") + b"\0" * 64)
with open(T + "/models/fr.gpm", "wb") as f:
    f.write(b"junk")


def program(name, text):
    with open(BIN + "/" + name, "w") as f:
        f.write("#!/bin/sh\nT=%s\n%s\n" % (T, text))
    os.chmod(BIN + "/" + name, 0o755)


def put(name, text):
    with open(name, "w") as f:
        f.write(text)


def get(name):
    with open(name) as f:
        return f.read()


program("xdg-mime", '[ "$*" = "query default inode/directory" ] && [ -e $T/mime ] && echo files.desktop; exit 0')
program("xdg-open", 'echo "$*" > $T/opened')
program("glassine-handwriting", 'case "$*" in "samples stats") printf "learning\\ton\\nsamples\\t%s\\nwriters\\t%s\\n" $(cat $T/hw);; "samples erase") echo "0 2" > $T/hw; echo erase >> $T/hw.log;; *) exit 2;; esac')
put(T + "/hw", "5 2")
put(CONF, "# keep me\nlearning = off\naddresses = off\nsuggestions = off\nhandwriting = 0\n")
os.chmod(CONF, 0o600)
env = dict(os.environ, HOME=H, XDG_CONFIG_HOME=T + "/config", XDG_DATA_HOME=T + "/data", GLASSINE_PREDICT_MODELS=T + "/models", PATH=BIN + ":" + os.environ["PATH"])
# (without any font Pango measures lines at random)
os.makedirs(T + "/data")
os.symlink(os.path.expanduser("~/.local/share/fonts"), T + "/data/fonts")
s = Settings(sys.argv[1], env=env)


def show(page):
    s.do("go " + page)


show("keyboard")
check("the switches as predict.conf has them", [s.switch(n) for n in ("Suggestions", "Handwriting", "Learn as I go")] == ["Off"] * 3)
for n in ("Suggestions", "Handwriting", "Learn as I go", "Suggest & learn"):
    s.tap(n)
check("changed there, the comment kept, still private", get(CONF) == "# keep me\nlearning = on\naddresses = learn\nsuggestions = on\nhandwriting = on\n" and os.stat(CONF).st_mode & 0o777 == 0o600)
show("kb-langs")
check("installed: valid models only, with their words", s.of("tog") == ["English", "Deutsch"] and s.sees("30,000 words") and s.switch("Deutsch") == "Off")
s.tap("Deutsch")
check("a language on: in the rows' order", get(CONF).endswith("languages = en,de\n"))
s.tap("Deutsch")
s.tap("English")
check("the last one can't go off", s.comes("At least one language", 5) and get(CONF).endswith("languages = en\n"))
s.tap("OK")
s.tap("Deutsch")

show("kb-words")
check("no folder yet: it says so, nothing to forget, and none is made", s.comes("No words are learned yet.", 10) and not s.offers("Forget") and not os.path.exists(STORE))
os.makedirs(STORE)
WORDS = "glassine-words 1 0\n" + "".join("w\ten\tword%s\t%d\t20700\n" % (c, i + 1) for i, c in enumerate("abcde")) + \
    "w\tde\tHaus\t4\t20760\nw\tfr\tmerci\t1\t20500\nx\t*\tteh\nx\t*\tgonna\nnot a line it knows\n"
put(STORE + "/words", WORDS)
show("kb-words")


def after(name):
    t = [t[0] for t in s.do("look")["texts"]]
    return t[t.index(name) + 1] if name in t else None


check("the counts of the predictor's own list", s.comes("7 words", 10) and
      [after(n) for n in ("English", "Deutsch", "Français", "In all", "Removed", "Last learned")] == ["5 words", "1 word", "1 word", "7 words", "2 words", "3 November 2026"])
check("nothing opens folders: the path, with Copy", s.sees(STORE) and s.offers("Copy") and s.sees("Nothing on this system opens folders."))
s.tap("Copy")
check("... once copied it says so", s.sees("Copied"))
put(T + "/mime", "")
show("kb-words")
s.comes("Open the word folder", 10)
s.tap("Open the word folder")
check("the folder is opened", pump(lambda: os.path.exists(T + "/opened"), 5) and get(T + "/opened").strip() == STORE)
show("keyboard")
check("the Keyboard page counts them, and the person's samples", s.comes("7 words · 5 handwriting samples · 2 removed", 10) and s.sees("7 words · 2 removed"))
check("... and says other writers' stay", s.sees("Handwriting of 2 other writers is kept"))
show("kb-words")
s.tap("Forget")
check("Forget asks", s.sees("Forget all learned words?") and s.sees("list of removed words"))
s.tap("Forget")
check("... then nothing is left but the file's first line", s.comes("Nothing yet", 10) and get(STORE + "/words") == "glassine-words 1 1\n" and not s.offers("Forget"))
check("... the handwriting untouched", not os.path.exists(T + "/hw.log"))
put(STORE + "/words", WORDS)
show("keyboard")
s.comes("7 words · 2 removed", 10)
s.tap("Erase")
s.tap("Erase")
check("Erase: the words and the person's samples", s.comes("None yet", 10) and get(T + "/hw.log") == "erase\n" and s.sees("Handwriting of 2 other writers is kept") and not s.offers("Erase"))
put(T + "/hw", "0 1")
show("keyboard")
check("one other writer", s.comes("Handwriting of 1 other writer is kept", 10))
program("glassine-handwriting", "exit 1")
show("keyboard")
check("a failing recognizer: nothing is said of handwriting samples", pump(lambda: not s.sees("other writer"), 10))
put(STORE + "/words", WORDS)
program("glassine-predict", 'case "$2" in list) printf "en\\tokay\\t96\\t20406\\n";; removed) ;; *) echo "glassine-predict: words: the store can\'t be written" >&2; exit 1;; esac')
show("kb-words")
s.comes("1 word", 10)
pump(lambda: s.offers("Forget"), 10)
s.tap("Forget")
s.tap("Forget")
check("a failing erase: said, with the reason", s.comes("Could not forget the learned words", 10) and s.sees("the store can't be written"))
s.tap("OK")
program("glassine-predict", "exit 127")
show("kb-words")
check("no predictor: said", s.comes("Word suggestions aren’t installed on this system.", 10))
s.end()
shutil.rmtree(T)
sys.exit(fail)
