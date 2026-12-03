// SPDX-License-Identifier: GPL-2.0-or-later
// glassine-predict: the default word predictor of the on-screen keyboard (spec 006,
// FR-003 to FR-008a) and the tool for the person's learned words. The contract, the
// files and the command line are in docs/predictor.md; in short:
//
//   glassine-predict                 serve: requests on stdin, replies on stdout, one
//                                    line each (contract version 1)
//   glassine-predict words list [-l LANG] [-s TEXT]
//   glassine-predict words removed [-s TEXT]
//   glassine-predict words remove|restore WORD
//   glassine-predict words erase
//   glassine-predict bench [-l] LANG[,LANG...] TEXTFILE   (host measurements: latency and hit rates)
//
// The base model of a language is /usr/share/glassine/predict/LANG.gpm (or the
// directory in $GLASSINE_PREDICT_MODELS), mapped read-only. The learned words are in
// $XDG_DATA_HOME/glassine/predict/words (mode 0600). Nothing here opens a network
// socket, and nothing typed is ever written to stderr.
#define _GNU_SOURCE
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <math.h>
#include <poll.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/stat.h>
#include <time.h>
#include <unistd.h>
#include "predict/gpm.h"
#include "predict/judge.h"
#include "predict/store.h"
#include "predict/text.h"

#define MAX_LINE 32768          /* bytes of one request line, escaped */
#define CTX_TAIL 512            /* bytes of context the predictor looks at */
#define NCAND 3
#define MAX_READINGS 16     /* readings of one rerank request */
#define READING_MAX 512     /* bytes of one reading */
#define MAX_LANGS 4
#define FLUSH_IDLE_MS 2000      /* learned words are written after this long without a request */
#define FLUSH_MAX_MS 30000      /* or after this long in any case */
#define FLUSH_AFTER_N 64
#define LEARNED_MIN 2           /* uses before a word the base model lacks is suggested */

/* ---------------------------------------------------------------- the base model */

struct model {
	char lang[STORE_LANG_MAX];
	int missing;
	void *map; size_t len;
	const struct gpm_header *h;
	const struct gpm_word *v;
	const char *str;
	const uint32_t *bi, *bisucc, *trisucc, *top;
	const struct gpm_tri *tri;
};

static struct model models[8];
static size_t nmodels;

static int in(size_t off, size_t n, size_t sz, size_t len) { return off % 4 == 0 && off <= len && n <= (len - off) / (sz ? sz : 1); }

static int model_check(struct model *m)
{
	const struct gpm_header *h = m->map;
	size_t L = m->len;
	if (L < sizeof *h || memcmp(h->magic, GPM_MAGIC, 4) || h->version != GPM_VERSION) return -1;
	uint32_t V = h->nvocab;
	if (V == 0 || V >= (1u << 21) - 1) return -1;
	if (!in(h->off_vocab, V, sizeof(struct gpm_word), L) || h->off_str > L || h->len_str > L - h->off_str ||
	    !h->len_str || !in(h->off_bi, (size_t)V + 2, 4, L) || !in(h->off_bisucc, h->nbisucc, 4, L) ||
	    !in(h->off_tri, h->ntri, sizeof(struct gpm_tri), L) || !in(h->off_trisucc, h->ntrisucc, 4, L) ||
	    !in(h->off_top, h->ntop, 4, L))
		return -1;
	m->h = h;
	m->str = (const char *)m->map + h->off_str;
	m->v = (const void *)((const char *)m->map + h->off_vocab);
	m->bi = (const void *)((const char *)m->map + h->off_bi);
	m->bisucc = (const void *)((const char *)m->map + h->off_bisucc);
	m->tri = (const void *)((const char *)m->map + h->off_tri);
	m->trisucc = (const void *)((const char *)m->map + h->off_trisucc);
	m->top = (const void *)((const char *)m->map + h->off_top);
	if (m->str[h->len_str - 1]) return -1;
	for (uint32_t i = 0; i < V; i++) {
		if (m->v[i].key >= h->len_str || m->v[i].disp >= h->len_str) return -1;
		if (i && strcmp(m->str + m->v[i - 1].key, m->str + m->v[i].key) >= 0) return -1;
	}
	for (uint32_t i = 0; i <= V; i++) if (m->bi[i] > m->bi[i + 1]) return -1;
	if (m->bi[V + 1] > h->nbisucc) return -1;
	for (uint32_t i = 0; i < h->ntri; i++) {
		if (m->tri[i].start > h->ntrisucc || m->tri[i].a > V || m->tri[i].b > V) return -1;
		if (i && (m->tri[i].start < m->tri[i - 1].start ||
			  ((uint64_t)m->tri[i - 1].a << 32 | m->tri[i - 1].b) >= ((uint64_t)m->tri[i].a << 32 | m->tri[i].b)))
			return -1;
	}
	for (uint32_t i = 0; i < h->nbisucc; i++) if (GPM_ID(m->bisucc[i]) >= V) return -1;
	for (uint32_t i = 0; i < h->ntrisucc; i++) if (GPM_ID(m->trisucc[i]) >= V) return -1;
	for (uint32_t i = 0; i < h->ntop; i++) if (GPM_ID(m->top[i]) >= V) return -1;
	return 0;
}

static const char *models_dir(void)
{
	const char *dir = getenv("GLASSINE_PREDICT_MODELS");
	return dir && *dir ? dir : "/usr/share/glassine/predict";
}

static struct model *model_get(const char *lang)
{
	for (size_t i = 0; i < nmodels; i++) if (!strcmp(models[i].lang, lang)) return models[i].missing ? NULL : &models[i];
	if (nmodels == sizeof models / sizeof *models) {          /* forget the oldest */
		if (!models[0].missing) munmap(models[0].map, models[0].len);
		memmove(models, models + 1, sizeof models - sizeof *models);
		nmodels--;
	}
	struct model *m = &models[nmodels++];
	memset(m, 0, sizeof *m);
	snprintf(m->lang, sizeof m->lang, "%s", lang);
	m->missing = 1;
	char path[4096];
	snprintf(path, sizeof path, "%s/%s.gpm", models_dir(), lang);
	int fd = open(path, O_RDONLY | O_CLOEXEC);
	struct stat st;
	if (fd < 0) return NULL;
	if (fstat(fd, &st) || st.st_size < (off_t)sizeof(struct gpm_header)) { close(fd); return NULL; }
	m->len = (size_t)st.st_size;
	m->map = mmap(NULL, m->len, PROT_READ, MAP_SHARED, fd, 0);
	close(fd);
	if (m->map == MAP_FAILED) return NULL;
	if (model_check(m)) {
		fprintf(stderr, "glassine-predict: %s: not a usable model\n", path);
		munmap(m->map, m->len);
		return NULL;
	}
	m->missing = 0;
	return m;
}

/* ---------------------------------------------------------------- the judges */

/* LANG.gjm beside LANG.gpm (docs/predictor.md, Judge models): read-only mmap, checked as
 * hostile input; none or a bad one: no reranking in that language */
struct judge_slot {
	char lang[STORE_LANG_MAX];
	int missing;
	void *map; size_t len;
	struct judge j;
};
static struct judge_slot judges[8];
static size_t njudges;

static void judges_forget(void)
{
	for (size_t i = 0; i < njudges; i++)
		if (!judges[i].missing) { judge_close(&judges[i].j); munmap(judges[i].map, judges[i].len); }
	njudges = 0;
}

static const struct judge *judge_get(const char *lang)
{
	for (size_t i = 0; i < njudges; i++) if (!strcmp(judges[i].lang, lang)) return judges[i].missing ? NULL : &judges[i].j;
	if (njudges == sizeof judges / sizeof *judges) {          /* forget the oldest */
		if (!judges[0].missing) { judge_close(&judges[0].j); munmap(judges[0].map, judges[0].len); }
		memmove(judges, judges + 1, sizeof judges - sizeof *judges);
		njudges--;
	}
	struct judge_slot *m = &judges[njudges++];
	memset(m, 0, sizeof *m);
	snprintf(m->lang, sizeof m->lang, "%s", lang);
	m->missing = 1;
	if (!store_valid_lang(lang, 0)) return NULL;
	char path[4096];
	snprintf(path, sizeof path, "%s/%s.gjm", models_dir(), lang);
	int fd = open(path, O_RDONLY | O_CLOEXEC);
	struct stat st;
	if (fd < 0) return NULL;
	if (fstat(fd, &st) || !S_ISREG(st.st_mode) || st.st_size < JUDGE_HEADER) { close(fd); return NULL; }
	m->len = (size_t)st.st_size;
	m->map = mmap(NULL, m->len, PROT_READ, MAP_SHARED, fd, 0);
	close(fd);
	if (m->map == MAP_FAILED) return NULL;
	if (judge_open(&m->j, m->map, m->len)) {
		fprintf(stderr, "glassine-predict: %s: not a usable judge\n", path);
		munmap(m->map, m->len);
		return NULL;
	}
	m->missing = 0;
	return &m->j;
}

