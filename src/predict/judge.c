// SPDX-License-Identifier: GPL-2.0-or-later
// The subword n-gram judge (judge.h).
#include <math.h>
#include <stdlib.h>
#include <string.h>
#include "judge.h"

#define UNK 0
#define BOS 1
#define EOS 2
#define RUN_MAX 64
#define SPACE_CP 0x2581u

static uint32_t rd32(const unsigned char *p) { uint32_t v; memcpy(&v, p, 4); return v; }
static uint16_t rd16(const unsigned char *p) { uint16_t v; memcpy(&v, p, 2); return v; }

static int span(size_t len, uint32_t off, uint64_t n, uint64_t sz)
{
	return off % 4 == 0 && off >= JUDGE_HEADER && off <= len && n <= (len - off) / sz;
}

static uint32_t pair_hash(uint32_t k) { return (k * 2654435761u) >> 7; }

int judge_open(struct judge *j, const void *map, size_t len)
{
	memset(j, 0, sizeof *j);
	const unsigned char *d = map;
	if (len < JUDGE_HEADER || len > 0x7fffffffu || memcmp(d, JUDGE_MAGIC, 4) || rd32(d + 4) != 1) return -1;
	uint32_t V = rd32(d + 8), na = rd32(d + 12), nm = rd32(d + 16), nc3 = rd32(d + 20), n2 = rd32(d + 24), n3 = rd32(d + 28);
	float g1;
	memcpy(&g1, d + 32, 4);
	if (V < 4 || V > JUDGE_VMAX || na > V || nm > V || (uint64_t)3 + na + nm != V || nc3 > (1u << 24) || n2 > (1u << 26) ||
	    n3 > (1u << 26) || !(g1 >= 0 && g1 <= 1))
		return -1;
	uint32_t o[JUDGE_NOFFS];
	for (int i = 0; i < JUDGE_NOFFS; i++) o[i] = rd32(d + 36 + 4 * i);
	if (!span(len, o[0], na, 8) || !span(len, o[1], nm, 4) || !span(len, o[2], V, 1) || !span(len, o[3], V, 1) ||
	    !span(len, o[4], (uint64_t)V + 1, 4) || !span(len, o[5], n2, 2) || !span(len, o[6], n2, 1) ||
	    !span(len, o[7], nc3, 4) || !span(len, o[8], nc3, 1) || !span(len, o[9], (uint64_t)nc3 + 1, 4) ||
	    !span(len, o[10], n3, 2) || !span(len, o[11], n3, 1))
		return -1;
	j->d = d; j->V = V; j->nalpha = na; j->nmerge = nm; j->nctx3 = nc3; j->n2 = n2; j->n3 = n3; j->gamma1 = g1;
	j->alpha = d + o[0]; j->merges = d + o[1]; j->uni = d + o[2]; j->g2 = d + o[3]; j->s2 = (const uint32_t *)(d + o[4]);
	j->t2 = (const uint16_t *)(d + o[5]); j->q2 = d + o[6]; j->k3 = (const uint32_t *)(d + o[7]); j->g3 = d + o[8];
	j->s3 = (const uint32_t *)(d + o[9]); j->t3 = (const uint16_t *)(d + o[10]); j->q3 = d + o[11];
	/* alphabet: code points strictly ascending, valid, classes 0 to 2 */
	uint32_t prev = 0;
	for (uint32_t i = 0; i < na; i++) {
		uint32_t cp = rd32(j->alpha + 8 * i);
		if ((i && cp <= prev) || cp >= 0x110000 || (cp >= 0xD800 && cp < 0xE000) || j->alpha[8 * i + 4] > 2) return -1;
		prev = cp;
	}
	/* merges: parts older than the merge itself, no pair twice */
	uint32_t cap = 1;
	while (cap < 2 * (nm + 1)) cap <<= 1;
	j->pk = calloc(cap, sizeof *j->pk);
	j->pr = calloc(cap, sizeof *j->pr);
	if (!j->pk || !j->pr) { judge_close(j); return -1; }
	j->pmask = cap - 1;
	for (uint32_t i = 0; i < nm; i++) {
		uint32_t a = rd16(j->merges + 4 * i), b = rd16(j->merges + 4 * i + 2), lim = 3 + na + i;
		if (a >= lim || b >= lim || a == BOS || b == BOS || a == EOS || b == EOS) { judge_close(j); return -1; }
		uint32_t key = (a << 16) | b, h = pair_hash(key) & j->pmask;
		while (j->pr[h]) {
			if (j->pk[h] == key) { judge_close(j); return -1; }
			h = (h + 1) & j->pmask;
		}
		j->pk[h] = key;
		j->pr[h] = (uint16_t)(i + 1);
	}
	/* order 2 */
	if (j->s2[0] != 0 || j->s2[V] != n2) { judge_close(j); return -1; }
	for (uint32_t b = 0; b < V; b++) {
		if (j->s2[b] > j->s2[b + 1]) { judge_close(j); return -1; }
		for (uint32_t i = j->s2[b]; i < j->s2[b + 1]; i++)
			if (j->t2[i] >= V || (i > j->s2[b] && j->t2[i] <= j->t2[i - 1])) { judge_close(j); return -1; }
	}
	/* order 3 */
	if (j->s3[0] != 0 || j->s3[nc3] != n3) { judge_close(j); return -1; }
	for (uint32_t c = 0; c < nc3; c++) {
		uint32_t k = j->k3[c];
		if ((c && k <= j->k3[c - 1]) || (k >> 12) >= V || (k & 0xFFF) >= V || j->s3[c] > j->s3[c + 1]) { judge_close(j); return -1; }
		for (uint32_t i = j->s3[c]; i < j->s3[c + 1]; i++)
			if (j->t3[i] >= V || (i > j->s3[c] && j->t3[i] <= j->t3[i - 1])) { judge_close(j); return -1; }
	}
	return 0;
}

