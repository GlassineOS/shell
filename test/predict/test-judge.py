# SPDX-License-Identifier: GPL-2.0-or-later
# (see test.sh) test-judge.py PREDICTOR TOOLDIR WORKDIR
# The judge models and the rerank request (docs/predictor.md): the program's scorer against the
# reference scorer (tools/judge-model/judge.py) on the corpus and on garbage, the quantisation
# bound, the rerank rule and its edge cases, private fields, the setting, a missing or hostile
# model file, and random requests: the predictor answers every line and never dies.
import os
import random
import select
import subprocess
import sys
import tempfile

BIN, TOOLS, WORK = sys.argv[1:4]
sys.path.insert(0, TOOLS)
import judge as J  # noqa: E402

failed = 0


def check(name, got, want):
    global failed
    if got == want:
        print("ok   " + name)
    else:
        failed = 1
        print("FAIL " + name)
        print("     got:  %r" % (got,))
        print("     want: %r" % (want,))


def esc(s):
    return s.replace("\\", "\\\\").replace("\t", "\\t").replace("\n", "\\n").replace("\r", "\\r")


def build(lang, corpus, out, extra=()):
    r = subprocess.run([sys.executable, "-I", os.path.join(TOOLS, "build.py"), "-v", "300", "-p", "0", "-q", "0",
                        *extra, "--check", corpus, lang, out, corpus], capture_output=True, text=True, timeout=300)
    assert r.returncode == 0, r.stderr
    return r.stderr


class Pred:
    def __init__(self, models, conf=None):
        self.root = tempfile.mkdtemp(prefix="judge-")
        self.env = dict(os.environ, XDG_DATA_HOME=self.root + "/data", XDG_CONFIG_HOME=self.root + "/conf",
                        HOME=self.root, GLASSINE_PREDICT_MODELS=models)
        if conf:
            os.makedirs(self.root + "/conf/glassine")
            open(self.root + "/conf/glassine/predict.conf", "w").write(conf)
        self.p = subprocess.Popen([BIN], env=self.env, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                  stderr=subprocess.PIPE)
        self.buf = b""

    def line(self, timeout=5.0):
        while b"\n" not in self.buf:
            r, _, _ = select.select([self.p.stdout], [], [], timeout)
            if not r:
                return None
            chunk = os.read(self.p.stdout.fileno(), 65536)
            if not chunk:
                return None
            self.buf += chunk
        line, self.buf = self.buf.split(b"\n", 1)
        return line.decode()

    def ask(self, req):
        self.p.stdin.write((req + "\n").encode() if isinstance(req, str) else req + b"\n")
        self.p.stdin.flush()
        return self.line()

    def close(self):
        self.p.stdin.close()
        rest = self.p.stdout.read()
        err = self.p.stderr.read().decode()
        return self.p.wait(timeout=10), rest.decode(), err


def rr(rid, readings, before="", langs="en", field="normal", line="-"):
    f = ["rerank", rid, langs, field, line, esc(before), str(len(readings))]
    for t, ink, ch in readings:
        f += [esc(t), "%g" % ink, "-" if ch is None else "%g" % ch]
    return "\t".join(f)


# ---- models: a small English and German judge from the test corpora
models = os.path.join(WORK, "models")
os.makedirs(models, exist_ok=True)
en_c, de_c = os.path.join(os.path.dirname(os.path.abspath(__file__)), "corpus.txt"), \
    os.path.join(os.path.dirname(os.path.abspath(__file__)), "corpus-de.txt")
log = build("en", en_c, models + "/en.gjm")
build("de", de_c, models + "/de.gjm")
worst = float(log.split("largest ")[1].split()[0])
check("quantising the probabilities to a byte moves a token by 0.1 nats at most", worst < 0.1, True)
# the same sources, the same bytes
build("en", en_c, WORK + "/again.gjm")
check("the same corpus and options give the same bytes", open(WORK + "/again.gjm", "rb").read() == open(models + "/en.gjm", "rb").read(), True)
# a held-out sentence is not trained on
import hashlib  # noqa: E402
first = open(en_c).readline().strip()
hf = WORK + "/hold.sha256"
open(hf, "w").write(hashlib.sha256(" ".join(first.split()).casefold().encode()).hexdigest() + "\n")
log2 = subprocess.run([sys.executable, "-I", os.path.join(TOOLS, "build.py"), "-v", "300", "-x", hf, "en", WORK + "/h.gjm", en_c],
                      capture_output=True, text=True).stderr