/* The installed languages: the valid models in the models directory, by code, at most
 * MAX_LANGS (the fallback while `languages` is unset and the keyboard's language has no
 * model). Read again, with every model, when the directory changes (a language installed
 * or removed while the keyboard runs). */
static char inst[MAX_LANGS][STORE_LANG_MAX];
static int ninst = -1;
static struct timespec models_mtim;
static int models_ok = -1;

/* a model's name as the settings app reads it: 2 or 3 lowercase letters, then optionally
 * - or _ and letters or digits */
static int model_name_ok(const char *n, size_t l)
{
	size_t i = 0;
	while (i < l && n[i] >= 'a' && n[i] <= 'z') i++;
	if (i < 2 || i > 3) return 0;
	if (i == l) return 1;
	if ((n[i] != '-' && n[i] != '_') || ++i == l) return 0;
	for (; i < l; i++)
		if (!((n[i] >= 'a' && n[i] <= 'z') || (n[i] >= 'A' && n[i] <= 'Z') || (n[i] >= '0' && n[i] <= '9'))) return 0;
	return 1;
}

static int cmp_str(const void *a, const void *b) { return strcmp(*(char *const *)a, *(char *const *)b); }

static void models_refresh(void)
{
	struct stat st;
	int ok = !stat(models_dir(), &st);
	if (ok == models_ok && (!ok || (st.st_mtim.tv_sec == models_mtim.tv_sec && st.st_mtim.tv_nsec == models_mtim.tv_nsec)))
		return;
	models_ok = ok;
	if (ok) models_mtim = st.st_mtim;
	for (size_t i = 0; i < nmodels; i++) if (!models[i].missing) munmap(models[i].map, models[i].len);
	nmodels = 0;
	ninst = -1;
	judges_forget();
}

static int installed_langs(const char **langs)
{
	if (ninst < 0) {
		ninst = 0;
		DIR *d = opendir(models_dir());
		char *names[256];
		size_t nn = 0;
		struct dirent *e;
		while (d && (e = readdir(d)) && nn < sizeof names / sizeof *names) {
			size_t l = strlen(e->d_name);
			if (l > 4 && l - 4 < STORE_LANG_MAX && !strcmp(e->d_name + l - 4, ".gpm") && model_name_ok(e->d_name, l - 4))
				if ((names[nn] = strndup(e->d_name, l - 4))) nn++;
		}
		if (d) closedir(d);
		qsort(names, nn, sizeof *names, cmp_str);
		for (size_t i = 0; i < nn; i++) {
			if (ninst < MAX_LANGS && model_get(names[i])) snprintf(inst[ninst++], STORE_LANG_MAX, "%s", names[i]);
			free(names[i]);
		}
	}
	for (int i = 0; i < ninst; i++) langs[i] = inst[i];
	return ninst;
}

static const char *mkey(const struct model *m, uint32_t id) { return m->str + m->v[id].key; }

static int64_t model_find(const struct model *m, const char *key)
{
	size_t lo = 0, hi = m->h->nvocab;
	while (lo < hi) {
		size_t mid = (lo + hi) / 2;
		int c = strcmp(mkey(m, (uint32_t)mid), key);
		if (!c) return (int64_t)mid;
		if (c < 0) lo = mid + 1; else hi = mid;
	}
	return -1;
}

/* ids whose key starts with p: [*lo, *hi) */
static void model_range(const struct model *m, const char *p, uint32_t *lo, uint32_t *hi)
{
	size_t pl = strlen(p), a = 0, b = m->h->nvocab;
	while (a < b) { size_t mid = (a + b) / 2; if (strcmp(mkey(m, (uint32_t)mid), p) < 0) a = mid + 1; else b = mid; }
	*lo = (uint32_t)a;
	b = m->h->nvocab;
	while (a < b) { size_t mid = (a + b) / 2; if (strncmp(mkey(m, (uint32_t)mid), p, pl) <= 0) a = mid + 1; else b = mid; }
	*hi = (uint32_t)a;
}

static const struct gpm_tri *model_tri(const struct model *m, uint32_t a, uint32_t b, uint32_t *end)
{
	size_t lo = 0, hi = m->h->ntri;
	uint64_t k = (uint64_t)a << 32 | b;
	while (lo < hi) {
		size_t mid = (lo + hi) / 2;
		uint64_t x = (uint64_t)m->tri[mid].a << 32 | m->tri[mid].b;
		if (x == k) { *end = mid + 1 < m->h->ntri ? m->tri[mid + 1].start : m->h->ntrisucc; return &m->tri[mid]; }
		if (x < k) lo = mid + 1; else hi = mid;
	}
	return NULL;
}

static double qp(uint32_t q) { return exp2(-(double)q / 8.0); }

/* ---------------------------------------------------------------- learned words */

static char store_path[4096];
static int have_store_path;
static struct store learned;            /* the file as last read, with the pending words */
static struct store seen;               /* the file as last read or written, without them */
static struct store pending;            /* learned since, not written yet */
static uint64_t pending_epoch;
static struct timespec pending_since;
static struct stat learned_st;
static int learned_loaded, learned_unreadable, no_store;
static unsigned learned_gen;            /* changes with every change of learned */
static double last_request_ms;

static double now_ms(void)
{
	struct timespec t;
	clock_gettime(CLOCK_MONOTONIC, &t);
	return t.tv_sec * 1000.0 + t.tv_nsec / 1e6;
}

static int same_file(const struct stat *a, const struct stat *b)
{
	return a->st_ino == b->st_ino && a->st_dev == b->st_dev && a->st_size == b->st_size &&
	       a->st_mtim.tv_sec == b->st_mtim.tv_sec && a->st_mtim.tv_nsec == b->st_mtim.tv_nsec;
}

/* re-read the file when someone (the words command, another predictor) changed it */
static void learned_refresh(void)
{
	if (no_store) return;
	if (!have_store_path) { have_store_path = !store_dir(store_path, sizeof store_path); if (!have_store_path) return; }
	char f[4200];
	struct stat st;
	snprintf(f, sizeof f, "%s/words", store_path);
	if (stat(f, &st)) memset(&st, 0, sizeof st);
	if (learned_loaded && same_file(&st, &learned_st)) return;
	struct store s;
	if (store_load(&s, store_path)) {
		if (!learned_unreadable) fprintf(stderr, "glassine-predict: the learned words file can't be read; not learning\n");
		learned_unreadable = 1;
		store_free(&learned);
	} else {
		learned_unreadable = 0;
		/* someone else changed the file (a hand edit, the words command): the change
		 * wins for the words it touched; an erase drops everything waiting */
		if (s.epoch != pending_epoch) { store_free(&pending); pending_epoch = s.epoch; }
		else store_keep_edits(&pending, &seen, &s);
		store_free(&seen);
		store_copy(&seen, &s);
		store_free(&learned);
		learned = s;
		learned_gen++;
		/* what was learned since counts at once, written or not */
		for (size_t i = 0; i < pending.nw; i++)
			store_learn(&learned, pending.w[i].lang, pending.w[i].word, pending.w[i].count, pending.w[i].day);
	}
	learned_st = st;
	learned_loaded = 1;
}

/* read-modify-write under the lock; op may be NULL (just the pending words) */
static int learned_write(void (*op)(struct store *, const char *, const char *), const char *lang, const char *word)
{
	if (!have_store_path) return -1;
	int lk = store_lock(store_path);
	if (lk < 0) {           /* not writable: the waiting words are dropped, no retry loop */
		store_free(&pending);
		learned_loaded = 0;
		learned_refresh();
		return -1;
	}
	struct store s;
	int r = -1;
	if (!store_load(&s, store_path)) {
		/* a change since the file was last read wins, as in learned_refresh */
		if (s.epoch == pending_epoch) store_keep_edits(&pending, &seen, &s);
		if (s.epoch == pending_epoch)
			for (size_t i = 0; i < pending.nw; i++)
				store_learn(&s, pending.w[i].lang, pending.w[i].word, pending.w[i].count, pending.w[i].day);
		if (op) op(&s, lang, word);
		store_trim(&s, STORE_MAX_WORDS, store_today());
		r = store_save(&s, store_path);
		store_free(&s);
	}
	close(lk);
	store_free(&pending);
	learned_loaded = 0;
	learned_refresh();
	return r;
}