void judge_close(struct judge *j)
{
	free(j->pk);
	free(j->pr);
	memset(j, 0, sizeof *j);
}

/* ------------------------------------------------------------------ tokens */

/* the next code point of s (invalid bytes: U+FFFD, one byte each); returns bytes used */
static size_t next_cp(const unsigned char *s, size_t n, uint32_t *cp)
{
	unsigned c = s[0];
	if (c < 0x80) { *cp = c; return 1; }
	size_t k = c >= 0xF0 && c < 0xF5 ? 4 : c >= 0xE0 ? (c < 0xF0 ? 3 : 0) : c >= 0xC2 ? 2 : 0;
	if (!k || k > n) { *cp = 0xFFFD; return 1; }
	uint32_t v = c & (0xFF >> (k + 1));
	for (size_t i = 1; i < k; i++) {
		if ((s[i] & 0xC0) != 0x80) { *cp = 0xFFFD; return 1; }
		v = v << 6 | (s[i] & 0x3F);
	}
	if ((k == 3 && v < 0x800) || (k == 4 && (v < 0x10000 || v > 0x10FFFF)) || (v >= 0xD800 && v < 0xE000)) { *cp = 0xFFFD; return 1; }
	*cp = v;
	return k;
}

static int is_ws(uint32_t c) { return c == ' ' || (c >= '\t' && c <= '\r'); }

/* the symbol of a code point (token) and its class */
static int symbol(const struct judge *j, uint32_t cp, int *cls)
{
	uint32_t lo = 0, hi = j->nalpha;
	while (lo < hi) {
		uint32_t m = (lo + hi) / 2, v = rd32(j->alpha + 8 * m);
		if (v == cp) { *cls = j->alpha[8 * m + 4]; return (int)(3 + m); }
		if (v < cp) lo = m + 1; else hi = m;
	}
	*cls = 2;
	return UNK;
}

static int merge_rank(const struct judge *j, uint32_t a, uint32_t b, uint32_t *out)
{
	uint32_t key = (a << 16) | b, h = pair_hash(key) & j->pmask;
	while (j->pr[h]) {
		if (j->pk[h] == key) { *out = j->pr[h] - 1u; return 1; }
		h = (h + 1) & j->pmask;
	}
	return 0;
}

/* tokens of one run of symbols, merged by rank; n tokens in t (at most RUN_MAX + 1) */
static size_t merge_run(const struct judge *j, uint16_t *t, size_t n)
{
	while (n > 1) {
		uint32_t best = 0xFFFFFFFFu;
		size_t at = 0;
		for (size_t i = 0; i + 1 < n; i++) {
			uint32_t r;
			if (merge_rank(j, t[i], t[i + 1], &r) && r < best) { best = r; at = i; }
		}
		if (best == 0xFFFFFFFFu) break;
		t[at] = (uint16_t)(3 + j->nalpha + best);
		memmove(t + at + 1, t + at + 2, (n - at - 2) * sizeof *t);
		n--;
	}
	return n;
}