check("a sentence whose hash is in the holdout list is left out", "1 held out by hash" in log2, True)

# ---- the program's scorer is the reference scorer
rnd = random.Random(7)
corpus = [l.strip() for l in open(en_c) if l.strip()]
texts = list(corpus)
for _ in range(60):
    w = rnd.choice(corpus).split()
    rnd.shuffle(w)
    texts.append(" ".join(w))
texts += ["", "   ", "x", "ünïcödé wörds ßß", "日本語 text 123 4.5 e-mail@x.org", "a" * 200, "I would\tlike  to  go",
          "\u2581\u2581 odd", "R2D2 4th", "Zürich Müller-Lüdenscheidt", "\U0001f600 emoji"]
pairs = [("", t) for t in texts] + [(rnd.choice(corpus), t) for t in texts[:60]] + [("I would like to ", "go home now.")]
inp = "".join(b + "\t" + t + "\n" for b, t in pairs)
env = dict(os.environ, GLASSINE_PREDICT_MODELS=models)
out = subprocess.run([BIN, "judge", "en"], input=inp, capture_output=True, text=True, env=env, timeout=60)
res = [l.split("\t") for l in out.stdout.splitlines()]
ref = J.Judge(open(models + "/en.gjm", "rb").read())
worst_d, bad_n = 0.0, 0
for (b, t), (lp, nt) in zip(pairs, res):
    rl, rn = ref.logp(b, t)
    bad_n += rn != int(nt)
    worst_d = max(worst_d, abs(rl - float(lp)))
check("the judge command answered every pair", len(res), len(pairs))
check("the program and the reference agree: tokens", bad_n, 0)
check("the program and the reference agree: log-probability within 1e-9", worst_d < 1e-9, True)
better = ref.logp("I would like to ", "go home now.")[0] > ref.logp("I would like to ", "ho gome wno.")[0]
check("a sentence of the corpus is likelier than its letters shuffled", better, True)

# ---- the rerank request
p = Pred(models)
check("hello 3", p.ask("hello\th\t3"), "hello\th\t3")
good, bad = "I would like to go home now.", "I wou1d Iike to go horne now."
r = p.ask(rr("a1", [(bad, -1.0, 0.0), (good, -1.2, 0.0)]))
check("the judge puts the likelier text first when the ink is near", r.split("\t")[:3], ["rerank", "a1", "1,0"])
check("the margin is a number", float(r.split("\t")[3]) > 0, True)
r = p.ask(rr("a2", [(bad, -1.0, 0.0), (good, -30.0, 0.0)]))
check("a reading whose ink is more than 8 below the best never competes", r, "rerank\ta2\t0,1\t-")
r = p.ask(rr("a3", [(bad, -1.0, 0.0), (good, -12.0, 0.0), ("x y", -2.0, None)]))
check("the readings out of the margin follow in their own order", r.split("\t")[2].split(",")[-1], "1")
check("one reading: that one, no margin", p.ask(rr("a4", [(good, -1.0, 0.0)])), "rerank\ta4\t0\t-")
check("empty text and no character score are fine", p.ask(rr("a5", [("", -1.0, None), (good, -1.0, None)])).startswith("rerank\ta5\t"), True)
check("equal scores keep the request's order", p.ask(rr("a6", [(good, -1.0, 0.0), (good, -1.0, 0.0)])), "rerank\ta6\t0,1\t0.000")
check("the character score counts", p.ask(rr("a7", [(good, -1.0, -20.0), (good, -1.0, 0.0)])).split("\t")[2], "1,0")
r = p.ask(rr("g1", [("ich möchte nach hause gehen", -1.0, 0.0), ("ich mochte nach hause gehen", -1.0, 0.0)], langs="de", line="de"))
check("the line's language picks its judge", r.split("\t")[:2], ["rerank", "g1"])
# private and unsuggested fields
for fld in ("password", "pin", "normal,sensitive_data", "normal,hidden_text", "digits", "number", "phone", "date"):
    check("field %s: drop" % fld, p.ask(rr("f1", [(good, -1.0, 0.0), (bad, -1.0, 0.0)], field=fld)), "drop\tf1")