static void flush_pending(void) { if (pending.nw) learned_write(NULL, NULL, NULL); }

static void op_remove(struct store *s, const char *l, const char *w) { (void)l; store_remove(s, w); }
static void op_restore(struct store *s, const char *l, const char *w) { (void)l; store_restore(s, w); }

/* $XDG_CONFIG_HOME/glassine/predict.conf, KEY = VALUE lines, read at each use: the value
 * of key (trimmed) in out, 1 when found; the last line with the key wins */
static int conf_get(const char *key, char *out, size_t n)
{
	const char *x = getenv("XDG_CONFIG_HOME"), *h = getenv("HOME");
	char p[4096];
	if (x && x[0] == '/') snprintf(p, sizeof p, "%s/glassine/predict.conf", x);
	else if (h && h[0] == '/') snprintf(p, sizeof p, "%s/.config/glassine/predict.conf", h);
	else return 0;
	FILE *f = fopen(p, "re");
	if (!f) return 0;
	char line[256];
	size_t kl = strlen(key);
	int found = 0;
	while (fgets(line, sizeof line, f)) {
		char *s = line;
		while (*s == ' ' || *s == '\t') s++;
		if (strncmp(s, key, kl)) continue;
		s += kl;
		while (*s == ' ' || *s == '\t') s++;
		if (*s++ != '=') continue;
		while (*s == ' ' || *s == '\t') s++;
		size_t l = strcspn(s, "\r\n");
		while (l && (s[l - 1] == ' ' || s[l - 1] == '\t')) l--;
		snprintf(out, n, "%.*s", (int)l, s);
		found = 1;
	}
	fclose(f);
	return found;
}

/* learning = off (also false, 0) turns learning off */
static int learning_on(void)
{
	char v[64];
	if (!conf_get("learning", v, sizeof v)) return 1;
	return !(!strcmp(v, "off") || !strcmp(v, "false") || !strcmp(v, "0"));
}

/* addresses = off | suggest | learn: email and URL fields; anything else is suggest */
enum { ADDR_OFF, ADDR_SUGGEST, ADDR_LEARN };
static int addresses_mode(void)
{
	char v[64];
	if (!conf_get("addresses", v, sizeof v)) return ADDR_SUGGEST;
	if (!strcmp(v, "off")) return ADDR_OFF;
	if (!strcmp(v, "learn")) return ADDR_LEARN;
	return ADDR_SUGGEST;
}

/* the sum of the learned words' weights in a language, kept between requests */
static char clang[STORE_LANG_MAX];
static unsigned cgen;
static uint32_t cday;
static double ctot = -1;

/* one more use of a word in lang: the sum grows by about one, no new walk */
static void learned_total_used(const char *lang)
{
	int valid = ctot >= 0 && cgen == learned_gen && !strcmp(clang, lang);
	learned_gen++;
	if (valid) { ctot += 1; cgen = learned_gen; }
}

static double learned_total(const struct store *s, const char *lang, uint32_t today)
{
	if (ctot >= 0 && cgen == learned_gen && cday == today && !strcmp(clang, lang)) return ctot;
	double t = 0;
	for (size_t i = store_prefix(s, lang, ""); i < s->nw && !strcmp(s->w[i].lang, lang); i++) t += store_weight(&s->w[i], today);
	snprintf(clang, sizeof clang, "%s", lang);
	cgen = learned_gen; cday = today; ctot = t;
	return t;
}

static int is_removed(const char *key) { return store_removed(&learned, key); }

/* ---------------------------------------------------------------- fields */

enum { F_SUGGEST = 1, F_LEARN = 2, F_CAPS = 4, F_ADDR = 8, F_NOLEARN = 16 };

/* text-input-v3 purpose[,hint...] -> flags, or -1. Private (password, pin,
 * sensitive_data, hidden_text): 0. Unknown names never learn. */
static int field_flags(const char *field)
{
	static const char *const purposes[] = { "normal", "alpha", "name", "terminal", "digits", "number", "phone",
		"url", "email", "date", "time", "datetime", "password", "pin" };
	static const char *const hints[] = { "none", "completion", "spellcheck", "auto_capitalization", "lowercase",
		"uppercase", "titlecase", "latin", "multiline", "hidden_text", "sensitive_data" };
	char buf[256];
	if (!*field || strlen(field) >= sizeof buf) return -1;
	strcpy(buf, field);
	char *save, *p = strtok_r(buf, ",", &save);
	if (!p) return -1;
	int known = 0, flags = 0, priv = 0;
	for (size_t i = 0; i < sizeof purposes / sizeof *purposes; i++)
		if (!strcmp(p, purposes[i])) {
			known = 1;
			if (i <= 2) flags = F_SUGGEST | F_LEARN;        /* normal, alpha, name */
			else if (i == 3) flags = F_SUGGEST;              /* terminal: no learning */
			else if (i == 7 || i == 8) flags = F_ADDR;       /* url, email: the addresses setting */
			else if (i >= 12) priv = 1;                      /* password, pin */
		}
	if (!known) { for (const char *c = p; *c; c++) if (!((*c >= 'a' && *c <= 'z') || *c == '_')) return -1; flags = F_SUGGEST; }
	while ((p = strtok_r(NULL, ",", &save))) {
		size_t i, n = sizeof hints / sizeof *hints;
		for (i = 0; i < n && strcmp(p, hints[i]); i++) ;
		if (i == n) {
			for (const char *c = p; *c; c++) if (!((*c >= 'a' && *c <= 'z') || *c == '_')) return -1;
			flags = (flags & ~F_LEARN) | F_NOLEARN;
		} else if (i >= 9) priv = 1;
		else if (i == 3) flags |= F_CAPS;
	}
	return priv ? 0 : flags;
}

/* the addresses setting applied to an email or URL field (read at each request) */
static int field_resolve(int fl)
{
	if (fl > 0 && (fl & F_ADDR)) {
		int m = addresses_mode();
		fl &= ~(F_SUGGEST | F_LEARN);
		if (m >= ADDR_SUGGEST) fl |= F_SUGGEST;
		if (m == ADDR_LEARN && !(fl & F_NOLEARN)) fl |= F_LEARN;
	}
	return fl;
}

/* ---------------------------------------------------------------- prediction */

#define CTX_WORDS 6             /* words of context that say which language it is */

struct cand {
	int64_t id;             /* in its language's model, or -1 (a learned word only) */
	const struct sword *lw;
	double score;
	int li;                 /* index of its language in the active list */
	char key[PT_WORD_MAX * 2 + 8];
	const char *disp;
};

static struct cand *cand_add(struct cand *c, int *n, int max, int64_t id, const struct sword *lw)
{
	for (int i = 0; i < *n; i++)
		if ((id >= 0 && c[i].id == id) || (id < 0 && lw && c[i].id < 0 && c[i].lw && !strcmp(c[i].lw->key, lw->key))) {
			if (lw && !c[i].lw) c[i].lw = lw;
			return &c[i];
		}
	if (*n == max) return NULL;
	c[*n] = (struct cand){ id, lw, 0, 0, {0}, NULL };
	return &c[(*n)++];
}

static int cand_cmp(const void *a, const void *b)
{
	const struct cand *x = a, *y = b;
	if (x->score != y->score) return x->score > y->score ? -1 : 1;
	if (x->li != y->li) return x->li - y->li;
	return strcmp(x->key, y->key);
}

static size_t put_case(const char *w, int mode, char *out)
{
	/* mode 0: as is, 1: first letter up, 2: all up */
	size_t n = strlen(w), i = 0, o = 0;
	while (i < n) {
		uint32_t c;
		i += pt_u8dec((const unsigned char *)w + i, n - i, &c);
		if (mode == 2 || (mode == 1 && o == 0)) c = pt_upper(c);
		o += pt_u8enc(c, out + o);
	}
	out[o] = 0;
	return o;
}

/* The text around the cursor, cut into tokens once for every language. */
struct ctx {
	char text[CTX_TAIL + PT_WORD_MAX + 8];
	size_t tl;
	int partial;            /* the last word touches the end: it is being typed */
	size_t pws, pwl;
	int ck[2]; size_t cws[2], cwl[2];       /* the two tokens before it (0: the nearer) */
	/* the words before it back to the sentence start, at most CTX_WORDS, older first;
	 * prev_bos[i]: word i starts a sentence */
	int nw; size_t ws[CTX_WORDS], wl[CTX_WORDS]; int prev_bos[CTX_WORDS];
	char fp[PT_WORD_MAX * 2 + 8]; size_t fpl;
};