/* all tokens of text, up to cap; returns the count */
static size_t encode(const struct judge *j, const char *text, size_t len, uint16_t *out, size_t cap)
{
	const unsigned char *s = (const unsigned char *)text;
	size_t i = 0, no = 0;
	while (i < len) {
		uint32_t cp;
		size_t k = next_cp(s + i, len - i, &cp);
		if (is_ws(cp)) { i += k; continue; }
		/* one word: runs of letters, of digits, every other character alone; the first run carries the space symbol */
		int first = 1;
		while (i < len) {
			k = next_cp(s + i, len - i, &cp);
			if (is_ws(cp)) break;
			int cls, sym = symbol(j, cp, &cls);
			uint16_t t[RUN_MAX + 2];
			size_t n = 0;
			int c0 = cls;
			if (first) { int cl2; t[n++] = (uint16_t)symbol(j, SPACE_CP, &cl2); first = 0; }
			t[n++] = (uint16_t)sym;
			i += k;
			if (c0 < 2) {
				size_t body = 1;
				while (i < len && body < RUN_MAX) {
					uint32_t cp2;
					size_t k2 = next_cp(s + i, len - i, &cp2);
					int c2, sy2;
					if (is_ws(cp2)) break;
					sy2 = symbol(j, cp2, &c2);
					if (c2 != c0) break;
					t[n++] = (uint16_t)sy2;
					body++;
					i += k2;
				}
			}
			n = merge_run(j, t, n);
			for (size_t q = 0; q < n && no < cap; q++) out[no++] = t[q];
			if (no >= cap) return no;
		}
	}
	return no;
}

/* ------------------------------------------------------------------ probabilities */

static double byte_p(unsigned b) { return b ? exp(-((double)b - 1.0) / 16.0) : 0.0; }

static double prob(const struct judge *j, uint32_t a, uint32_t b, uint32_t c)
{
	double p = byte_p(j->uni[c]) + j->gamma1 * (1.0 / 4096);
	unsigned g = j->g2[b];
	if (g) {
		uint32_t lo = j->s2[b], hi = j->s2[b + 1];
		unsigned q = 0;
		while (lo < hi) {
			uint32_t m = (lo + hi) / 2;
			if (j->t2[m] == c) { q = j->q2[m]; break; }
			if (j->t2[m] < c) lo = m + 1; else hi = m;
		}
		p = byte_p(q) + byte_p(g) * p;
	}
	uint32_t key = (a << 12) | b, lo = 0, hi = j->nctx3;
	while (lo < hi) {
		uint32_t m = (lo + hi) / 2;
		if (j->k3[m] == key) {
			unsigned q = 0;
			uint32_t l2 = j->s3[m], h2 = j->s3[m + 1];
			while (l2 < h2) {
				uint32_t m2 = (l2 + h2) / 2;
				if (j->t3[m2] == c) { q = j->q3[m2]; break; }
				if (j->t3[m2] < c) l2 = m2 + 1; else h2 = m2;
			}
			p = byte_p(q) + byte_p(j->g3[m]) * p;
			break;
		}
		if (j->k3[m] < key) lo = m + 1; else hi = m;
	}
	return p;
}

double judge_logp(const struct judge *j, const char *before, size_t blen, const char *text, size_t tlen, int *ntok)
{
	uint16_t bt[1024];
	/* the last two words of before decide the last two tokens (a word has at least one) */
	size_t e = blen, words = 0, s = blen;
	while (s > 0 && words < 2) {
		while (s > 0 && is_ws((unsigned char)before[s - 1])) s--;
		if (!s) break;
		while (s > 0 && !is_ws((unsigned char)before[s - 1])) s--;
		words++;
	}
	if (e - s > 512) s = e - 512;       /* bounded */
	size_t nb = encode(j, before + s, e - s, bt, sizeof bt / sizeof *bt);
	uint32_t a = BOS, b = BOS;
	if (nb >= 2) { a = bt[nb - 2]; b = bt[nb - 1]; }
	else if (nb == 1) b = bt[0];
	if (tlen > JUDGE_TEXT_MAX) tlen = JUDGE_TEXT_MAX;
	uint16_t *tt = malloc((tlen + 1) * sizeof *tt * 2);
	if (!tt) { *ntok = 0; return 0; }
	size_t nt = encode(j, text, tlen, tt, (tlen + 1) * 2);
	double lp = 0;
	for (size_t i = 0; i < nt; i++) {
		lp += log(prob(j, a, b, tt[i]));
		a = b;
		b = tt[i];
	}
	free(tt);
	*ntok = (int)nt;
	return lp;
}
