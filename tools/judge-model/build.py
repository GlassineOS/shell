# SPDX-License-Identifier: GPL-2.0-or-later
"""Builds a judge file (judge.py documents the format) from plain text, one sentence per line:

  build.py [-v TOKENS] [-p PRUNE] [-x HOLDOUT]... [--check FILE] LANG OUT.gjm CORPUS...

BPE tokens (the alphabet, then merges up to TOKENS in all), a 3-gram model with Kneser-Ney
discounts (one per order, from the counts of counts) interpolated through the orders, the
3-grams seen PRUNE times or less (-p) and bigrams with a count of Q or less (-q) not stored, nor the
contexts left with no stored 3-gram (-e keeps them),
every probability in a byte. HOLDOUT is a file of sha256 lines of texts that must not be
trained on (the texts the model is tested with): the lowercase hex of
sha256(" ".join(text.split()).casefold()). Same text, same options, same bytes.
--check FILE (sentences held out of the corpus): prints the model's mean log-probability
per token and how far the bytes are from the model before they were quantised.
"""
import hashlib
import math
import struct
import sys
from collections import Counter, defaultdict

sys.path.insert(0, __import__("os").path.dirname(__import__("os").path.abspath(__file__)))
import judge as J


def norm_hash(text):
    return hashlib.sha256(" ".join(text.split()).casefold().encode("utf-8")).hexdigest()


def train_tokenizer(lines, vocab):
    """the alphabet and the BPE merges of the corpus: (chars, classes, merges, V)"""
    freq = Counter()
    for l in lines:
        freq.update(c for c in l if c not in J.WS and c != "\x00")
    chars = sorted(c for c, n in freq.items() if n >= 3 and not (0xD800 <= ord(c) < 0xE000))
    chars = sorted(set(chars) | {J.SPACE})
    cl = {c: J.cls(c) for c in chars}
    alpha = {c: 3 + i for i, c in enumerate(chars)}
    print(f"alphabet {len(chars)}", file=sys.stderr)
    runc = Counter()
    for l in lines:
        for w in J.split_words(l):
            for r in J.word_runs(w, lambda c: cl.get(c, 2)):
                runc[tuple(alpha.get(c, J.UNK) for c in r)] += 1
    merges = []
    nextid = 3 + len(chars)
    words = [[list(r), n] for r, n in sorted(runc.items())]
    pairs = Counter()
    where = defaultdict(set)
    for wi, (r, n) in enumerate(words):
        for i in range(len(r) - 1):
            if r[i] and r[i + 1]:
                pairs[(r[i], r[i + 1])] += n
                where[(r[i], r[i + 1])].add(wi)
    while nextid < vocab and pairs:
        (x, y), n = max(pairs.items(), key=lambda kv: (kv[1], -kv[0][0], -kv[0][1]))
        if n < 2:
            break
        merges.append((x, y))
        for wi in sorted(where[(x, y)]):
            r, cnt = words[wi]
            for i in range(len(r) - 1):
                if r[i] and r[i + 1]:
                    pairs[(r[i], r[i + 1])] -= cnt
            # the leftmost pair first, as the encoder does
            i, new = 0, []
            while i < len(r):
                if i < len(r) - 1 and r[i] == x and r[i + 1] == y:
                    new.append(nextid)
                    i += 2
                else:
                    new.append(r[i])
                    i += 1
            words[wi][0] = new
            for i in range(len(new) - 1):
                p = (new[i], new[i + 1])
                pairs[p] += cnt
                where[p].add(wi)
        pairs = Counter({k: v for k, v in pairs.items() if v > 0})
        where.pop((x, y), None)
        nextid += 1
    print(f"tokens {nextid} (merges {len(merges)})", file=sys.stderr)
    return chars, cl, merges, nextid