/* -1 when the word being typed isn't a word */
static int ctx_parse(struct ctx *x, const char *before, size_t blen, const char *word, size_t wlen)
{
	if (wlen > PT_WORD_MAX) return -1;
	size_t start = blen > CTX_TAIL ? blen - CTX_TAIL : 0;
	int cut = start > 0;
	if (cut)        /* start after a space, never inside a word or a character */
		while (start < blen && before[start] != ' ' && before[start] != '\n') start++;
	memcpy(x->text, before + start, blen - start); x->tl = blen - start;
	memcpy(x->text + x->tl, word, wlen); x->tl += wlen;

	enum { R = CTX_WORDS + 3 };
	int kinds[R]; size_t tws[R], twl[R]; int nt = 0;
	size_t pos = 0, ws, wl;
	int k;
	x->nw = 0;
	int bos = !cut;
	while ((k = pt_next(x->text, x->tl, &pos, &ws, &wl, 1)) != PT_END) {
		memmove(kinds, kinds + 1, sizeof kinds - sizeof *kinds);
		memmove(tws, tws + 1, sizeof tws - sizeof *tws);
		memmove(twl, twl + 1, sizeof twl - sizeof *twl);
		kinds[R - 1] = k; tws[R - 1] = ws; twl[R - 1] = wl;
		nt++;
		/* the language window, rebuilt as we go: words since the last sentence end */
		if (k == PT_SENT) { x->nw = 0; bos = 1; continue; }
		if (k == PT_BREAK) { bos = 0; continue; }
		if (x->nw == CTX_WORDS) {
			memmove(x->ws, x->ws + 1, sizeof x->ws - sizeof *x->ws);
			memmove(x->wl, x->wl + 1, sizeof x->wl - sizeof *x->wl);
			memmove(x->prev_bos, x->prev_bos + 1, sizeof x->prev_bos - sizeof *x->prev_bos);
			x->nw--;
		}
		x->ws[x->nw] = ws; x->wl[x->nw] = wl; x->prev_bos[x->nw] = bos; x->nw++;
		bos = 0;
	}
	x->partial = nt && kinds[R - 1] == PT_WORD && tws[R - 1] + twl[R - 1] == x->tl;
	if (!x->partial && wlen) return -1;
	x->pws = x->pwl = 0;
	if (x->partial) { x->pws = tws[R - 1]; x->pwl = twl[R - 1]; if (x->nw) x->nw--; }
	int have = x->partial ? nt - 1 : nt;
	for (int j = 0; j < 2; j++) {
		int idx = (x->partial ? R - 2 : R - 1) - j;
		if (have - j <= 0) { x->ck[j] = cut ? PT_BREAK : PT_SENT; x->cws[j] = x->cwl[j] = 0; }
		else { x->ck[j] = kinds[idx]; x->cws[j] = tws[idx]; x->cwl[j] = twl[idx]; }
	}
	x->fpl = x->partial ? pt_fold_str(x->text + x->pws, x->pwl, x->fp) : (x->fp[0] = 0, 0);
	return 0;
}

/* How well a language explains the words before the cursor: log2 of their
 * probability (bigram where the model has it, OOV a fixed small one). */
static double ctx_logp(const char *lang, const struct ctx *x)
{
	struct model *m = model_get(lang);
	double lp = 0;
	int64_t prev = -1;
	for (int i = 0; i < x->nw; i++) {
		char f[PT_WORD_MAX * 2 + 8];
		pt_fold_str(x->text + x->ws[i], x->wl[i], f);
		int64_t id = m ? model_find(m, f) : -1;
		int64_t h = x->prev_bos[i] && m ? (int64_t)m->h->nvocab : prev;
		double p;
		if (id < 0) p = store_find(&learned, lang, f) ? exp2(-16) : exp2(-24);
		else {
			double pb = 0;
			if (h >= 0)
				for (uint32_t e = m->bi[h]; e < m->bi[h + 1]; e++)
					if (GPM_ID(m->bisucc[e]) == (uint32_t)id) { pb = qp(GPM_Q(m->bisucc[e])); break; }
			p = h >= 0 ? 0.8 * pb + 0.2 * qp(m->v[id].q) : qp(m->v[id].q);
		}
		lp += log2(p);
		prev = id;
	}
	return lp;
}

/* The share each active language gets: by ctx_logp, the first language ahead on a
 * tie, none below 2 %. */
static void lang_weights(const char *const *langs, int nl, const struct ctx *x, double *w)
{
	double lp[MAX_LANGS], best = -1e300, sum = 0;
	for (int i = 0; i < nl; i++) {
		lp[i] = ctx_logp(langs[i], x) - 0.1 * i;
		if (lp[i] > best) best = lp[i];
	}
	for (int i = 0; i < nl; i++) sum += (w[i] = exp2(lp[i] - best));
	for (int i = 0; i < nl; i++) { w[i] /= sum; if (w[i] < 0.02) w[i] = 0.02; }
	sum = 0;
	for (int i = 0; i < nl; i++) sum += w[i];
	for (int i = 0; i < nl; i++) w[i] /= sum;
}

/* The candidates of one language with their probability: appended to c[]. */
static void lang_cands(const char *lang, int li, const struct ctx *x, struct cand *c, int *nc, int cap)
{
	struct model *m = model_get(lang);
	const struct store *ls = &learned;
	uint32_t today = store_today();
	int partial = x->partial;
	struct cand mine[96];
	int n = 0;

	int64_t h[2] = { -1, -1 };
	if (m)
		for (int j = 0; j < 2; j++) {
			if (x->ck[j] == PT_SENT) h[j] = m->h->nvocab;
			else if (x->ck[j] == PT_WORD) {
				char f[PT_WORD_MAX * 2 + 8];
				pt_fold_str(x->text + x->cws[j], x->cwl[j], f);
				h[j] = model_find(m, f);
			}
			if (h[j] < 0) break;
		}
	if (h[0] < 0) h[1] = -1;

	uint32_t lo = 0, hi = 0;
	const uint32_t *bs = NULL, *be = NULL, *ts = NULL, *te = NULL;
	if (m) {
		if (partial) model_range(m, x->fp, &lo, &hi); else { lo = 0; hi = m->h->nvocab; }
		if (h[0] >= 0) { bs = m->bisucc + m->bi[h[0]]; be = m->bisucc + m->bi[h[0] + 1]; }
		uint32_t tend;
		const struct gpm_tri *t = h[1] >= 0 ? model_tri(m, (uint32_t)h[1], (uint32_t)h[0], &tend) : NULL;
		if (t) { ts = m->trisucc + t->start; te = m->trisucc + tend; }
		for (const uint32_t *e = ts; e && e < te; e++) if (GPM_ID(*e) >= lo && GPM_ID(*e) < hi) cand_add(mine, &n, 40, GPM_ID(*e), NULL);
		for (const uint32_t *e = bs; e && e < be; e++) if (GPM_ID(*e) >= lo && GPM_ID(*e) < hi) cand_add(mine, &n, 60, GPM_ID(*e), NULL);
		if (partial) {
			/* the likeliest words with this beginning */
			uint32_t best[8]; int nb = 0;
			for (uint32_t id = lo; id < hi; id++) {
				uint8_t q = m->v[id].q;
				if (nb == 8 && q >= m->v[best[7]].q) continue;
				int at = nb < 8 ? nb++ : 7;
				while (at > 0 && m->v[best[at - 1]].q > q) { best[at] = best[at - 1]; at--; }
				best[at] = id;
			}
			for (int i = 0; i < nb; i++) cand_add(mine, &n, 72, best[i], NULL);
		} else
			for (uint32_t i = 0; i < m->h->ntop; i++) cand_add(mine, &n, 72, GPM_ID(m->top[i]), NULL);
	}
	/* learned words with this beginning (only while a word is being typed): the most
	 * used few */
	double ltot = partial ? learned_total(ls, lang, today) : 0;
	if (partial) {
		const struct sword *best[8]; double bw[8]; int nb = 0;
		for (size_t i = store_prefix(ls, lang, x->fp); i < ls->nw && !strcmp(ls->w[i].lang, lang) &&
			     !strncmp(ls->w[i].key, x->fp, x->fpl); i++) {
			double wt = store_weight(&ls->w[i], today);
			if (nb == 8 && wt <= bw[7]) continue;
			int at = nb < 8 ? nb++ : 7;
			while (at > 0 && bw[at - 1] < wt) { best[at] = best[at - 1]; bw[at] = bw[at - 1]; at--; }
			best[at] = &ls->w[i]; bw[at] = wt;
		}
		for (int i = 0; i < nb; i++) {
			int64_t id = m ? model_find(m, best[i]->key) : -1;
			if (id < 0 && best[i]->count < LEARNED_MIN) continue;
			cand_add(mine, &n, 96, id, best[i]);
		}
	}
	for (int i = 0; i < n; i++)
		if (mine[i].id >= 0 && !mine[i].lw) mine[i].lw = store_find(ls, lang, mkey(m, (uint32_t)mine[i].id));

	double l3 = 0.55, l2 = 0.30, l1 = 0.15;
	if (!ts) { l3 = 0; if (bs) { l2 = 0.8; l1 = 0.2; } else { l2 = 0; l1 = 1; } }
	for (int i = 0; i < n && *nc < cap; i++) {
		struct cand *y = &mine[i];
		double p = 0;
		if (y->id >= 0) {
			uint32_t id = (uint32_t)y->id;
			double pt = 0, pb = 0;
			for (const uint32_t *e = ts; e && e < te; e++) if (GPM_ID(*e) == id) { pt = qp(GPM_Q(*e)); break; }
			for (const uint32_t *e = bs; e && e < be; e++) if (GPM_ID(*e) == id) { pb = qp(GPM_Q(*e)); break; }
			p = l3 * pt + l2 * pb + l1 * qp(m->v[id].q);
			snprintf(y->key, sizeof y->key, "%s", mkey(m, id));
			y->disp = m->str + m->v[id].disp;       /* base words: the model's spelling */
		} else {
			snprintf(y->key, sizeof y->key, "%s", y->lw->key);
			y->disp = y->lw->word;
		}
		/* the person's use lifts completions; next words come from the context alone */
		if (y->lw && partial) p += 0.5 * store_weight(y->lw, today) / (ltot + 20.0);
		if (is_removed(y->key)) continue;
		y->score = p;
		y->li = li;
		c[(*nc)++] = *y;
	}
}

