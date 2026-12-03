# SPDX-License-Identifier: GPL-2.0-or-later
"""The subword n-gram judge (docs/predictor.md, "Judge models"): the file format, the
tokenizer and the scorer, written for reading and for testing. The program
(src/predict/judge.c) must give the same numbers; test/judge/ checks that.

A judge file (LANG.gjm), little-endian, every section 4-byte aligned:
  header  88 bytes: magic "GJM1", u32 version (1), u32 V (tokens), u32 nalpha, u32 nmerge,
          u32 nctx3, u32 n2, u32 n3, f32 gamma1, then 12 u32 section offsets in the order
          alpha, merges, uni, gamma2, start2, tok2, q2, key3, gamma3, start3, tok3, q3
  alpha   nalpha x { u32 codepoint, u8 class (0 letter, 1 digit, 2 other), 3 pad }, sorted by
          code point; the symbol of entry i is token 3 + i
  merges  nmerge x { u16 a, u16 b }; merge i makes token 3 + nalpha + i from tokens a, b
          and has rank i (a lower rank merges first)
  Probabilities are bytes: 0 is 0, b > 0 is exp(-(b - 1) / 16).
  uni     V bytes: the discounted share of each token
  order 2 (context: one token): gamma2 V bytes (0: context never seen), start2 (V + 1) x u32,
          entries tok2 n2 x u16 (sorted within a context), q2 n2 bytes
  order 3 (context: two tokens): key3 nctx3 x u32 (a * 4096 + b, sorted), gamma3 nctx3 bytes,
          start3 (nctx3 + 1) x u32, tok3 n3 x u16, q3 n3 bytes
Tokens: 0 unknown, 1 sentence start (padding), 2 sentence end, then symbols and merges.
"""
import math
import struct

MAGIC = b"GJM1"
HEADER_SIZE = 88
NOFFS = 12
UNK, BOS, EOS = 0, 1, 2
RUN_MAX = 64
SPACE = "▁"
WS = " \t\n\r\v\f"
LOW = 1.0 / 4096


def code(p):
    """a probability as its byte (0 for 0)"""
    if p <= 0:
        return 0
    return min(255, 1 + max(0, round(-16 * math.log(p))))


def decode(b):
    return 0.0 if b == 0 else math.exp(-(b - 1) / 16.0)


def cls(c):
    if c.isalpha():
        return 0
    if c.isdecimal():
        return 1
    return 2


def split_words(text):
    words, cur = [], []
    for c in text:
        if c in WS:
            if cur:
                words.append(cur)
                cur = []
        else:
            cur.append(c)
    if cur:
        words.append(cur)
    return words


def word_runs(word, classify):
    """one word (list of characters) -> list of runs (lists of characters), the first with a
    leading SPACE"""
    out = []
    i = 0
    first = True
    while i < len(word):
        k = classify(word[i])
        j = i + 1
        if k < 2:
            while j < len(word) and classify(word[j]) == k:
                j += 1
        for s in range(i, j, RUN_MAX):
            r = word[s:min(j, s + RUN_MAX)]
            out.append([SPACE] + r if first else r)
            first = False
        i = j
    return out


class Judge:
    """a loaded judge file"""

    def __init__(self, data):
        self.d = memoryview(data)
        d = self.d
        if len(d) < HEADER_SIZE or bytes(d[:4]) != MAGIC:
            raise ValueError("not a judge file")
        (_, ver, V, nalpha, nmerge, nctx3, n2, n3, gamma1) = struct.unpack_from("<4s7If", d, 0)
        offs = struct.unpack_from("<%dI" % NOFFS, d, 36)
        if ver != 1:
            raise ValueError("version")
        self.V, self.nalpha, self.nmerge, self.nctx3, self.n2, self.n3, self.gamma1 = V, nalpha, nmerge, nctx3, n2, n3, gamma1
        (o_alpha, o_merge, o_uni, o_g2, o_s2, o_t2, o_q2, o_k3, o_g3, o_s3, o_t3, o_q3) = offs
        self.alpha = {}
        self.cls = {}
        for i in range(nalpha):
            cp, k = struct.unpack_from("<IB", d, o_alpha + 8 * i)
            self.alpha[chr(cp)] = 3 + i
            self.cls[chr(cp)] = k
        self.rank = {}
        for i in range(nmerge):
            a, b = struct.unpack_from("<HH", d, o_merge + 4 * i)
            self.rank[(a, b)] = (i, 3 + nalpha + i)
        self.uni = bytes(d[o_uni:o_uni + V])
        self.g2 = bytes(d[o_g2:o_g2 + V])
        self.s2 = struct.unpack_from("<%dI" % (V + 1), d, o_s2)
        self.t2 = struct.unpack_from("<%dH" % n2, d, o_t2)
        self.q2 = bytes(d[o_q2:o_q2 + n2])
        self.k3 = struct.unpack_from("<%dI" % nctx3, d, o_k3)
        self.g3 = bytes(d[o_g3:o_g3 + nctx3])
        self.s3 = struct.unpack_from("<%dI" % (nctx3 + 1), d, o_s3)
        self.t3 = struct.unpack_from("<%dH" % n3, d, o_t3)
        self.q3 = bytes(d[o_q3:o_q3 + n3])
        self.ctx3 = {k: i for i, k in enumerate(self.k3)}

    def classify(self, c):
        return self.cls.get(c, 2)

    def encode(self, text):
        out = []
        for word in split_words(text):
            for r in word_runs(word, self.classify):
                t = [self.alpha.get(c, UNK) for c in r]
                while len(t) > 1:
                    best = None
                    for i in range(len(t) - 1):
                        m = self.rank.get((t[i], t[i + 1]))
                        if m and (best is None or m[0] < best[0]):
                            best = (m[0], i, m[1])
                    if best is None:
                        break
                    t[best[1]:best[1] + 2] = [best[2]]
                out += t
        return out

    def prob(self, a, b, c):
        """P(c | a b)"""
        p = decode(self.uni[c]) + self.gamma1 * LOW
        g = self.g2[b]
        if g:
            lo, hi = self.s2[b], self.s2[b + 1]
            q = 0
            for i in range(lo, hi):
                if self.t2[i] == c:
                    q = self.q2[i]
                    break
            p = decode(q) + decode(g) * p
        i = self.ctx3.get(a * 4096 + b)
        if i is not None:
            q = 0
            for j in range(self.s3[i], self.s3[i + 1]):
                if self.t3[j] == c:
                    q = self.q3[j]
                    break
            p = decode(q) + decode(self.g3[i]) * p
        return p

    def logp(self, before, text):
        """(sum of ln P over the tokens of text after before, number of tokens)"""
        ctx = [BOS, BOS] + self.encode(before)[-2:]
        ctx = ctx[-2:]
        toks = self.encode(text)
        lp = 0.0
        for t in toks:
            lp += math.log(self.prob(ctx[-2], ctx[-1], t))
            ctx = [ctx[-1], t]
        return lp, len(toks)
