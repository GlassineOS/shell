/* SPDX-License-Identifier: GPL-2.0-or-later */
/* The subword n-gram judge (docs/predictor.md, "Judge models"): how likely a text is after
 * the text before it, from LANG.gjm read through mmap. The file is not trusted: judge_open
 * checks every offset, order and range, so scoring never reads outside it. The format and the
 * reference implementation are tools/judge-model/judge.py. */
#ifndef PREDICT_JUDGE_H
#define PREDICT_JUDGE_H

#include <stddef.h>
#include <stdint.h>

#define JUDGE_MAGIC "GJM1"
#define JUDGE_HEADER 88
#define JUDGE_NOFFS 12
#define JUDGE_VMAX 4096
#define JUDGE_TEXT_MAX 1024      /* bytes of a text scored (more: scored by its start) */

struct judge {
	const unsigned char *d;
	uint32_t V, nalpha, nmerge, nctx3, n2, n3;
	double gamma1;
	const unsigned char *alpha, *merges, *uni, *g2, *q2, *g3, *q3;
	const uint32_t *s2, *k3, *s3;
	const uint16_t *t2, *t3;
	/* the merge table: pair (a << 16 | b) -> rank + 1, open addressing */
	uint32_t *pk;
	uint16_t *pr;
	uint32_t pmask;
};

/* 0 when the bytes are a usable judge (j then holds pointers into them and a table the
 * caller frees with judge_close); -1 otherwise */
int judge_open(struct judge *j, const void *map, size_t len);
void judge_close(struct judge *j);

/* the sum of ln P over the tokens of text after before (only its last two words count),
 * and the number of tokens; text longer than JUDGE_TEXT_MAX bytes counts by its start */
double judge_logp(const struct judge *j, const char *before, size_t blen, const char *text, size_t tlen, int *ntok);

#endif