/* before: the text before the word being typed (any length), word: the word so far,
 * langs: the active languages in order. Fills out[] and outl[] (the language index of
 * each) with up to NCAND words, best first; returns how many. */
static int predict(const char *const *langs, int nl, int flags, const char *before, size_t blen, const char *word,
		   size_t wlen, char out[NCAND][PT_WORD_MAX * 2 + 8], int outl[NCAND])
{
	if (!(flags & F_SUGGEST)) return 0;
	static struct ctx x;
	if (ctx_parse(&x, before, blen, word, wlen)) return 0;
	learned_refresh();
	double w[MAX_LANGS];
	lang_weights(langs, nl, &x, w);
	struct cand c[96 * MAX_LANGS];
	int nc = 0;
	for (int i = 0; i < nl; i++) {
		int from = nc;
		lang_cands(langs[i], i, &x, c, &nc, 96 * MAX_LANGS);
		for (int j = from; j < nc; j++) c[j].score *= w[i];
	}
	/* one entry per word: the languages' shares add up, the larger one names it */
	for (int i = 0; i < nc; i++) {
		if (c[i].score < 0) continue;
		for (int j = i + 1; j < nc; j++)
			if (c[j].score >= 0 && !strcmp(c[i].key, c[j].key)) {
				if (c[j].score > c[i].score) { double s0 = c[i].score; c[i] = c[j]; c[i].score += s0; }
				else c[i].score += c[j].score;
				c[j].score = -1;
			}
	}
	qsort(c, (size_t)nc, sizeof *c, cand_cmp);
	int n = 0;
	while (n < nc && n < NCAND && c[n].score >= 0) n++;
	/* the case to show */
	int mode = 0;
	if (x.partial) {
		uint32_t c0; int letters = 0, uppers = 0;
		pt_u8dec((const unsigned char *)x.text + x.pws, x.pwl, &c0);
		for (size_t i = 0; i < x.pwl;) {
			uint32_t d; i += pt_u8dec((const unsigned char *)x.text + x.pws + i, x.pwl - i, &d);
			if (pt_is_letter(d)) { letters++; uppers += pt_is_upper(d); }
		}
		if (pt_is_upper(c0)) mode = letters >= 2 && uppers == letters ? 2 : 1;
	} else if ((flags & F_CAPS) && x.ck[0] == PT_SENT) mode = 1;
	for (int i = 0; i < n; i++) {
		put_case(c[i].disp, mode, out[i]);
		outl[i] = c[i].li;
	}
	return n;
}

/* The language a finished word is learned in (docs/predictor.md, "Which language
 * learns"): the picked suggestion's language; else the only active language whose
 * model or learned words know it; else the one that best explains the words before
 * it; else the first. Returns the index in langs. */
static int learn_lang(const char *const *langs, int nl, const char *picked, const char *before, size_t blen,
		      const char *word)
{
	for (int i = 0; i < nl; i++) if (picked && *picked && !strcmp(picked, langs[i])) return i;
	char key[PT_WORD_MAX * 2 + 8];
	pt_fold_str(word, strlen(word), key);
	int knows = -1, nknow = 0;
	for (int i = 0; i < nl; i++) {
		struct model *m = model_get(langs[i]);
		if ((m && model_find(m, key) >= 0) || store_find(&learned, langs[i], key)) { if (knows < 0) knows = i; nknow++; }
	}
	if (nknow == 1) return knows;
	static struct ctx x;
	if (nl == 1 || ctx_parse(&x, before, blen, "", 0) || x.nw == 0) return nknow ? knows : 0;
	int best = 0;
	double bl = -1e300;
	for (int i = 0; i < nl; i++) {
		if (nknow && !((model_get(langs[i]) && model_find(model_get(langs[i]), key) >= 0) || store_find(&learned, langs[i], key)))
			continue;      /* several know it: the best of those */
		double l = ctx_logp(langs[i], &x);
		if (l > bl) { bl = l; best = i; }
	}
	return best;
}

/* ---------------------------------------------------------------- the contract */

/* undo the escapes (\\ \t \n \r) in place; -1 on another escape or a NUL */
static int unescape(char *s, size_t *len)
{
	char *o = s;
	for (char *i = s; *i; i++) {
		if (*i != '\\') { *o++ = *i; continue; }
		switch (*++i) {
		case '\\': *o++ = '\\'; break;
		case 't': *o++ = '\t'; break;
		case 'n': *o++ = '\n'; break;
		case 'r': *o++ = '\r'; break;
		default: return -1;
		}
	}
	*o = 0;
	*len = (size_t)(o - s);
	return 0;
}

static void out_field(const char *s)
{
	putchar('\t');
	for (; *s; s++)
		switch (*s) {
		case '\\': fputs("\\\\", stdout); break;
		case '\t': fputs("\\t", stdout); break;
		case '\n': fputs("\\n", stdout); break;
		case '\r': fputs("\\r", stdout); break;
		default: putchar(*s);
		}
}

static void reply(const char *verb, const char *id, const char *a, const char *b)
{
	fputs(verb, stdout);
	out_field(id);
	if (a) out_field(a);
	if (b) out_field(b);
	putchar('\n');
}

static int valid_id(const char *id)
{
	size_t n = strlen(id);
	if (!n || n > 32) return 0;
	for (; *id; id++)
		if (!((*id >= 'a' && *id <= 'z') || (*id >= 'A' && *id <= 'Z') || (*id >= '0' && *id <= '9') ||
		      *id == '.' || *id == '_' || *id == '-'))
			return 0;
	return 1;
}

#define MAXF 64                 /* a rerank has 7 + 3 x 16 */
struct req { char *f[MAXF]; size_t len[MAXF]; int nf; };

/* split a line at tabs; 0, or an error reason */
static const char *split(char *line, struct req *r)
{
	r->nf = 0;
	if (!*line) return "bad-line";
	for (char *p = line;;) {
		if (r->nf == MAXF) return "bad-line";
		char *t = strchr(p, '\t');
		r->f[r->nf++] = p;
		if (!t) break;
		*t = 0;
		p = t + 1;
	}
	return NULL;
}

static int is_verb(const struct req *r, const char *v) { return r->nf > 0 && !strcmp(r->f[0], v); }