check("terminal and name fields rerank", p.ask(rr("f2", [(bad, -1.0, 0.0), (good, -1.0, 0.0)], field="terminal")).split("\t")[2], "1,0")
check("an unknown purpose reranks (as predict suggests)", p.ask(rr("f3", [(bad, -1.0, 0.0), (good, -1.0, 0.0)], field="somethingnew")).split("\t")[2], "1,0")
check("an email field reranks by default", p.ask(rr("f4", [(bad, -1.0, 0.0), (good, -1.0, 0.0)], field="email")).split("\t")[2], "1,0")
# wrong lines
for name, line, want in [
    ("K 0", "rerank\tw1\ten\tnormal\t-\t\t0", "error\tw1\tbad-line"),
    ("K 17", rr("w2", [(good, -1, 0)] * 17), "error\tw2\tbad-line"),
    ("K and the fields differ", rr("w3", [(good, -1, 0)]) + "\textra", "error\tw3\tbad-line"),
    ("ink not a number", "\t".join(["rerank", "w4", "en", "normal", "-", "", "1", good, "abc", "0"]), "error\tw4\tbad-line"),
    ("ink infinite", "\t".join(["rerank", "w5", "en", "normal", "-", "", "1", good, "inf", "0"]), "error\tw5\tbad-line"),
    ("ink nan", "\t".join(["rerank", "w6", "en", "normal", "-", "", "1", good, "nan", "0"]), "error\tw6\tbad-line"),
    ("char score not a number", "\t".join(["rerank", "w7", "en", "normal", "-", "", "1", good, "-1", "x"]), "error\tw7\tbad-line"),
    ("bad language", rr("w8", [(good, -1, 0)], langs="EN"), "error\tw8\tbad-lang"),
    ("bad line language", rr("w9", [(good, -1, 0)], line="E!"), "error\tw9\tbad-lang"),
    ("bad field", rr("w10", [(good, -1, 0)], field="Normal"), "error\tw10\tbad-field"),
    ("bad escape", rr("w11", [(good, -1, 0)]).replace(good, "a\\q"), "error\tw11\tbad-escape"),
    ("a text over 512 bytes", rr("w12", [("a" * 513, -1, 0)]), "error\tw12\tbad-line"),
    ("too few fields", "rerank\tw13\ten", "error\tw13\tbad-line"),
]:
    check("wrong line: " + name, p.ask(line), want)
p.ask("hello\th2\t3")
check("still alive after the wrong lines", p.ask(rr("z1", [(good, -1, 0)])), "rerank\tz1\t0\t-")
check("a version 2 hello: rerank is unknown", (p.ask("hello\th3\t2"), p.ask(rr("z2", [(good, -1, 0)]))),
      ("hello\th3\t2", "error\tz2\tunknown-verb"))
check("version 2 still answers predict as before", p.ask("predict\tz3\ten\tnormal\tI would like to \t").startswith("predict\tz3"), True)
code, _, err = p.close()
check("exit 0 and nothing typed on stderr", (code, err), (0, ""))

# no model: the request's order; a setting: drop
empty = tempfile.mkdtemp()
p = Pred(empty)
p.ask("hello\th\t3")
check("no judge: the order is the request's", p.ask(rr("n1", [(bad, -1.0, 0.0), (good, -1.0, 0.0)])), "rerank\tn1\t0,1\t-")
p.close()
p = Pred(models, conf="rerank = off\n")
p.ask("hello\th\t3")
check("rerank = off: drop", p.ask(rr("o1", [(bad, -1.0, 0.0), (good, -1.0, 0.0)])), "drop\to1")
open(p.root + "/conf/glassine/predict.conf", "w").write("rerank = on\n")
check("the setting is read at the next request", p.ask(rr("o2", [(bad, -1.0, 0.0), (good, -1.0, 0.0)])).split("\t")[2], "1,0")
p.close()
check("learning off writes nothing either way", not os.path.exists(p.root + "/data"), True)