class Counts:
    """what the corpus says: trigram counts and the continuation counts below them"""

    def __init__(self, lines, enc):
        tri = Counter()
        for l in lines:
            t = [J.BOS, J.BOS] + enc(l) + [J.EOS]
            for i in range(2, len(t)):
                tri[(t[i - 2] << 24) | (t[i - 1] << 12) | t[i]] += 1
        cont2 = Counter(k & 0xFFFFFF for k in tri)
        cont1 = Counter(k & 0xFFF for k in cont2)
        self.tri, self.cont2, self.cont1 = tri, cont2, cont1

    def model(self, V, prune3, prune2, keep_empty):
        """the probabilities as the file will say them (floats): a dict for build_file"""
        def disc(counts):
            c = Counter(counts)
            n1, n2 = c.get(1, 0), c.get(2, 0)
            return n1 / (n1 + 2 * n2) if n1 + n2 else 0.5
        tri, cont2, cont1 = self.tri, self.cont2, self.cont1
        D3, D2, D1 = disc(tri.values()), disc(cont2.values()), disc(cont1.values())
        tot1 = sum(cont1.values())
        ph1 = [0.0] * V
        for t, c in cont1.items():
            ph1[t] = max(c - D1, 0) / tot1
        gamma1 = D1 * len(cont1) / tot1
        tot2, n12 = Counter(), Counter()
        for k, c in cont2.items():
            tot2[k >> 12] += c
            n12[k >> 12] += 1
        g2 = [0.0] * V
        for b in tot2:
            g2[b] = D2 * n12[b] / tot2[b]
        ph2 = {k: max(c - D2, 0) / tot2[k >> 12] for k, c in cont2.items() if c > prune2}
        tot3, n13 = Counter(), Counter()
        for k, c in tri.items():
            tot3[k >> 12] += c
            n13[k >> 12] += 1
        ph3 = {k: (c - D3) / tot3[k >> 12] for k, c in tri.items() if c > prune3}
        have = {k >> 12 for k in ph3}
        g3 = {b: D3 * n13[b] / tot3[b] for b in tot3 if keep_empty or b in have}
        return dict(gamma1=gamma1, ph1=ph1, g2=g2, ph2=ph2, g3=g3, ph3=ph3, tot2=tot2, D=(D1, D2, D3))


def pfloat(m, a, b, c):
    p = m["ph1"][c] + m["gamma1"] * J.LOW
    if b in m["tot2"]:
        p = m["ph2"].get((b << 12) | c, 0.0) + m["g2"][b] * p
    ctx = (a << 12) | b
    if ctx in m["g3"]:
        p = m["ph3"].get((ctx << 12) | c, 0.0) + m["g3"][ctx] * p
    return p


def main(argv):
    vocab, prune, prune2, keep_empty, hold, check = 4000, 2, 1, False, [], None
    a = argv[1:]
    while a and a[0].startswith("-"):
        o = a.pop(0)
        if o == "-v": vocab = int(a.pop(0))
        elif o == "-p": prune = int(a.pop(0))
        elif o == "-q": prune2 = int(a.pop(0))
        elif o == "-e": keep_empty = True
        elif o == "-x": hold.append(a.pop(0))
        elif o == "--check": check = a.pop(0)
        else: sys.exit("unknown option " + o)
    if len(a) < 3:
        sys.exit(__doc__)
    lang, out, corpora = a[0], a[1], a[2:]
    banned = set()
    for h in hold:
        banned |= {l.strip() for l in open(h, encoding="utf-8") if len(l.strip()) == 64}
    lines, dropped = [], 0
    for c in corpora:
        for l in open(c, encoding="utf-8"):
            l = l.strip("\r\n")
            if not l.strip():
                continue
            if banned and norm_hash(l) in banned:
                dropped += 1
                continue
            lines.append(l)
    print(f"{lang}: {len(lines)} sentences, {dropped} held out by hash", file=sys.stderr)
    chars, cl, merges, V = train_tokenizer(lines, vocab)
    enc = J.Judge(build_file(chars, cl, merges, V, None)).encode
    counts = Counts(lines, enc)
    print(f"trigram types {len(counts.tri)}", file=sys.stderr)
    m = counts.model(V, prune, prune2, keep_empty)
    blob = build_file(chars, cl, merges, V, m)
    open(out, "wb").write(blob)
    print(f"{out}: {len(blob)} bytes, order-2 entries {len(m['ph2'])}, order-3 contexts {len(m['g3'])}, "
          f"order-3 entries {len(m['ph3'])}; discounts {m['D'][0]:.3f} {m['D'][1]:.3f} {m['D'][2]:.3f}", file=sys.stderr)
    print(hashlib.sha256(blob).hexdigest(), out)
    if check:
        j = J.Judge(blob)
        tot, worst, cnt, sumerr = 0.0, 0.0, 0, 0.0
        for l in open(check, encoding="utf-8"):
            l = l.strip("\r\n")
            if not l.strip():
                continue
            t = [J.BOS, J.BOS] + j.encode(l) + [J.EOS]
            for i in range(2, len(t)):
                pf = pfloat(m, t[i - 2], t[i - 1], t[i])
                pq = j.prob(t[i - 2], t[i - 1], t[i])
                tot += math.log(pq)
                e = abs(math.log(pf) - math.log(pq))
                worst, sumerr, cnt = max(worst, e), sumerr + e, cnt + 1
        print(f"check: {cnt} tokens, mean ln P {tot / cnt:.4f}, quantisation error mean {sumerr / cnt:.4f} largest {worst:.4f} nats",
              file=sys.stderr)