static double pending_age_ms(void)
{
	return now_ms() - (pending_since.tv_sec * 1000.0 + pending_since.tv_nsec / 1e6);
}

static int proto = 1;            /* the contract version the client asked for (hello) */

/* "en,de" -> langs[] (pointers into buf); -1 when a tag is bad, a tag repeats or there
 * are more than MAX_LANGS */
static int split_langs(const char *list, char *buf, size_t n, const char **langs)
{
	size_t l0 = strlen(list);
	if (l0 >= n || !l0 || list[0] == ',' || list[l0 - 1] == ',' || strstr(list, ",,")) return -1;
	strcpy(buf, list);
	int nl = 0;
	char *save, *p;
	for (p = strtok_r(buf, ",", &save); p; p = strtok_r(NULL, ",", &save)) {
		while (*p == ' ') p++;
		size_t l = strlen(p);
		while (l && p[l - 1] == ' ') p[--l] = 0;
		if (nl == MAX_LANGS || !store_valid_lang(p, 0)) return -1;
		for (int i = 0; i < nl; i++) if (!strcmp(langs[i], p)) return -1;
		langs[nl++] = p;
	}
	return nl ? nl : -1;
}

/* The active languages (docs/predictor.md, "Active languages"): `languages` in
 * predict.conf when it is set and valid; else the request's languages that have a model;
 * else the installed languages; else, with none installed, the request's list (learned
 * words only). */
static int active_langs(const char *req, char *buf, size_t n, const char **langs)
{
	char v[256];
	models_refresh();
	if (conf_get("languages", v, sizeof v)) {
		int nl = split_langs(v, buf, n, langs);
		if (nl > 0) return nl;
	}
	if (!*req) return -1;
	int nl = split_langs(req, buf, n, langs), k = 0;
	if (nl < 0) return -1;
	for (int i = 0; i < nl; i++) if (model_get(langs[i])) langs[k++] = langs[i];
	if (k) return k;
	const char *il[MAX_LANGS];
	k = installed_langs(il);
	for (int i = 0; i < k; i++) langs[i] = il[i];
	return k ? k : nl;
}

/* ---------------------------------------------------------------- rerank (version 3) */

/* The weights of the rerank score (docs/predictor.md, Rerank): the ink's score, plus A times
 * the character model's, plus W times (the judge's log-probability plus L per character);
 * only readings whose ink is within M of the best ink compete. Measured on handwriting
 * (GlassineOS/handwriting, lmjudge/check2): they are not settings. */
#define RR_A 0.5
#define RR_W 0.2
#define RR_L 0.5
#define RR_M 8.0

/* rerank is off when predict.conf says `rerank = off` (also false, 0) */
static int rerank_on(void)
{
	char v[64];
	if (!conf_get("rerank", v, sizeof v)) return 1;
	return !(!strcmp(v, "off") || !strcmp(v, "false") || !strcmp(v, "0"));
}

static int parse_num(const char *s, double *v)
{
	char *end;
	if (!*s || strlen(s) > 32) return -1;
	*v = strtod(s, &end);
	return *end || !isfinite(*v) || fabs(*v) > 1e6 ? -1 : 0;
}

static size_t utf8_chars(const char *s)
{
	size_t n = 0;
	for (; *s; s++) if (((unsigned char)*s & 0xC0) != 0x80) n++;
	return n;
}

/* rerank ID LANGS FIELD LINELANG BEFORE K {TEXT INK CHAR}xK -> rerank ID ORDER MARGIN */
static void do_rerank(struct req *r)
{
	const char *id = r->f[1];
	if (proto < 3) { reply("error", id, "unknown-verb", NULL); return; }
	char *e;
	long k = strtol(r->f[6], &e, 10);
	if (*e || k < 1 || k > MAX_READINGS || r->nf != 7 + 3 * (int)k) { reply("error", id, "bad-line", NULL); return; }
	char lbuf[256];
	const char *langs[MAX_LANGS];
	int nl = active_langs(r->f[2], lbuf, sizeof lbuf, langs);
	if (nl < 0) { reply("error", id, "bad-lang", NULL); return; }
	int fl = field_flags(r->f[3]);
	if (fl < 0) { reply("error", id, "bad-field", NULL); return; }
	fl = field_resolve(fl);
	const char *ll = r->f[4];
	if (strcmp(ll, "-") && !store_valid_lang(ll, 0)) { reply("error", id, "bad-lang", NULL); return; }
	double ink[MAX_READINGS], chs[MAX_READINGS], sc[MAX_READINGS];
	const char *txt[MAX_READINGS];
	for (long i = 0; i < k; i++) {
		txt[i] = r->f[7 + 3 * i];
		const char *ci = r->f[8 + 3 * i], *cc = r->f[9 + 3 * i];
		if (strlen(txt[i]) > READING_MAX || parse_num(ci, &ink[i]) || (strcmp(cc, "-") ? parse_num(cc, &chs[i]) : (chs[i] = 0, 0))) {
			reply("error", id, "bad-line", NULL);
			return;
		}
	}
	if (!(fl & F_SUGGEST) || !rerank_on()) {            /* private or no words here: nothing read, nothing said */
		reply("drop", id, NULL, NULL);
		return;
	}
	/* the judge: the line's language when it has one, else the first active language that has */
	const struct judge *j = NULL;
	if (strcmp(ll, "-")) j = judge_get(ll);
	for (int i = 0; !j && i < nl; i++) j = judge_get(langs[i]);
	int order[MAX_READINGS], ne = 0, ni = 0, rest[MAX_READINGS];
	double best = -INFINITY;
	for (long i = 0; i < k; i++) if (ink[i] > best) best = ink[i];
	for (long i = 0; i < k; i++) {
		if (!j || ink[i] < best - RR_M) { rest[ni++] = (int)i; continue; }
		int nt = 0;
		double lp = *txt[i] ? judge_logp(j, r->f[5], r->len[5], txt[i], strlen(txt[i]), &nt) : 0;
		sc[i] = ink[i] + RR_A * chs[i] + RR_W * (lp + RR_L * (double)utf8_chars(txt[i]));
		order[ne++] = (int)i;
	}
	/* by score, the earlier reading first on a tie (insertion: at most 16) */
	for (int a = 1; a < ne; a++) {
		int v = order[a], b = a;
		while (b > 0 && sc[order[b - 1]] < sc[v]) { order[b] = order[b - 1]; b--; }
		order[b] = v;
	}
	for (int a = 0; a < ni; a++) order[ne + a] = rest[a];
	char ob[MAX_READINGS * 3 + 1], mb[32];
	size_t o = 0;
	for (long i = 0; i < k; i++) o += (size_t)snprintf(ob + o, sizeof ob - o, "%s%d", i ? "," : "", order[i]);
	if (ne >= 2) snprintf(mb, sizeof mb, "%.3f", sc[order[0]] - sc[order[1]]);
	else snprintf(mb, sizeof mb, "-");
	reply("rerank", id, ob, mb);
}

