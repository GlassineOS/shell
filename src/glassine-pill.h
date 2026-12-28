/* glassine-pill.h — the sleep pill (spec 004): its words and its layout, for
 * glassine-sleep-pill (a picture for the panel daemon) and glassine-shell (a surface,
 * spec 032). A header: i18n.h's catalogue is per translation unit.
 *
 * SPDX-License-Identifier: GPL-2.0-or-later */
#ifndef GLASSINE_PILL_H
#define GLASSINE_PILL_H
#include <math.h>
#include <string.h>
#include <time.h>
#include <glassine-ui.h>
#include "i18n.h"

/* the pill's words, by mode: the only place they are written */
typedef struct { const char *mode, *title, *hint; int timed; } PillMode;
static inline const PillMode *pill_mode(const char *mode)
{
    static const PillMode modes[] = {
        { "sleep",     N_("Sleeping"),    N_("Press the power key to wake"),   1 },
        { "hibernate", N_("Hibernating"), N_("Press the power key to resume"), 1 },
        { "resume",    N_("Waking up…"),  N_("Back in a moment"),              0 },
    };
    for (size_t i = 0; i < sizeof modes / sizeof *modes; i++)
        if (!strcmp(mode, modes[i].mode)) return &modes[i];
    return NULL;
}

/* the time text: "Since HH:MM", now; empty for a mode without the time */
static inline void pill_since(const PillMode *m, char *out, size_t n)
{
    time_t t = time(NULL);
    if (!m->timed || !strftime(out, n, _("Since %H:%M"), localtime(&t))) out[0] = 0;
}

/* the Material "bedtime" crescent, outlined: a disc less a disc offset to the
 * upper right, centred on cx,cy in an s-px square */
static inline void moon(UiGc *g, double cx, double cy, double s, double lw, ui_col c)
{
    cairo_t *cr = g->cr;
    double r = s * 0.44, ox = cx - s * 0.03, oy = cy + s * 0.03;
    double r2 = r * 0.78, dx = r * 0.50, dy = -r * 0.42;
    cairo_set_line_width(cr, lw);
    cairo_set_source_rgba(cr, ((c >> 16) & 255) / 255.0, ((c >> 8) & 255) / 255.0, (c & 255) / 255.0, 1);
    /* the crescent's outline: the outer circle where it is outside the cut
     * disc, the cut circle where it is inside the outer disc */
    cairo_save(cr);
    cairo_set_fill_rule(cr, CAIRO_FILL_RULE_EVEN_ODD);
    cairo_rectangle(cr, cx - s, cy - s, 2 * s, 2 * s);
    cairo_arc(cr, ox + dx, oy + dy, r2, 0, 2 * M_PI);
    cairo_clip(cr);
    cairo_new_path(cr);
    cairo_arc(cr, ox, oy, r, 0, 2 * M_PI);
    cairo_stroke(cr);
    cairo_restore(cr);
    cairo_save(cr);
    cairo_arc(cr, ox, oy, r, 0, 2 * M_PI);
    cairo_clip(cr);
    cairo_new_path(cr);
    cairo_arc(cr, ox + dx, oy + dy, r2, 0, 2 * M_PI);
    cairo_stroke(cr);
    cairo_restore(cr);
}

/* the pill in the person's view (vw x vh design px), in g's voice: its height, and box
 * (x y w h) where it is; a height over PILL_MAX_H: nothing drawn (no usable fonts) */
#define PILL_MAX_H 200
static inline double pill_draw(UiGc *g, const PillMode *m, double vw, double vh, const char *since, double box[4])
{
    const UiVoice *T = g->t;
    const char *title = tr(m->title), *hint_text = tr(m->hint);
    /* the design: overlay padding 0 24 40, max-width 420; pill padding 14 28 14 18,
     * gap 16; a 48 px ring with the moon; "Sleeping" headFont at 20 px (line
     * 1.15), the hint in dateFont, sub colour (line 1.35); the time 12 px, sub */
    UiFont head = ui_font_px(&T->headFont, 20), hint = T->dateFont, tf = ui_font_px(&T->dateFont, 12);
    double th, hh2, sh = 0;
    ui_text_w(g, &head, title, &th);
    ui_text_w(g, &hint, hint_text, &hh2);
    double sw = *since ? ui_text_w(g, &tf, since, &sh) : 0;
    double w = fmin(420, vw - 48), blk = th + 3 + hh2, h = 14 + fmax(48, blk) + 14;
    double x = (vw - w) / 2, y = vh - 40 - h;
    box[0] = x; box[1] = y; box[2] = w; box[3] = h;
    if (h > PILL_MAX_H) return h;       /* text this tall: no usable fonts */
    UiBox b = T->card;
    for (int i = 0; i < 4; i++) b.r[i] = UI_HALF;
    ui_box(g, x, y, w, h, &b);
    double cy = y + h / 2, x0 = x + 18;
    ui_stroke_rrect(g, x0 + 0.75, cy - 24 + 0.75, 46.5, 46.5, 23.25, 1.5, T->ink, 0);
    moon(g, x0 + 24, cy, 26, 1.6, T->ink);
    double tx = x0 + 48 + 16, tw = x + w - 28 - sw - 16 - tx;
    ui_text(g, &head, title, tx, cy - blk / 2, 0, tw, T->ink, NULL);
    ui_text(g, &hint, hint_text, tx, cy - blk / 2 + th + 3, 0, tw, T->sub, NULL);
    if (*since) ui_text(g, &tf, since, x + w - 28, cy - sh / 2, 2, 0, T->sub, NULL);
    return h;
}

#endif