# ---- hostile judge files: never a crash, never a hang
good_bytes = open(models + "/en.gjm", "rb").read()
variants = [b"", good_bytes[:10], good_bytes[:88], good_bytes[: len(good_bytes) // 2], good_bytes[:-1], b"GJM1" + os.urandom(500)]
for _ in range(300):
    b = bytearray(good_bytes)
    for _ in range(rnd.choice([1, 1, 2, 5, 20])):
        i = rnd.randrange(len(b)) if rnd.random() < 0.5 else rnd.randrange(min(len(b), 200))
        b[i] = rnd.randrange(256)
    variants.append(bytes(b))
for _ in range(100):
    b = bytearray(good_bytes)
    i = rnd.randrange(36, 84)
    b[i:i + 4] = os.urandom(4)
    variants.append(bytes(b))
crashes, hangs = 0, 0
d = tempfile.mkdtemp()
for v in variants:
    open(d + "/en.gjm", "wb").write(v)
    try:
        q = subprocess.run([BIN, "judge", "en"], input="I would\tlike to go\n\tR2D2\n", capture_output=True, text=True,
                           env=dict(os.environ, GLASSINE_PREDICT_MODELS=d), timeout=10)
        crashes += q.returncode not in (0, 1)
    except subprocess.TimeoutExpired:
        hangs += 1
check("300+ damaged judge files: no crash", crashes, 0)
check("... and no hang", hangs, 0)
# the served path: a damaged file gives the request's order and one line on stderr
open(d + "/en.gjm", "wb").write(good_bytes[: len(good_bytes) // 2])
p = Pred(d)
p.ask("hello\th\t3")
r = p.ask(rr("h1", [(bad, -1.0, 0.0), (good, -1.0, 0.0)]))
code, _, err = p.close()
check("a damaged judge: the request's order, one line on stderr", (r, code, err.count("\n")), ("rerank\th1\t0,1\t-", 0, 1))

# ---- random requests: every line answered, the predictor stays up
p = Pred(models)
p.ask("hello\th\t3")
n_ok = 0
for i in range(400):
    kind = rnd.randrange(4)
    if kind == 0:
        line = os.urandom(rnd.randrange(1, 200)).replace(b"\n", b" ")
    elif kind == 1:
        k = rnd.randrange(0, 20)
        f = ["rerank", "r%d" % i, rnd.choice(["en", "de", "en,de", "", "x"]), rnd.choice(["normal", "password", "zz!", ""]),
             rnd.choice(["-", "en", "de", "??"]), "ctx", str(k)]
        for _ in range(k * 3 + rnd.choice([0, 0, 0, 1, -1])):
            f.append(rnd.choice(["abc", "", "-1.5", "nan", "1e999", "-", "ü" * 300, "0", "\\", "\\t"]))
        line = "\t".join(f).encode()
    elif kind == 2:
        line = rr("r%d" % i, [(rnd.choice([good, bad, "", "\u2581", "x" * 400]), rnd.uniform(-20, 0), rnd.choice([None, rnd.uniform(-9, 3)]))
                              for _ in range(rnd.randrange(1, 17))], before=rnd.choice(["", "w " * 300, "ü", "\x01"])).encode()
    else:
        line = ("rerank\tr%d\ten\tnormal\t-\t\t1\t" % i).encode() + os.urandom(30).replace(b"\n", b" ").replace(b"\t", b" ")
    r = p.ask(line)
    n_ok += r is not None and r.split("\t")[0] in ("rerank", "drop", "error")
check("400 random requests: every one answered with a line of the contract", n_ok, 400)
check("... and the predictor still answers", p.ask(rr("last", [(good, -1, 0)])), "rerank\tlast\t0\t-")
code, _, err = p.close()
check("... and exits 0", code, 0)

# sixteen readings and a long context
p = Pred(models)
p.ask("hello\th\t3")
big = rr("big", [(good, -1.0 - i / 10, 0.0) for i in range(16)], before="word " * 200)
check("sixteen readings and a long context are fine", p.ask(big).split("\t")[:2], ["rerank", "big"])
p.close()
sys.exit(failed)