static void handle(struct req *r, int superseded)
{
	const char *verb = r->f[0], *id = r->nf > 1 ? r->f[1] : "-";
	static const struct { const char *verb; int nf, nf2; } verbs[] = {
		{ "hello", 3, 3 }, { "predict", 6, 6 }, { "learn", 5, 7 }, { "remove", 4, 4 }, { "restore", 4, 4 },
		{ "rerank", 0, 0 } };
	size_t v;
	for (v = 0; v < sizeof verbs / sizeof *verbs && strcmp(verb, verbs[v].verb); v++) ;
	if (!valid_id(id)) { reply("error", "-", "bad-id", NULL); return; }
	if (v == sizeof verbs / sizeof *verbs) { reply("error", id, "unknown-verb", NULL); return; }
	if (v < 5 && r->nf != verbs[v].nf && r->nf != verbs[v].nf2) { reply("error", id, "bad-line", NULL); return; }
	if (v == 5 && r->nf < 10) { reply("error", id, "bad-line", NULL); return; }
	for (int i = 2; i < r->nf; i++)
		if (unescape(r->f[i], &r->len[i]) || strlen(r->f[i]) != r->len[i]) { reply("error", id, "bad-escape", NULL); return; }
	if (v == 5) { do_rerank(r); return; }

	if (v == 0) {           /* hello ID VERSION: the client's newest; the answer is ours */
		char *end;
		long want = strtol(r->f[2], &end, 10);
		if (*end || want < 1) { reply("error", id, "bad-line", NULL); return; }
		proto = want >= 3 ? 3 : want >= 2 ? 2 : 1;
		reply("hello", id, proto == 3 ? "3" : proto == 2 ? "2" : "1", NULL);
		return;
	}
	char lbuf[256];
	const char *langs[MAX_LANGS];
	int nl = 0;
	if (v <= 2) {
		nl = active_langs(r->f[2], lbuf, sizeof lbuf, langs);
		if (nl < 0) { reply("error", id, "bad-lang", NULL); return; }
	} else if (strcmp(r->f[2], "*") && split_langs(r->f[2], lbuf, sizeof lbuf, langs) < 0) {
		reply("error", id, "bad-lang", NULL);
		return;
	}

	if (v == 1) {           /* predict ID LANGS FIELD BEFORE WORD */
		int fl = field_flags(r->f[3]);
		if (fl < 0) { reply("error", id, "bad-field", NULL); return; }
		fl = field_resolve(fl);
		if (superseded) { reply("drop", id, NULL, NULL); return; }
		char out[NCAND][PT_WORD_MAX * 2 + 8];
		int outl[NCAND];
		int n = fl ? predict(langs, nl, fl, r->f[4], r->len[4], r->f[5], r->len[5], out, outl) : 0;
		fputs("predict", stdout);
		out_field(id);
		for (int i = 0; i < n; i++) {
			out_field(out[i]);
			if (proto >= 2) out_field(langs[outl[i]]);
		}
		putchar('\n');
		return;
	}
	if (v == 2) {           /* learn ID LANGS FIELD WORD | learn ID LANGS FIELD BEFORE WORD PICKED */
		int fl = field_flags(r->f[3]);
		if (fl < 0) { reply("error", id, "bad-field", NULL); return; }
		fl = field_resolve(fl);
		int full = r->nf == 7;
		const char *w = full ? r->f[5] : r->f[4], *picked = full ? r->f[6] : "";
		size_t wl = strlen(w);
		if (*picked && !store_valid_lang(picked, 0)) { reply("error", id, "bad-lang", NULL); return; }
		if (!(fl & F_LEARN) || wl < 2 || !store_valid_word(w) || !learning_on()) { reply("learn", id, "skip", NULL); return; }
		learned_refresh();
		char key[PT_WORD_MAX * 2 + 8];
		pt_fold_str(w, wl, key);
		if (!have_store_path || learned_unreadable || store_removed(&learned, key)) { reply("learn", id, "skip", NULL); return; }
		const char *lang = langs[learn_lang(langs, nl, picked, full ? r->f[4] : "", full ? r->len[4] : 0, w)];
		if (!pending.nw) clock_gettime(CLOCK_MONOTONIC, &pending_since);
		store_learn(&pending, lang, w, 1, store_today());
		store_learn(&learned, lang, w, 1, store_today());
		learned_total_used(lang);
		reply("learn", id, "ok", proto >= 2 ? lang : NULL);
		return;
	}
	/* remove / restore ID LANGS WORD: in every language, written at once */
	const char *w = r->f[3];
	if (!store_valid_word(w)) { reply("error", id, "bad-word", NULL); return; }
	learned_refresh();
	if (!have_store_path || learned_unreadable) { reply("error", id, "store", NULL); return; }
	if (v == 3) {
		if (learned_write(op_remove, "*", w)) { reply("error", id, "store", NULL); return; }
		reply("remove", id, "ok", NULL);
	} else {
		char key[PT_WORD_MAX * 2 + 8];
		pt_fold_str(w, strlen(w), key);
		int had = store_removed(&learned, key);
		if (had && learned_write(op_restore, "*", w)) { reply("error", id, "store", NULL); return; }
		reply("restore", id, had ? "ok" : "none", NULL);
	}
}

static volatile sig_atomic_t stop;
static void on_signal(int s) { (void)s; stop = 1; }

static int serve(void)
{
	struct sigaction sa = { 0 };
	sa.sa_handler = on_signal;
	sigaction(SIGTERM, &sa, NULL);
	sigaction(SIGINT, &sa, NULL);
	sigaction(SIGHUP, &sa, NULL);
	signal(SIGPIPE, SIG_IGN);

	static char buf[MAX_LINE * 8 + 1];
	size_t len = 0;
	int discarding = 0, eof = 0;
	while (!stop && !eof) {
		int timeout = -1;
		if (pending.nw) {
			double idle = FLUSH_IDLE_MS - (now_ms() - last_request_ms), max = FLUSH_MAX_MS - pending_age_ms();
			double left = idle < max ? idle : max;
			timeout = left > 0 ? (int)left + 1 : 0;
		}
		struct pollfd pfd = { 0, POLLIN, 0 };
		int pr = poll(&pfd, 1, timeout);
		if (pr < 0) { if (errno == EINTR) continue; break; }
		if (pr == 0) { flush_pending(); continue; }
		/* everything that is already there, so older predictions can be dropped */
		do {
			ssize_t n = read(0, buf + len, sizeof buf - 1 - len);
			if (n < 0) { if (errno == EINTR) { if (stop) break; continue; } eof = 1; break; }
			if (n == 0) { eof = 1; break; }
			len += (size_t)n;
		} while (len < sizeof buf - 1 && poll(&pfd, 1, 0) == 1 && (pfd.revents & POLLIN));

		last_request_ms = now_ms();
		/* the complete lines */
		char *lines[4096]; const char *errs[4096]; int nl = 0;
		size_t at = 0;
		for (size_t i = 0; i < len; i++) {
			if (buf[i] != '\n') continue;
			buf[i] = 0;
			const char *e = NULL;
			if (discarding) { discarding = 0; at = i + 1; continue; }
			if (i - at > MAX_LINE) e = "too-long";
			else if (memchr(buf + at, 0, i - at)) e = "bad-line";
			if (nl < 4096) { errs[nl] = e; lines[nl++] = buf + at; }
			else reply("error", "-", "busy", NULL);
			at = i + 1;
		}
		struct req rs[64];
		int last_predict = -1;
		/* the newest prediction is the one answered */
		for (int i = 0; i < nl; i++) if (!errs[i] && !strncmp(lines[i], "predict\t", 8)) last_predict = i;
		for (int i = 0; i < nl; i++) {
			struct req *r = &rs[i % 64];
			if (errs[i]) { reply("error", "-", errs[i], NULL); continue; }
			const char *err = split(lines[i], r);
			if (err) { reply("error", "-", err, NULL); continue; }
			handle(r, is_verb(r, "predict") && i != last_predict);
		}
		if (pending.nw >= FLUSH_AFTER_N) flush_pending();
		/* keep an incomplete line; one longer than allowed is dropped up to its end */
		memmove(buf, buf + at, len - at);
		len -= at;
		if (len > MAX_LINE) {
			if (!discarding) reply("error", "-", "too-long", NULL);
			discarding = 1;
			len = 0;
		}
		if (fflush(stdout) == EOF) break;
	}
	if (eof && len && !discarding) reply("error", "-", "bad-line", NULL);
	fflush(stdout);
	flush_pending();
	return 0;
}

/* ---------------------------------------------------------------- the words command */

static int usage(void)
{
	fputs("usage: glassine-predict\n"
	      "       glassine-predict words list [-l LANG] [-s TEXT]\n"
	      "       glassine-predict words removed [-s TEXT]\n"
	      "       glassine-predict words remove|restore WORD\n"
	      "       glassine-predict words erase\n"
	      "       glassine-predict bench [-l] LANG[,LANG...] TEXTFILE\n"
	      "       glassine-predict judge LANG   (BEFORE TAB TEXT lines in; log-probability and tokens out)\n", stderr);
	return 2;
}

static const struct store *sort_store;
static uint32_t sort_today;
static int by_use(const void *a, const void *b)
{
	const struct sword *x = &sort_store->w[*(const size_t *)a], *y = &sort_store->w[*(const size_t *)b];
	if (x->count != y->count) return x->count > y->count ? -1 : 1;
	if (x->day != y->day) return x->day > y->day ? -1 : 1;
	int c = strcmp(x->key, y->key);
	return c ? c : strcmp(x->lang, y->lang);
}