def build_file(chars, cl, merges, V, m):
    """the bytes; m None: only what the tokenizer needs (the model parts empty)"""
    nalpha, nmerge = len(chars), len(merges)
    alpha = b"".join(struct.pack("<IB3x", ord(c), cl[c]) for c in chars)
    mg = b"".join(struct.pack("<HH", a, b) for a, b in merges)
    if m is None:
        uni = g2 = bytes(V)
        s2, t2, q2, k3, g3, s3, t3, q3, gamma1 = [0] * (V + 1), [], b"", [], b"", [0], [], b"", 0.0
    else:
        gamma1 = m["gamma1"]
        uni = bytes(J.code(p) for p in m["ph1"])
        g2 = bytes(J.code(m["g2"][b]) if b in m["tot2"] else 0 for b in range(V))
        by = defaultdict(list)
        for k, p in m["ph2"].items():
            if p > 0:
                by[k >> 12].append((k & 0xFFF, p))
        s2, t2, q2 = [0], [], bytearray()
        for b in range(V):
            for t, p in sorted(by.get(b, [])):
                t2.append(t)
                q2.append(J.code(p))
            s2.append(len(t2))
        q2 = bytes(q2)
        keys = sorted(m["g3"])
        k3, g3, s3, t3, q3 = keys, bytes(J.code(m["g3"][k]) for k in keys), [0], [], bytearray()
        by = defaultdict(list)
        for k, p in m["ph3"].items():
            by[k >> 12].append((k & 0xFFF, p))
        for k in keys:
            for t, p in sorted(by.get(k, [])):
                t3.append(t)
                q3.append(J.code(p))
            s3.append(len(t3))
        q3 = bytes(q3)
    secs = [alpha, mg, uni, g2, struct.pack("<%dI" % len(s2), *s2), struct.pack("<%dH" % len(t2), *t2), q2,
            struct.pack("<%dI" % len(k3), *k3), g3, struct.pack("<%dI" % len(s3), *s3),
            struct.pack("<%dH" % len(t3), *t3), q3]
    off, offs, body = J.HEADER_SIZE, [], b""
    for s in secs:
        offs.append(off)
        pad = -len(s) % 4
        body += s + bytes(pad)
        off += len(s) + pad
    head = struct.pack("<4s7If", J.MAGIC, 1, V, nalpha, nmerge, len(k3), len(t2), len(t3), gamma1)
    head += struct.pack("<%dI" % J.NOFFS, *offs)
    return head + bytes(J.HEADER_SIZE - len(head)) + body


if __name__ == "__main__":
    main(sys.argv)