static int words(int argc, char **argv)
{
	if (argc < 1) return usage();
	const char *cmd = argv[0], *lang = NULL, *search = NULL, *word = NULL;
	for (int i = 1; i < argc; i++) {
		if (!strcmp(argv[i], "-l") && i + 1 < argc) lang = argv[++i];
		else if (!strcmp(argv[i], "-s") && i + 1 < argc) search = argv[++i];
		else if (argv[i][0] == '-' && argv[i][1]) return usage();
		else if (!word) word = argv[i];
		else return usage();
	}
	int listing = !strcmp(cmd, "list") || !strcmp(cmd, "removed");
	int changing = !strcmp(cmd, "remove") || !strcmp(cmd, "restore");
	if (!listing && !changing && strcmp(cmd, "erase")) return usage();
	if ((changing != (word != NULL)) || (search && !listing) || (lang && strcmp(cmd, "list"))) return usage();
	if (lang && !store_valid_lang(lang, 0)) { fputs("glassine-predict: bad language\n", stderr); return 2; }
	if (word && !store_valid_word(word)) { fputs("glassine-predict: not a word\n", stderr); return 2; }
	char dir[4096];
	if (store_dir(dir, sizeof dir)) { fputs("glassine-predict: no home directory\n", stderr); return 1; }
	struct store s;
	if (listing) {
		if (store_load(&s, dir)) { fputs("glassine-predict: the learned words file can't be read\n", stderr); return 1; }
		char fs[PT_WORD_MAX * 4 + 8] = "";
		if (search) { if (strlen(search) > PT_WORD_MAX * 2) return usage(); pt_fold_str(search, strlen(search), fs); }
		if (!strcmp(cmd, "list")) {
			size_t *ix = malloc((s.nw + 1) * sizeof *ix), n = 0;
			if (!ix) return 1;
			for (size_t i = 0; i < s.nw; i++)
				if ((!lang || !strcmp(s.w[i].lang, lang)) && (!*fs || strstr(s.w[i].key, fs))) ix[n++] = i;
			sort_store = &s; sort_today = store_today();
			qsort(ix, n, sizeof *ix, by_use);
			for (size_t i = 0; i < n; i++)
				printf("%s\t%s\t%u\t%u\n", s.w[ix[i]].lang, s.w[ix[i]].word, s.w[ix[i]].count, s.w[ix[i]].day);
			free(ix);
		} else
			for (size_t i = 0; i < s.nx; i++)
				if (!*fs || strstr(s.x[i].key, fs)) printf("%s\n", s.x[i].word);
		store_free(&s);
		return fflush(stdout) ? 1 : 0;
	}
	int lk = store_lock(dir);
	if (lk < 0) { fputs("glassine-predict: can't lock the learned words\n", stderr); return 1; }
	if (store_load(&s, dir)) { close(lk); fputs("glassine-predict: the learned words file can't be read\n", stderr); return 1; }
	if (!strcmp(cmd, "remove")) store_remove(&s, word);
	else if (!strcmp(cmd, "restore")) store_restore(&s, word);
	else store_erase(&s);
	int r = store_save(&s, dir);
	store_free(&s);
	close(lk);
	if (r) { fputs("glassine-predict: can't write the learned words\n", stderr); return 1; }
	return 0;
}

/* ---------------------------------------------------------------- measurements */

static int dcmp(const void *a, const void *b) { double x = *(const double *)a, y = *(const double *)b; return x < y ? -1 : x > y; }

/* Types every line of TEXTFILE letter by letter: the time of each prediction, and how
 * often the next word is among the three (before its first letter, after one, after two).
 * The person's store is never used; with learn, each typed word is learned in memory as
 * the keyboard would, starting from nothing. */
static int bench(const char *list, const char *file, int learn)
{
	char lbuf[256];
	const char *langs[MAX_LANGS];
	int nl = split_langs(list, lbuf, sizeof lbuf, langs);
	if (nl < 0) return usage();
	FILE *f = fopen(file, "r");
	no_store = 1;           /* the base model alone */
	if (!f || !model_get(langs[0])) { fputs("glassine-predict: bench needs the text and the model\n", stderr); return 1; }
	size_t cap = 1 << 20, n = 0;
	double *t = malloc(cap * sizeof *t);
	long hit[3] = { 0 }, tries[3] = { 0 }, saved = 0, typed = 0;
	char *line = NULL; size_t lc = 0; ssize_t ll;
	char out[NCAND][PT_WORD_MAX * 2 + 8];
	int outl[NCAND];
	int lines = 0;
	while ((ll = getline(&line, &lc, f)) > 0 && lines < 20000) {
		lines++;
		if (line[ll - 1] == '\n') line[--ll] = 0;
		size_t pos = 0, ws, wl;
		int k;
		while ((k = pt_next(line, (size_t)ll, &pos, &ws, &wl, 0)) != PT_END) {
			if (k != PT_WORD) continue;
			char fw[PT_WORD_MAX * 2 + 8];
			pt_fold_str(line + ws, wl, fw);
			int done = 0;
			typed += (long)wl;
			for (size_t p = 0; p <= wl && p < 3 + wl; p++) {
				if (p && (line[ws + p - 1] & 0xC0) == 0x80) continue;
				double t0 = now_ms();
				int c = predict(langs, nl, F_SUGGEST, line, ws, line + ws, p, out, outl);
				double dt = now_ms() - t0;
				if (n == cap) t = realloc(t, (cap *= 2) * sizeof *t);
				t[n++] = dt;
				int ok = 0;
				for (int i = 0; i < c; i++) {
					char fo[PT_WORD_MAX * 2 + 8];
					pt_fold_str(out[i], strlen(out[i]), fo);
					if (!strcmp(fo, fw)) ok = 1;
				}
				if (p < 3) { tries[p]++; hit[p] += ok; }
				if (ok && !done) { done = 1; saved += (long)(wl - p); }
			}
			if (learn && wl >= 2) {
				char wd[PT_WORD_MAX + 1];
				memcpy(wd, line + ws, wl); wd[wl] = 0;
				const char *lang = langs[learn_lang(langs, nl, NULL, line, ws, wd)];
				store_learn(&learned, lang, wd, 1, store_today());
				learned_total_used(lang);
			}
		}
	}
	fclose(f);
	/* the worst case: a 4 KB context and a one-letter word */
	char big[4096];
	for (size_t i = 0; i < sizeof big; i++) big[i] = "the quick brown fox jumps over the lazy dog "[i % 44];
	double worst = 0;
	for (int i = 0; i < 1000; i++) {
		double t0 = now_ms();
		predict(langs, nl, F_SUGGEST, big, sizeof big, "t", 1, out, outl);
		double dt = now_ms() - t0;
		if (dt > worst) worst = dt;
	}
	qsort(t, n, sizeof *t, dcmp);
	printf("predictions %zu: p50 %.3f ms, p99 %.3f ms, max %.3f ms; 4 KB context, one letter: max %.3f ms\n",
	       n, n ? t[n / 2] : 0, n ? t[n * 99 / 100] : 0, n ? t[n - 1] : 0, worst);
	if (learn) printf("learned words at the end: %zu\n", learned.nw);
	printf("next word in the three: %.1f%% before a letter, %.1f%% after one, %.1f%% after two; letters saved %.1f%%\n",
	       tries[0] ? 100.0 * hit[0] / tries[0] : 0, tries[1] ? 100.0 * hit[1] / tries[1] : 0,
	       tries[2] ? 100.0 * hit[2] / tries[2] : 0, typed ? 100.0 * saved / typed : 0);
	free(t); free(line);
	return 0;
}

/* host check of a judge file: each line of stdin is BEFORE TAB TEXT (no escapes); out: ln P and the token count */
static int judge_cmd(const char *lang)
{
	const struct judge *j = judge_get(lang);
	if (!j) { fprintf(stderr, "glassine-predict: no usable judge for %s\n", lang); return 1; }
	char *line = NULL;
	size_t cap = 0;
	ssize_t n;
	while ((n = getline(&line, &cap, stdin)) > 0) {
		if (line[n - 1] == '\n') line[--n] = 0;
		char *t = strchr(line, '\t');
		if (!t) { puts("error"); continue; }
		*t++ = 0;
		int nt;
		double lp = judge_logp(j, line, strlen(line), t, strlen(t), &nt);
		printf("%.17g\t%d\n", lp, nt);
	}
	free(line);
	return 0;
}

int main(int argc, char **argv)
{
	if (argc == 1) return serve();
	if (!strcmp(argv[1], "judge") && argc == 3) return judge_cmd(argv[2]);
	if (!strcmp(argv[1], "words")) return words(argc - 2, argv + 2);
	if (!strcmp(argv[1], "bench") && argc == 4) return bench(argv[2], argv[3], 0);
	if (!strcmp(argv[1], "bench") && argc == 5 && !strcmp(argv[2], "-l")) return bench(argv[3], argv[4], 1);
	return usage();
}
