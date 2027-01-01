/* glassine-shell — the e-ink desktop shell: the top bar and
 * its popups, drawn natively (cairo + Pango on layer-shell surfaces), after the "E-ink Shell"
 * design (four voices, one layout: the voices and the drawing are GlassineOS/ui's,
 * glassine-ui.h).
 *
 * bar Home (shows or hides Home, glassine-swayd's: pressed while it
 * is shown) | the screen button: "n/N" in a small screen frame,
 * then the screen's apps' icons in reading order; opens Overview
 * (spec 001 FR-001..004) | clock + notification counter, Wi-Fi,
 * battery, keyboard, refresh | quick settings. A layer-shell
 * surface with an exclusive zone.
 * overview the screens, four a page: each its preview (tap = go there),
 * its apps' icons in four slots around it, under it move it
 * earlier / close it with its apps / move it later. Tap an app:
 * it moves -- arrows beside the other apps place it, its own
 * actions (close, immersive, new screen) sit in a half-circle
 * around it (FR-010..019); an immersive app (sway's fullscreen,
 * over the bar) has a heavy ring and its screen's title says so
 * notices (tap on the clock) the notifications (glassine-shell-notify.c):
 * tap = open, x = dismiss, clear all
 * divider (tap on a glassine-swayd handle) Swap on every divider,
 * Direction on a two-window screen, the crossing toggle on a 2 x 2
 * one; they stay until a tap elsewhere or Escape (FR-022..024)
 * quick Wi-Fi, Bluetooth, mute, refresh (hold one: its settings app);
 * front light, warmth, volume (hold a light label: the light
 * settings); e-ink mode for other apps; rotation (auto or one of
 * four, /etc/glassine/rotation via glassine-settings-root, glassine-rotd turns
 * the screen). On a landscape screen two columns.
 * power (the button next to the settings gear) sleep, restart (soft where
 * GlassineOS/boot's restart step allows: its second line says which), restart
 * fully (always through the hardware), power off, restart into the other
 * system, recovery or the start menu
 * (only where the board's loader takes the request: glassine-loader-mark
 * can-request menu, GlassineOS/boot): one tap (the popup is the
 * confirmation)
 * bar show (sway's Show bar gesture, spec 001 FR-061) over an immersive
 * app on the current screen: the bar on the overlay layer, above
 * it, until 5 s after the last touch on it (a popup opened from
 * it keeps it up until it closes); no immersive app: nothing
 * resizing while a glassine-swayd handle is dragged: only the bar moves (drawn
 * by glassine-swayd / glassine-epdd-desktop) and, for rows, the 1/3 1/2 2/3 snap
 * marks
 *
 * Why not GTK/Python (glassine-popupd): a tap has to become ink fast. Everything
 * here is one resident process; a popup is a cairo image in RAM that goes out
 * as a wl_shm buffer, damaged only where it changed (pressing a button repaints
 * that button only); glassine-epdd-desktop paints a new popup fast (pol_popup, sway's
 * "popup" hint). Touch feedback is inversion of the pressed target (e-ink: one
 * clean change, no animation).
 *
 * Theme: ~/.config/glassine-shell/theme (white | editorial | stationery | scrapbook), switched
 * live by "glassine-shell theme NAME" or a tap on the quick settings title. The name
 * is published (be_theme_publish): glassine-swayd draws its divider handles to match.
 *
 * Requests (datagrams on $XDG_RUNTIME_DIR/glassine-shell, NUL-separated words):
 * toggle VIEW overview | quick | notices | power ("workspaces" = overview;
 * home | launcher = the request home)
 * home show or hide Home: "home toggle" to glassine-swayd (the
 * bar's button, the Home gesture)
 * bar show the bar over an immersive app for 5 s (FR-061)
 * home VISIBLE HOLE (glassine-swayd, on every change) Home is shown (0|1);
 * the empty screen under it, its number (0: none)
 * divider-tap | dividers N,ORIENT0 x,y,w,h,vert,level,a,b,pos... (glassine-swayd;
 * level 0 the main line, 1/2 the inner line of half 0/1; pos a
 * fraction; the old 8-field form without pos is read too)
 * drag VERT POS A0 ALEN C0 CLEN | dragend (glassine-swayd)
 * theme NAME | close
 * launch ID [new|here [ARG]] start the app (desktop id): first "next new|here" to
 * glassine-swayd (where its window goes), "next hole" while
 * Home sits on an empty screen; without where: as glassine-swayd
 * places it. ARG (spec 001 FR-045..048): an absolute path of
 * an existing file, where the Exec line's %f %F %u %U is (else
 * appended), or Settings' page; anything else: refused, logged,
 * no "next". An app that runs once (DBusActivatable or
 * SingleMainWindow) and has a window, or is starting: no "next", no
 * placeholder, no second start; its window is focused. With ARG the
 * launch runs all the same, to hand it over (FR-049)
 * open ID its window if it has one, else launch
 * sleep-picture sleep|hibernate|off the sleep pill over everything, and gone (spec 032)
 * light up|down|warmer|cooler the front light one step, as the quick settings'
 * sliders do (the keyboard's brightness keys, sway keys.conf)
 * verbose toggle the log (render times etc.)
 *
 * To glassine-swayd (spec 001): place M T DIR, newscreen M 0, full M, scrmove N D,
 * scrclose N, swaphalves W, swapin W, direction W, cross W, home toggle|hide,
 * next new|here|hole.
 *
 * glassine-shell [-v] run (session autostart)
 * glassine-shell theme NAME switch the theme
 * glassine-shell toggle VIEW | home | bar show | close | verbose | launch ID [new|here [ARG]] | light STEP | sleep-picture MODE send a request
 * GLASSINE_SHELL_HITS=DIR (host tests) the targets of each render to DIR/bar, DIR/pop
 */
#define _GNU_SOURCE
#include <ctype.h>
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <math.h>
#include <poll.h>
#include <signal.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/file.h>
#include <sys/inotify.h>
#include <sys/socket.h>
#include <sys/syscall.h>
#include <sys/stat.h>
#include <sys/un.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>
#include <glib.h>
#include "i18n.h"
#include "glassine-pill.h"
#include "glassine-shell-be.h"
#include "wayland/swayd-size.h"

int verbose;

double S;                               /* device px per logical px: the output's factor (be_init) */
int SW, SH;
static double LW, LH;
static const Theme *T;
#define NGFD 16                         /* GLib poll fds at most */
/* glassine-swayd's places (dividers, drags) are in its units, half a logical px: device
 * px here (each edge rounded, as the compositor puts a logical edge on the output) */
#define SWAYD_U 2
static int swayd_dev(int u) { return (int)lround(u * S / SWAYD_U); }

double now_ms(void)
{
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return ts.tv_sec * 1e3 + ts.tv_nsec / 1e6;
}

/* ============================================================================
 * surfaces: an image in RAM, shown by the backend
 * ========================================================================== */
enum {
    A_NONE, A_BACKDROP,
    A_BAR_HOME, A_BAR_WS, A_BAR_NOTIF, A_BAR_REFRESH, A_BAR_KBD, A_BAR_QS,
    A_QS_TITLE, A_QS_TOGGLE, A_QS_SLABEL, A_QS_SLIDER, A_QS_FLUID, A_QS_SETTINGS,
    A_QS_PWR, A_QS_ROT, A_P_ACT, A_P_CANCEL,
    A_WS_GOTO, A_WS_RESTORE,
    A_BAR_OV, A_BAR_CHG, A_BAR_DEV, A_BAR_CLOSE, A_OV_X, A_OV_PICK, A_OV_PUT, A_OV_NEW, A_OV_CLOSEAPP, A_OV_FULL, A_OV_CANCEL,
    A_OV_PREV, A_OV_NEXT, A_SCR_PREV, A_SCR_CLOSE, A_SCR_NEXT,
    A_N_CLEAR, A_N_OPEN, A_N_DISMISS,
    A_DIV_SWAP, A_DIV_DIR, A_DIV_CROSS,
};
Surf bar, pop, rail, shut, slp, osd;
static const char *surf_name(const Surf *s) { return s == &bar ? "bar" : s == &pop ? "pop" : s == &shut ? "shut" : s == &slp ? "sleep" : s == &osd ? "volume" : "rail"; }

/* the sleep picture (spec 032, see sleep_picture) */
static struct {
    const PillMode *mode;               /* not NULL: shown, nothing else is drawn */
    int presented;
    double due;                         /* not 0: waiting for its frame until then */
    double awake, slept;                /* awake since then; what slept_ms() was then */
    char since[32];
} sp;
static int frozen(const Surf *s) { return sp.mode && s != &slp; }

static Surf *cur_s;
static Gc *cur_g;
static double bx0, by0, bx1, by1;       /* layout pass: what the view covers */

static void bound(double x, double y, double w, double h, double m)
{
    if (x - m < bx0) bx0 = x - m;
    if (y - m < by0) by0 = y - m;
    if (x + w + m > bx1) bx1 = x + w + m;
    if (y + h + m > by1) by1 = y + h + m;
}

static void hit(double x, double y, double w, double h, int act, int arg, WinId win)
{
    if (!cur_g->paint || cur_s->nhit >= MAXHIT) return;
    /* a target takes taps on at least the minimum both ways (spec 012 FR-022: 7 mm on the
     * glass at any interface size), grown around its centre and kept on the screen; what is
     * drawn keeps the design's size (x y w h; tx ty tw th the taps'). A later target wins
     * where they overlap. */
    double t = ui_min_tap(), tx = x, ty = y, tw = w, th = h;
    if (act != A_NONE && tw < t) { tx -= (t - tw) / 2; tw = t; if (tx < 0) tx = 0; if (tx + tw > LW) tx = LW - tw; }
    if (act != A_NONE && th < t) { ty -= (t - th) / 2; th = t; if (ty < 0) ty = 0; if (ty + th > LH) ty = LH - th; }
    cur_s->hit[cur_s->nhit++] = (Hit){ x, y, w, h, act, arg, win, tx, ty, tw, th };
}

/* the pressed target (inverted) */
/* down: a press arrived and its release not yet; a touch press can be held
 * (the workspace buttons) like a mouse press. */
static struct { Surf *s; int act, arg; WinId win; double x, y, w, h; int consumed, down; double t;
                } press;

/* A pressed bar button wears the look its tap leads to (on its plate, or off it where it is on) instead of being
 * inverted, and keeps it until what it shows or hides says so (BAR_LOOK_MS at most): one change of the panel a tap,
 * none of them to black. act -1: none; until 0: the finger is down */
#define BAR_LOOK_MS 600
static struct { int act, on; double until; } barl = { -1, 0, 0 };
static int bar_on(int act, int on)
{
    if (barl.act != act) return on;
    if (barl.until && (on == barl.on || now_ms() >= barl.until)) { barl.act = -1; return on; }
    return barl.on;
}

static void hits_dump(const Surf *s, const char *file);
static void surf_hide(Surf *s)
{
    if (frozen(s)) return;              /* the screen stays as it is (spec 032) */
    if (s->grabbed) { be_ungrab_pointer(); be_ungrab_keyboard(); s->grabbed = 0; }
    be_surf_unmap(s);
    s->mapped = 0;
    s->nhit = 0;
    hits_dump(s, surf_name(s));
}

/* s's surface gone: the next render makes a new one, above what its layer has by then */
static void surf_drop(Surf *s)
{
    be_surf_drop(s);
    s->mapped = 0; s->nhit = 0;
    s->wd = s->ht = 0;                  /* (the new surface needs its buffers) */
}

static void surf_alloc(Surf *s, int x, int y, int w, int h, const int l[4])
{
    int resized = s->wd != w || s->ht != h;
    if (resized) {
        if (s->img) cairo_surface_destroy(s->img);
        free(s->prev);
        s->img = cairo_image_surface_create(CAIRO_FORMAT_ARGB32, w, h);
        s->prev = malloc((size_t)w * h * 4);
        memset(s->prev, 0x5a, (size_t)w * h * 4);          /* != any frame: first put is whole */
    }
    be_surf_config(s, x, y, w, h, l, resized);
    s->x = x; s->y = y; s->wd = w; s->ht = h;
    s->lx = l[0]; s->ly = l[1]; s->lw = l[2]; s->lh = l[3];
}

/* send the part of the image that changed since the last put */
static void surf_put(Surf *s)
{
    uint32_t *p = (uint32_t *)cairo_image_surface_get_data(s->img);
    int stride = cairo_image_surface_get_stride(s->img) / 4, w = s->wd, h = s->ht;
    int y0 = -1, y1 = -1, x0 = w, x1 = -1;
    for (int y = 0; y < h; y++) {
        uint32_t *a = p + (size_t)y * stride, *b = s->prev + (size_t)y * w;
        if (!memcmp(a, b, w * 4)) continue;
        if (y0 < 0) y0 = y;
        y1 = y;
        int l = 0, r = w - 1;
        while (l < w && a[l] == b[l]) l++;
        while (r > l && a[r] == b[r]) r--;
        if (l < x0) x0 = l;
        if (r > x1) x1 = r;
        memcpy(b, a, w * 4);
    }
    if (y0 < 0) return;
    be_surf_put(s, x0, y0, x1 - x0 + 1, y1 - y0 + 1);
    LOG("put %dx%d+%d+%d", x1 - x0 + 1, y1 - y0 + 1, s->x + x0, s->y + y0);
}

/* premultiplied edge pixels made opaque: no grey fringe around a card */
void surf_harden(Surf *s, unsigned char *m)
{
    uint32_t *p = (uint32_t *)cairo_image_surface_get_data(s->img);
    int stride = cairo_image_surface_get_stride(s->img) / 4, w = s->wd, h = s->ht, bpr = (w + 7) / 8;
    for (int y = 0; y < h; y++)
        for (int x = 0; x < w; x++) {
            uint32_t v = p[(size_t)y * stride + x];
            unsigned a = v >> 24;
            if (a < 128) { p[(size_t)y * stride + x] = 0; continue; }
            if (m) m[y * bpr + x / 8] |= 1 << (x & 7);
            if (a < 255) {
                unsigned r = ((v >> 16) & 255) * 255 / a, g = ((v >> 8) & 255) * 255 / a, b = (v & 255) * 255 / a;
                p[(size_t)y * stride + x] = 0xff000000u | (r > 255 ? 255 : r) << 16 | (g > 255 ? 255 : g) << 8 | (b > 255 ? 255 : b);
            }
        }
}

typedef void (*View)(Gc *g);

/* GLASSINE_SHELL_HITS=DIR (host tests, test/shell): after each render, the
 * surface's targets to DIR/bar or DIR/pop, one per line: "NAME ARG WIN X Y W H"
 * (the drawn control; DIR/bar.tap, DIR/pop.tap the same with the area taking its taps)
 * (logical px, WIN in hex), so a test can tap a target by what it does */
static const char *act_name(int a)
{
    switch (a) {
    case A_BAR_HOME: return "home";
    case A_BAR_OV: return "screen";
    case A_BAR_NOTIF: return "notices";
    case A_BAR_KBD: return "kbd";
    case A_BAR_REFRESH: return "refresh";
    case A_BAR_CHG: return "changes";
    case A_BAR_DEV: return "developer";
    case A_BAR_CLOSE: return "close";
    case A_BAR_QS: return "qs";
    case A_QS_PWR: return "qs-power";
    case A_QS_SLIDER: return "qs-slider";
    case A_QS_TOGGLE: return "qs-toggle";
    case A_QS_FLUID: return "qs-fluid";
    case A_QS_ROT: return "qs-rot";
    case A_QS_SETTINGS: return "qs-settings";
    case A_P_ACT: return "pwr-act";
    case A_P_CANCEL: return "pwr-cancel";
    case A_OV_X: return "ov-close";
    case A_OV_CANCEL: return "ov-cancel";
    case A_OV_PICK: return "ov-pick";
    case A_OV_PUT: return "ov-put";
    case A_OV_CLOSEAPP: return "ov-closeapp";
    case A_OV_FULL: return "ov-full";
    case A_OV_NEW: return "ov-new";
    case A_OV_PREV: return "ov-prev";
    case A_OV_NEXT: return "ov-next";
    case A_WS_GOTO: return "ov-goto";
    case A_WS_RESTORE: return "ov-restore";
    case A_SCR_PREV: return "scr-prev";
    case A_SCR_CLOSE: return "scr-close";
    case A_SCR_NEXT: return "scr-next";
    case A_DIV_SWAP: return "div-swap";
    case A_DIV_DIR: return "div-dir";
    case A_DIV_CROSS: return "div-cross";
    default: return NULL;
    }
}

static void hits_dump(const Surf *s, const char *file)
{
    const char *dir = getenv("GLASSINE_SHELL_HITS");
    if (!dir || !*dir) return;
    char p[512], t[520];
    snprintf(p, sizeof p, "%s/%s", dir, file);
    snprintf(t, sizeof t, "%s.tmp", p);
    /* FILE: the drawn controls; FILE.tap: the same lines with where each takes taps */
    for (int tap = 0; tap < 2; tap++) {
        if (tap) { strncat(p, ".tap", sizeof p - strlen(p) - 1); snprintf(t, sizeof t, "%s.tmp", p); }
        FILE *f = fopen(t, "w");
        if (!f) return;
        for (int i = 0; i < s->nhit; i++) {
            const Hit *h = &s->hit[i];
            const char *n = act_name(h->act);
            double x = tap ? h->tx : h->x, y = tap ? h->ty : h->y, w = tap ? h->tw : h->w, hh = tap ? h->th : h->h;
            if (n) fprintf(f, "%s %d %lx %.1f %.1f %.1f %.1f\n", n, h->arg, h->win, x, y, w, hh);
            else if (h->act != A_NONE) fprintf(f, "act%d %d %lx %.1f %.1f %.1f %.1f\n", h->act, h->arg, h->win, x, y, w, hh);
        }
        fclose(f);
        rename(t, p);
    }
}

static void surf_render(Surf *s, View v)
{
    if (frozen(s)) return;              /* drawn again when the pill goes (sleep_picture) */
    double t_start = now_ms();
    static cairo_surface_t *meas;
    if (!meas) meas = cairo_image_surface_create(CAIRO_FORMAT_ARGB32, 1, 1);
    cairo_t *cr = cairo_create(meas);
    cairo_scale(cr, S, S);
    Gc g = { cr, 0, T };
    bx0 = by0 = 1e9; bx1 = by1 = -1e9;
    cur_s = s; cur_g = &g;
    v(&g);
    cairo_destroy(cr);
    if (bx1 <= bx0) { surf_hide(s); return; }
    /* the box on whole logical px (a layer surface's place and size are logical), its
     * buffer the device px the compositor puts that box on (each edge rounded) */
    int l0 = (int)floor(bx0), t0 = (int)floor(by0), l1 = (int)ceil(bx1), t1 = (int)ceil(by1);
    if (l0 < 0) l0 = 0;
    if (t0 < 0) t0 = 0;
    if (l1 > LW) l1 = (int)LW;
    if (t1 > LH) t1 = (int)LH;
    if (l1 <= l0 || t1 <= t0) { surf_hide(s); return; }
    int x0 = (int)lround(l0 * S), y0 = (int)lround(t0 * S), x1 = (int)lround(l1 * S), y1 = (int)lround(t1 * S);
    if (be_align > 1) {                 /* (a whole buffer scale: the box on multiples of it) */
        x0 = l0 * be_align; y0 = t0 * be_align; x1 = l1 * be_align; y1 = t1 * be_align;
    }
    int lb[4] = { l0, t0, l1 - l0, t1 - t0 };
    surf_alloc(s, x0, y0, x1 - x0, y1 - y0, lb);

    cr = cairo_create(s->img);
    cairo_set_operator(cr, CAIRO_OPERATOR_CLEAR);
    cairo_paint(cr);
    cairo_set_operator(cr, CAIRO_OPERATOR_OVER);
    cairo_translate(cr, -x0, -y0);
    cairo_scale(cr, S, S);
    g.cr = cr; g.paint = 1;
    s->nhit = 0;
    v(&g);
    cairo_destroy(cr);
    cairo_surface_flush(s->img);
    if (!s->dock) be_surf_shape(s);
    if (press.s == s && press.act != A_QS_SLIDER && !(s == &bar && barl.act == press.act)) {   /* touch feedback: the target inverted (a slider shows its knob, a bar button its plate) */
        uint32_t *p = (uint32_t *)cairo_image_surface_get_data(s->img);
        int stride = cairo_image_surface_get_stride(s->img) / 4;
        int ax = (int)floor(press.x * S) - x0, ay = (int)floor(press.y * S) - y0;
        int bx = (int)ceil((press.x + press.w) * S) - x0, by = (int)ceil((press.y + press.h) * S) - y0;
        for (int y = ay < 0 ? 0 : ay; y < by && y < s->ht; y++)
            for (int x = ax < 0 ? 0 : ax; x < bx && x < s->wd; x++)
                if (p[(size_t)y * stride + x] >> 24) p[(size_t)y * stride + x] ^= 0x00ffffff;
    }
    cairo_surface_mark_dirty(s->img);
    hits_dump(s, surf_name(s));
    double t_drawn = now_ms();
    surf_put(s);
    if (!s->mapped) {
        be_surf_map(s);
        s->mapped = 1;
    }
    LOG("render %dx%d: draw %.1f ms, put %.1f ms, t=%lld", s->wd, s->ht, t_drawn - t_start, now_ms() - t_drawn,
        (long long)now_ms() % 1000000);    /* t: the clock of glassine-epdd-desktop's verbose log */
}

/* ============================================================================
 * desktop state (the backend's window model)
 * ========================================================================== */
/* ---- apps (.desktop) ------------------------------------------------------- */
static App *apps;
static int napps, apps_dirty = 1;
#define NCATS 9

/* the voices' titles, written in GlassineOS/ui (T->qsTitle and so on): for tools/i18n */
static const char *const VOICE_TITLES[] __attribute__((unused)) = {
    N_("Quick settings"), N_("Controls"), N_("The desk"), N_("Bits & bobs"), N_("Overview"), N_("Windows"), N_("The spread"), N_("The big picture"),
    N_("Notifications"), N_("Notices"), N_("The post"), N_("Little notes"),
};

static const char *category(const char *cats)
{
    static const struct { const char *fd, *cat; } map[] = {
        { "Viewer", "Reading" }, { "Literature", "Reading" }, { "Dictionary", "Reading" }, { "Presentation", "Office" },
        { "Office", "Office" }, { "Education", "Education" }, { "Science", "Education" }, { "Game", "Games" },
        { "AudioVideo", "Multimedia" }, { "Audio", "Multimedia" }, { "Video", "Multimedia" },
        { "Graphics", "Office" }, { "Network", "Internet" }, { "WebBrowser", "Internet" },
        { "Settings", "System" }, { "System", "System" }, { "Development", "System" }, { "Utility", "System" },
    };
    for (unsigned i = 0; i < sizeof map / sizeof *map; i++) {
        const char *p = cats;
        size_t l = strlen(map[i].fd);
        while ((p = strstr(p, map[i].fd))) {
            if ((p == cats || p[-1] == ';') && (p[l] == ';' || !p[l])) return map[i].cat;
            p += l;
        }
    }
    return "System";
}

static int hidden_ids(const char *id)
{
    const char *files[3] = { "/usr/share/glassine/grid-hidden", "/etc/glassine/grid-hidden", NULL };
    char home[512];
    snprintf(home, sizeof home, "%s/.config/glassine/grid-hidden", getenv("HOME") ? getenv("HOME") : "");
    files[2] = home;
    for (int i = 0; i < 3; i++) {
        FILE *f = fopen(files[i], "r");
        if (!f) continue;
        char l[256];
        while (fgets(l, sizeof l, f)) {
            l[strcspn(l, "\r\n")] = 0;
            if (l[0] && l[0] != '#' && !strcmp(l, id)) { fclose(f); return 1; }
        }
        fclose(f);
    }
    return 0;
}

static void state_path(char *out, size_t n, const char *kind, const char *file)
{
    const char *h = getenv("HOME") ? getenv("HOME") : "/tmp";
    snprintf(out, n, "%s/%s/glassine-shell", h, kind);
    mkdir(out, 0755);
    size_t l = strlen(out);
    snprintf(out + l, n - l, "/%s", file);
}

/* a desktop file's OnlyShowIn/NotShowIn list ("A;B;") names one of the desktops in
 * $XDG_CURRENT_DESKTOP ("sway", or several separated by ':') */
static int desktop_listed(const char *list)
{
    const char *cur = getenv("XDG_CURRENT_DESKTOP");
    char d[128];
    snprintf(d, sizeof d, "%s", cur && *cur ? cur : "sway");
    for (char *sv = NULL, *t = strtok_r(d, ":", &sv); t; t = strtok_r(NULL, ":", &sv)) {
        size_t n = strlen(t);
        for (const char *q = list; *q; ) {
            size_t m = strcspn(q, ";");
            if (m == n && !strncasecmp(q, t, n)) return 1;
            q += m + (q[m] == ';');
        }
    }
    return 0;
}

static void load_app(const char *dir, const char *fn)
{
    char p[1024];
    snprintf(p, sizeof p, "%s/%s", dir, fn);
    FILE *f = fopen(p, "r");
    if (!f) return;
    App a = { 0 };
    snprintf(a.id, sizeof a.id, "%.*s", (int)(strlen(fn) - 8), fn);
    char l[1024], cats[256] = "";
    int in = 0, nodisp = 0, app = 0, notshown = 0, best[2] = { 0, 0 };
    while (fgets(l, sizeof l, f)) {
        l[strcspn(l, "\r\n")] = 0;
        if (l[0] == '[') { in = !strcmp(l, "[Desktop Entry]"); continue; }
        if (!in) continue;
        char *v = strchr(l, '=');
        if (!v) continue;
        *v++ = 0;
        /* "Name[de]", "Name[de_AT]": the device's language wins, wherever the line stands */
        char *lo = strchr(l, '[');
        int rank = 1;
        if (lo) {
            *lo++ = 0;
            lo[strcspn(lo, "]")] = 0;
            rank = !i18n.lang[0] ? 0 : !strcmp(lo, i18n.full) ? 3 : !strcmp(lo, i18n.lang) ? 2 : 0;
            if (!rank) continue;
        }
        const int k = !strcmp(l, "Name") ? 0 : !strcmp(l, "Comment") ? 1 : -1;
        if (k < 0 ? lo && strcmp(l, "GenericName") : rank < best[k]) continue;
        if (k >= 0) best[k] = rank;
        if (!strcmp(l, "Name")) snprintf(a.name, sizeof a.name, "%s", v);
        else if (!strcmp(l, "Comment")) snprintf(a.comment, sizeof a.comment, "%s", v);
        else if (!strcmp(l, "GenericName") && !best[1] && (lo || !a.comment[0])) snprintf(a.comment, sizeof a.comment, "%s", v);
        else if (!strcmp(l, "Exec")) snprintf(a.exec, sizeof a.exec, "%s", v);
        else if (!strcmp(l, "Icon")) snprintf(a.icon, sizeof a.icon, "%s", v);
        else if (!strcmp(l, "Categories")) snprintf(cats, sizeof cats, "%s", v);
        else if (!strcmp(l, "StartupWMClass")) snprintf(a.wmclass, sizeof a.wmclass, "%s", v);
        else if (!strcmp(l, "Terminal")) a.terminal = !strcmp(v, "true");
        else if (!strcmp(l, "DBusActivatable") || !strcmp(l, "SingleMainWindow")) a.single |= !strcmp(v, "true");
        else if (!strcmp(l, "NoDisplay") || !strcmp(l, "Hidden")) nodisp |= !strcmp(v, "true");
        else if (!strcmp(l, "Type")) app = !strcmp(v, "Application");
        else if (!strcmp(l, "OnlyShowIn")) notshown |= !desktop_listed(v);
        else if (!strcmp(l, "NotShowIn")) notshown |= desktop_listed(v);
    }
    fclose(f);
    if (!app || nodisp || notshown || !a.name[0] || !a.exec[0] || hidden_ids(a.id)) return;
    for (int i = 0; i < napps; i++) if (!strcmp(apps[i].id, a.id)) return;     /* ~/.local first */
    /* the program: the first word, past glassine-app-render's wrapper ("glassine-appenv PROFILE CMD") */
    const char *ex = a.exec;
    const char *sp = strchr(ex, ' ');
    if (sp && sp - ex >= 10 && !strncmp(sp - 10, "glassine-appenv", 10)) {
        const char *q = strchr(sp + 1, ' ');
        if (q) { ex = q + 1; sp = strchr(ex, ' '); }
    }
    snprintf(a.exe, sizeof a.exe, "%.*s", (int)(sp ? sp - ex : (long)strlen(ex)), ex);
    char *sl = strrchr(a.exe, '/');
    if (sl) memmove(a.exe, sl + 1, strlen(sl));
    a.cat = category(cats);
    apps = realloc(apps, (napps + 1) * sizeof *apps);
    apps[napps++] = a;
}

static int app_cmp(const void *a, const void *b) { return strcasecmp(((App *)a)->name, ((App *)b)->name); }

/* the XDG application dirs, most important first: $XDG_DATA_HOME, then each
 * of $XDG_DATA_DIRS (flatpak's exports are there: , Chromium and
 * NewsFlash were missing from the drawer) */
#define MAXAPPDIRS 12
static int app_dirs(char dirs[MAXAPPDIRS][512])
{
    int n = 0;
    const char *home = getenv("HOME") ? getenv("HOME") : "";
    const char *dh = getenv("XDG_DATA_HOME");
    if (dh && *dh) snprintf(dirs[n++], 512, "%s/applications", dh);
    else snprintf(dirs[n++], 512, "%s/.local/share/applications", home);
    const char *dd = getenv("XDG_DATA_DIRS");
    if (!dd || !*dd) dd = "/usr/local/share:/usr/share";
    while (*dd && n < MAXAPPDIRS) {
        const char *e = strchr(dd, ':');
        int len = e ? (int)(e - dd) : (int)strlen(dd);
        if (len > 0) snprintf(dirs[n++], 512, "%.*s/applications", len, dd);
        dd += len + (e ? 1 : 0);
    }
    return n;
}

/* the dirs' mtimes: an install or removal changes one, the list is re-read
 * (favourites are Home's: ~/.config/glassine/home.conf, GlassineOS/home) */
static long long apps_sig(char dirs[MAXAPPDIRS][512], int n)
{
    long long sig = 0;
    struct stat st;
    for (int d = 0; d < n; d++)
        if (!stat(dirs[d], &st)) sig = sig * 31 + (long long)st.st_mtim.tv_sec * 1000000000LL + st.st_mtim.tv_nsec;
    return sig;
}

static void load_apps(void)
{
    static long long sig;
    static time_t checked;
    char dirs[MAXAPPDIRS][512];
    int ndirs = app_dirs(dirs);
    if (!apps_dirty && time(NULL) != checked) {     /* at most one stat round a second */
        checked = time(NULL);
        if (apps_sig(dirs, ndirs) != sig) apps_dirty = 1;
    }
    if (!apps_dirty) return;
    apps_dirty = 0;
    sig = apps_sig(dirs, ndirs);
    free(apps); apps = NULL; napps = 0;
    for (int d = 0; d < ndirs; d++) {
        DIR *dd = opendir(dirs[d]);
        if (!dd) continue;
        struct dirent *e;
        while ((e = readdir(dd)))
            if (strlen(e->d_name) > 8 && !strcmp(e->d_name + strlen(e->d_name) - 8, ".desktop")) load_app(dirs[d], e->d_name);
        closedir(dd);
    }
    qsort(apps, napps, sizeof *apps, app_cmp);
    LOG("%d apps", napps);
}

/* the app of a window: its app_id or class/instance (XWayland) against StartupWMClass,
 * the desktop id (or its last dotted part), the executable (as glassineui.Apps) */
App *app_match(const char *cls, const char *inst)
{
    const char *keys[2] = { cls, inst };
    App *r = NULL;
    for (int pass = 0; pass < 3 && !r; pass++)
        for (int k = 0; k < 2 && !r; k++) {
            if (!keys[k][0]) continue;
            for (int i = 0; i < napps && !r; i++) {
                const char *id = apps[i].id, *dot = strrchr(id, '.');
                if ((pass == 0 && apps[i].wmclass[0] && !strcasecmp(apps[i].wmclass, keys[k])) ||
                    (pass == 1 && (!strcasecmp(id, keys[k]) || (dot && !strcasecmp(dot + 1, keys[k])))) ||
                    (pass == 2 && !strcasecmp(apps[i].exe, keys[k])))
                    r = &apps[i];
            }
        }
    return r;
}

App *app_of(WinId w)
{
    load_apps();
    return be_app_of(w);
}

/* ---- windows ---------------------------------------------------------------- */
Client cl[MAXCL];
int ncl;
long ndesk = 1, curdesk;
WinId active;
int warea[4];

static Client *client(WinId w)
{
    for (int i = 0; i < ncl; i++) if (cl[i].w == w) return &cl[i];
    return NULL;
}

static void tile_cmd(const char *fmt, ...)
{
    char c[128];
    va_list ap;
    va_start(ap, fmt);
    vsnprintf(c, sizeof c, fmt, ap);
    va_end(ap);
    be_tile(c);
    LOG("tile: %s", c);
}

/* ============================================================================
 * system: processes, settings
 * ========================================================================== */
typedef void (*JobDone)(const char *out);
static struct job { pid_t pid; int fd; char buf[1024]; int len; JobDone done; } jobs[8];

/* run `cmd` with sh; its output goes to done when it exits (NULL: detached) */
static void app_env(void);
static void run(const char *cmd, JobDone done)
{
    LOG("run: %s", cmd);
    app_env();
    if (!done) {
        pid_t p = fork();
        if (p == 0) {
            setsid();
            if (fork() == 0) {
                int fd = open("/dev/null", O_RDWR);
                dup2(fd, 0); dup2(fd, 1);
                for (int i = 3; i < 256; i++) close(i);
                execl("/bin/sh", "sh", "-c", cmd, (char *)NULL);
                _exit(127);
            }
            _exit(0);
        }
        if (p > 0) waitpid(p, NULL, 0);
        return;
    }
    struct job *j = NULL;
    for (int i = 0; i < 8; i++) if (!jobs[i].pid) { j = &jobs[i]; break; }
    if (!j) return;
    int pf[2];
    if (pipe2(pf, O_CLOEXEC)) return;
    pid_t p = fork();
    if (p == 0) {
        dup2(pf[1], 1);
        int fd = open("/dev/null", O_RDWR);
        dup2(fd, 0); dup2(fd, 2);
        execl("/bin/sh", "sh", "-c", cmd, (char *)NULL);
        _exit(127);
    }
    close(pf[1]);
    if (p < 0) { close(pf[0]); return; }
    *j = (struct job){ .pid = p, .fd = pf[0], .done = done };
}

static int read_int(const char *path, int dflt)
{
    FILE *f = fopen(path, "r");
    if (!f) return dflt;
    int v = dflt;
    if (fscanf(f, "%d", &v) != 1) v = dflt;
    fclose(f);
    return v;
}

static void write_int(const char *path, int v)
{
    FILE *f = fopen(path, "w");
    if (!f) { LOG("%s: %s", path, strerror(errno)); return; }
    fprintf(f, "%d\n", v);
    fclose(f);
}

/* key=value files edited in place (/etc/glassine is root's, the files group-writable) */
static void conf_set(const char *path, const char *key, const char *val)
{
    char buf[8192] = "", l[512];
    int found = 0;
    size_t kl = strlen(key), n = 0;
    FILE *f = fopen(path, "r");
    while (f && fgets(l, sizeof l, f)) {
        if (!strncmp(l, key, kl) && l[kl] == '=') { snprintf(l, sizeof l, "%s=%s\n", key, val); found = 1; }
        n += snprintf(buf + n, sizeof buf - n, "%s", l);
        if (n >= sizeof buf) return;
    }
    if (f) fclose(f);
    if (!found) n += snprintf(buf + n, sizeof buf - n, "%s=%s\n", key, val);
    f = fopen(path, "w");
    if (!f) { LOG("%s: %s", path, strerror(errno)); return; }
    fputs(buf, f);
    fclose(f);
}

static int conf_get(const char *path, const char *key, int dflt)
{
    FILE *f = fopen(path, "r");
    if (!f) return dflt;
    char l[512];
    size_t kl = strlen(key);
    int v = dflt;
    while (fgets(l, sizeof l, f)) if (!strncmp(l, key, kl) && l[kl] == '=') v = atoi(l + kl + 1);
    fclose(f);
    return v;
}

#define POWER_CONF "/etc/glassine/power.conf"
#define EINK_CONF "/etc/glassine/eink.conf"
#define EPDD_CAPS "/run/glassine-epdd-desktop.caps"
#define EPDD_CTL "/run/glassine-epdd-desktop.ctl"
#define DISPLAY_CONF "/etc/glassine/display.conf"
/* a managed light never goes below this (%): in the dark the screen must stay
 * readable (glassine-powerd and glassine-settings keep the same floor) */
#define LIGHT_FLOOR 5
#define LIGHT_RUN "/run/glassine-light"      /* glassine-powerd: the managed light's schedule (b=, w= in %) */

static struct {
    int view;
    int wifi, bt, bt_ok, mute, vol, vol_ok, wifi_busy, bt_busy;
    int light, warm, br_max, ct_max;    /* light/warm: 0..100 as shown */
    int lamp, selflit, sound;           /* what the device has: its light (LAMP_*); a screen that needs it; sound */
    int managed, sched[2], off[2];      /* managed light: glassine-powerd's schedule now (%), the user's offsets */
    int rlo, rhi;                       /* e-ink fluidity: glassine-epdd-desktop's mmin/mmax (LV_* indices) */
    int rot_has, rot_auto, rot_lock, rot_cur;   /* rotation: a sensor?, auto?, the locked turn, the turn now (glassine-rotd) */
    int opening; double opening_t;      /* a held toggle: "Opening ... settings" */
    WinId mv;                           /* the overview: the app being moved (0: none) */
    int ov_page;                        /* its page (-1: the current screen's, or the moving app's) */
    int focus;                          /* keyboard: the popup's n-th target has the ring (-1: none) */
    pid_t chg_pid;                      /* a system change runs (shell.change-running): who said so */
    char chg_label[16];                 /* its step count */
    int home_vis, hole;                 /* Home is shown; the empty screen under it (its number, 0: none) */
    /* divider: level 0 the main line, 1/2 the inner line of half 0/1; pos its place as a fraction */
    struct { int x, y, w, h, vert, level; WinId a, b; double pos; } dv[4];   /* the screen's dividers (device px) */
    int ndv, dv_n, dv_o;                /* how many; the screen's windows; its main split side by side */
    /* dragging */
    int drag, dr_vert, dr_pos, dr_a0, dr_alen, dr_c0, dr_clen;
    /* bar */
    int batt, charging, wifi_lvl;
    int devmode;                        /* developer access listens (specs/031) */
    char clock[12];
    int pwr_into;                       /* Power › Restart into: what the loader starts once (INTO_* bits) */
    int rs_kind;                        /* what Restart would be: 1 soft, 0 cold, -1 not known (no restart step) */
    char rs_why[32];                    /* a cold one's reason word (GlassineOS/boot restart --check) */
} st = { .opening = -1, .ov_page = -1, .focus = -1, .rs_kind = -1 };
enum { V_IDLE, V_QS, V_WS, V_NOTIF, V_DIV, V_PWR };

#define EPDD_CTL "/run/glassine-epdd-desktop.ctl"

/* the device's light, by what the kernel offers (spec 026): a warm and a cool bank, a
 * brightness and a colour control, or one ordinary backlight (its folder: lamp_dir) */
enum { LAMP_NONE, LAMP_BANKS, LAMP_BRCT, LAMP_ONE };
static char lamp_dir[256];

static const char *sysfs(void)          /* (GLASSINE_SYSFS: the tests' stand-in) */
{
    const char *d = getenv("GLASSINE_SYSFS");
    return d && *d ? d : "/sys";
}
static const char *lamp_path(const char *dev, const char *file)
{
    static char p[2][512];
    static int k;
    k = !k;
    snprintf(p[k], sizeof p[k], "%s/class/backlight/%s/%s", sysfs(), dev, file);
    return p[k];
}
/* the first line of a small file, "" without it */
static void read_word(const char *path, char *out, size_t n)
{
    FILE *f = fopen(path, "r");
    *out = 0;
    if (!f) return;
    if (fgets(out, n, f)) out[strcspn(out, "\r\n")] = 0;
    fclose(f);
}

static void lamp_find(void)
{
    lamp_dir[0] = 0;
    if (!access(lamp_path("frontlight-a", "brightness"), F_OK)) { st.lamp = LAMP_BANKS; return; }
    if (!access(lamp_path("onyx_bl_br", "brightness"), F_OK)) { st.lamp = LAMP_BRCT; return; }
    char d[300], t[32];
    snprintf(d, sizeof d, "%s/class/backlight", sysfs());
    DIR *dir = opendir(d);
    int best = 0;
    for (struct dirent *e; dir && (e = readdir(dir));) {
        if (e->d_name[0] == '.' || read_int(lamp_path(e->d_name, "max_brightness"), 0) < 1) continue;
        read_word(lamp_path(e->d_name, "type"), t, sizeof t);
        int rank = !strcmp(t, "firmware") ? 3 : !strcmp(t, "platform") ? 2 : 1;
        /* (of two alike the first by name: a folder's order is no order) */
        if (rank < best || (rank == best && strcmp(e->d_name, lamp_dir) > 0)) continue;
        best = rank;
        snprintf(lamp_dir, sizeof lamp_dir, "%s", e->d_name);
    }
    if (dir) closedir(dir);
    st.lamp = best ? LAMP_ONE : LAMP_NONE;
}
static int lamp_warm(void) { return st.lamp == LAMP_BANKS || st.lamp == LAMP_BRCT; }

/* one backlight: 0..28 as saved <-> its own steps. Linux calls a scale the eye sees as even
 * "non-linear"; any other gets the banks' curve */
static int lamp_even(void)
{
    char t[32];
    read_word(lamp_path(lamp_dir, "scale"), t, sizeof t);
    return !strcmp(t, "non-linear");
}
static int lamp_raw(int br, int max)
{
    if (br <= 0) return 0;
    if (br >= 28) return max;
    int v = (int)lround(lamp_even() ? max * br / 28.0 : max * (br / 28.0) * (br / 28.0));
    return v < 1 ? 1 : v;
}
static int lamp_br(void)
{
    double max = read_int(lamp_path(lamp_dir, "max_brightness"), 1), v = read_int(lamp_path(lamp_dir, "brightness"), 0) / max;
    return (int)lround(28 * (lamp_even() ? v : sqrt(v)));
}

static void light_hw(int br, int ct)
{
    if (st.lamp == LAMP_BANKS) {
        if (ct < 0) ct = 0;
        if (ct > 24) ct = 24;
        int total = br <= 0 ? 0 : br >= 28 ? 255 : 1 + 254 * br * br / (28 * 28);
        write_int(lamp_path("frontlight-a", "brightness"), total * ct / 24);         /* a: warm */
        write_int(lamp_path("frontlight-b", "brightness"), total * (24 - ct) / 24);  /* b: cool */
    } else if (st.lamp == LAMP_BRCT) {
        write_int(lamp_path("onyx_bl_ct", "brightness"), ct);
        write_int(lamp_path("onyx_bl_br", "brightness"), br);
    } else if (st.lamp == LAMP_ONE) {
        /* the value first: working it out needs lamp_path's buffers too, and C doesn't say
         * which argument of a call comes first (on ARM it wrote to "scale") */
        int v = lamp_raw(br, read_int(lamp_path(lamp_dir, "max_brightness"), 1));
        write_int(lamp_path(lamp_dir, "brightness"), v);
    }
}

/* a screen without paper's own contrast (display.conf kind=drm) can't be read with its light off */
static int display_selflit(void)
{
    const char *c = getenv("GLASSINE_DISPLAY_CONF");
    char l[128];
    int v = 0;
    FILE *f = fopen(c && *c ? c : DISPLAY_CONF, "r");
    while (f && fgets(l, sizeof l, f)) if (!strncmp(l, "kind=", 5)) v = !strncmp(l + 5, "drm", 3);
    if (f) fclose(f);
    return v;
}

static int has_soundcard(void)
{
    char d[300];
    snprintf(d, sizeof d, "%s/class/sound", sysfs());
    DIR *dir = opendir(d);
    int v = 0;
    for (struct dirent *e; dir && !v && (e = readdir(dir));) v = !strncmp(e->d_name, "card", 4);
    if (dir) closedir(dir);
    return v;
}

static void set_light(int br, int ct)
{
    light_hw(br, ct);
    char v[16];
    snprintf(v, sizeof v, "%d", br); conf_set(POWER_CONF, "light_br", v);
    if (!lamp_warm()) return;
    snprintf(v, sizeof v, "%d", ct); conf_set(POWER_CONF, "light_ct", v);
}

/* managed: what is on = the schedule + the offset (as glassine-powerd's light) */
static void light_managed_now(void)
{
    int *dst[2] = { &st.light, &st.warm };
    for (int i = 0; i < 2; i++) {
        int v = st.sched[i] + st.off[i];
        *dst[i] = v < 0 ? 0 : v > 100 ? 100 : v;
        if (i == 0 && *dst[i] < LIGHT_FLOOR) *dst[i] = LIGHT_FLOOR;
    }
}

/* e-ink fluidity ("nonthreatening choices of
 * fluidity": the frames per update a motion run gets), as
 * glassine-settings' E-ink page: four steps, each glassine-epdd-desktop's mmax (the run's
 * paint; mmin=gc16, curve=off, still=range: stills keep the sized choice).
 * Calm: no motion paint at all (every change a GC16) */
static const char *const LV_NAME[7] = { "gc16", "du4", "a2", "a2_8", "a2_6", "a2_4", "a2_2" };
static const struct { const char *name, *ic; int lv; } FLUID[4] = {
    { N_("Fluid"), "power-profile-performance-symbolic", 6 }, { N_("Balanced"), "power-profile-balanced-symbolic", 5 },
    { N_("Clear"), "view-reveal-symbolic", 3 }, { N_("Calm"), "weather-clear-night-symbolic", 0 } };
/* the panel program reads @mmax: its caps file lists it, or lists no global, or there is none (spec 026 FR-016) */
static int fluid_has(void)
{
    FILE *f = fopen(EPDD_CAPS, "r");
    char l[256];
    int globals = 0, has = 0;
    while (f && fgets(l, sizeof l, f)) { globals |= l[0] == '@'; has |= !strncmp(l, "@mmax=", 6); }
    if (f) fclose(f);
    return has || !globals;
}

/* the step a run's fast end shows as (older eink.confs: any A2 step) */
static int fluid_of(int hi) { return hi >= 6 ? 0 : hi >= 4 ? 1 : hi >= 2 ? 2 : 3; }

static void eink_range(int *lo, int *hi)
{
    FILE *f = fopen(EINK_CONF, "r");
    char l[512];
    *lo = 0; *hi = 6;                   /* glassine-epdd-desktop's default: GC16 .. A2/2 (Fluid) */
    while (f && fgets(l, sizeof l, f)) {
        int mx = !strncmp(l, "@mmax=", 6);
        if (!mx && strncmp(l, "@mmin=", 6)) continue;
        size_t n = strcspn(l + 6, " \t\n");
        for (int i = 0; i < 7; i++)
            if (strlen(LV_NAME[i]) == n && !strncmp(l + 6, LV_NAME[i], n)) *(mx ? hi : lo) = i;
    }
    if (f) fclose(f);
    if (*lo > *hi) { int t = *lo; *lo = *hi; *hi = t; }
}

/* one write (glassine-epdd-desktop re-reads eink.conf when it changes). Like glassine-settings'
 * Conf.edit: an exclusive flock from the read to the write (every eink.conf
 * writer takes it), never truncated first (blocks reserved, new bytes over the
 * old, then the length cut), so a reader never sees it empty and a full disk
 * fails before anything changes; an unreadable or empty existing file is left
 * alone (a truncated eink.conf lost its globals). */
static void set_fluid(int k)
{
    const char *k5[5] = { "@motion", "@still", "@curve", "@mmin", "@mmax" },
               *v[5] = { "adaptive", "range", "off", "gc16", LV_NAME[FLUID[k].lv] };
    char old[16384], buf[16384], add[256] = "";
    int found[5] = { 0 };
    size_t n = 0, an = 0;
    ssize_t r, on = 0;
    int fd = open(EINK_CONF, O_RDWR | O_CLOEXEC);
    if (fd < 0) { LOG(EINK_CONF ": %s", strerror(errno)); return; }
    if (flock(fd, LOCK_EX) < 0) { LOG(EINK_CONF ": flock: %s", strerror(errno)); close(fd); return; }
    while ((r = read(fd, old + on, sizeof old - 1 - (size_t)on)) > 0) on += r;
    if (r < 0 || on == 0 || on >= (ssize_t)sizeof old - 1) {
        LOG(EINK_CONF ": %s, not editing it", r < 0 ? strerror(errno) : on ? "too long" : "empty");
        close(fd); return;
    }
    old[on] = 0;
    for (char *l = old, *e; *l; l = e) {
        e = strchr(l, '\n'); e = e ? e + 1 : l + strlen(l);
        char line[512];
        size_t ln = (size_t)(e - l);
        int rep = 0;
        for (int i = 0; i < 5; i++)
            if (!strncmp(l, k5[i], strlen(k5[i])) && l[strlen(k5[i])] == '=') {
                snprintf(line, sizeof line, "%s=%s\n", k5[i], v[i]); found[i] = rep = 1;
            }
        if (n + (rep ? strlen(line) : ln) + 1 >= sizeof buf - sizeof add) { close(fd); return; }
        if (rep) n += (size_t)snprintf(buf + n, sizeof buf - n, "%s", line);
        else { memcpy(buf + n, l, ln); n += ln; }
    }
    for (int i = 0; i < 5; i++) if (!found[i]) an += (size_t)snprintf(add + an, sizeof add - an, "%s=%s\n", k5[i], v[i]);
    /* the "@" lines go before the profiles */
    memmove(buf + an, buf, n); memcpy(buf, add, an); n += an;
    int e = n > (size_t)on ? posix_fallocate(fd, 0, (off_t)n) : 0;
    if (e) { LOG(EINK_CONF ": %s, not changed", strerror(e)); close(fd); return; }
    if (pwrite(fd, buf, n, 0) != (ssize_t)n || ftruncate(fd, (off_t)n) < 0)
        LOG(EINK_CONF ": write: %s", strerror(errno));
    close(fd);
    st.rlo = 0; st.rhi = FLUID[k].lv;
}

static struct { double x, w; } slider_geo[3];     /* the quick-settings sliders as drawn (view_qs) */

int epdd(const char *cmd)
{
    int fd = open(EPDD_CTL, O_WRONLY | O_NONBLOCK);
    if (fd < 0) { LOG(EPDD_CTL ": %s", strerror(errno)); return 0; }
    int ok = write(fd, cmd, strlen(cmd)) == (ssize_t)strlen(cmd);
    if (!ok) LOG(EPDD_CTL ": %s", strerror(errno));
    close(fd);
    return ok;
}

static char bt_path[128];

static int bt_on(void)
{
    if (!bt_path[0]) {
        char rd[300];
        snprintf(rd, sizeof rd, "%s/class/rfkill", sysfs());
        DIR *d = opendir(rd);
        struct dirent *e;
        while (d && (e = readdir(d))) {
            char p[600], nm[64] = "";
            snprintf(p, sizeof p, "%s/%s/name", rd, e->d_name);
            FILE *f = fopen(p, "r");
            if (!f) continue;
            if (fgets(nm, sizeof nm, f)) nm[strcspn(nm, "\n")] = 0;
            fclose(f);
            if (!strcmp(nm, "bt_power") || !strncmp(nm, "hci", 3))
                snprintf(bt_path, sizeof bt_path, "%s/%s/soft", rd, e->d_name);
        }
        if (d) closedir(d);
    }
    st.bt_ok = bt_path[0] != 0;
    return st.bt_ok && read_int(bt_path, 1) == 0;
}

static void render_all(void);
static void render_pop(void);

/* the status answers repaint only what changed (opening quick settings
 * rendered the card three times, each a new round of damage for glassine-epdd-desktop) */
static void wifi_done(const char *o)
{
    int w = strstr(o, "enabled") != NULL, ch = w != st.wifi || st.wifi_busy;
    st.wifi = w;
    st.wifi_busy = 0;
    if (ch) render_pop();
}
static struct { int ask; double asked, until; } vk;     /* a volume key: its answer awaited (2: pressed again since), shown until */
static void volume_show(void);
static void query_vol(void);
static void vol_done(const char *o)
{
    int ok = st.vol_ok, vol = st.vol, mute = st.mute;
    const char *p = strchr(o, '%');
    st.vol_ok = p != NULL;
    if (p) { while (p > o && isdigit((unsigned char)p[-1])) p--; st.vol = atoi(p); }
    st.mute = strstr(o, "Mute: yes") != NULL;
    if (ok != st.vol_ok || vol != st.vol || mute != st.mute) render_pop();
    if (vk.ask) {
        int again = vk.ask == 2;
        vk.ask = 0;
        if (again) { vk.ask = 1; vk.asked = now_ms(); query_vol(); }
        volume_show();
    }
}
static void query_wifi(void) { run("nmcli radio wifi", wifi_done); }
static void query_vol(void) { run("pactl get-sink-volume @DEFAULT_SINK@; pactl get-sink-mute @DEFAULT_SINK@", vol_done); }
static void bt_done(const char *o) { (void)o; st.bt_busy = 0; st.bt = bt_on(); render_pop(); }
static void wifi_set_done(const char *o) { (void)o; query_wifi(); }
/* the "Restart into" targets, as glassine-power-root carries them out: the start menu; the
 * second system, by a request of its own or the menu; recovery, by the loader's request or, on a
 * board with a second system, the boot loader's own. Asked of the board once at start and again as Power opens
 * (a package update may change it); repainted only when the answer changed */
enum { INTO_ANDROID = 1, INTO_RECOVERY = 2, INTO_MENU = 4 };
static void pwr_into_done(const char *o)
{
    int v = 0;
    if (o && strstr(o, "menu")) v |= INTO_MENU | INTO_ANDROID | INTO_RECOVERY;
    if (o && strstr(o, "android")) v |= INTO_ANDROID | INTO_RECOVERY;
    if (o && strstr(o, "recovery")) v |= INTO_RECOVERY;
    if (v == st.pwr_into) return;
    st.pwr_into = v;
    if (st.view == V_PWR) render_pop();
}
static void query_pwr_into(void)
{
    run("for r in menu other:android recovery; do /usr/sbin/glassine-loader-mark can-request $r >/dev/null 2>&1 && echo $r; done", pwr_into_done);
}
/* what Restart would be (GlassineOS/boot spec 013): asked as Power opens, through the
 * root helper (the state is root's); the type=restart record's restart= and
 * restart_reason=; nothing (no restart step, the plain layout) = not known */
static void restart_done(const char *o)
{
    int k = -1;
    char why[32] = "";
    const char *r = o ? strstr(o, "type=restart") : NULL;
    if (r) {
        const char *v = strstr(r, "\trestart=");
        if (v) k = !strncmp(v + 9, "soft", 4) && (v[13] == '\t' || v[13] == '\n' || !v[13]);
        if ((v = strstr(r, "\trestart_reason="))) {
            size_t n = 0;
            for (v += 16; n < sizeof why - 1 && (isalnum((unsigned char)v[n]) || v[n] == '-'); n++) why[n] = v[n];
            why[n] = 0;
        }
    }
    if (k == st.rs_kind && !strcmp(why, st.rs_why)) return;
    st.rs_kind = k;
    snprintf(st.rs_why, sizeof st.rs_why, "%s", why);
    if (st.view == V_PWR) render_pop();
}
static void query_restart(void) { run("doas -n /usr/sbin/glassine-power-root restart-check 2>/dev/null", restart_done); }
static void vol_set_done(const char *o) { (void)o; query_vol(); }

static void tz_follow(void);

static void read_status(void)
{
    if (st.chg_pid && kill(st.chg_pid, 0) < 0 && errno == ESRCH) { st.chg_pid = 0; st.chg_label[0] = 0; }
    /* battery */
    char ps[300];
    snprintf(ps, sizeof ps, "%s/class/power_supply", sysfs());
    DIR *d = opendir(ps);
    struct dirent *e;
    st.batt = -1;
    while (d && (e = readdir(d))) {
        char p[640], t[32] = "";
        snprintf(p, sizeof p, "%s/%s/type", ps, e->d_name);
        FILE *f = fopen(p, "r");
        if (!f) continue;
        if (fgets(t, sizeof t, f)) t[strcspn(t, "\n")] = 0;
        fclose(f);
        if (strcmp(t, "Battery")) continue;
        /* a peripheral's (a gamepad's): not this device's, and its reads ask it over
         * Bluetooth and block until it answers or the kernel gives up (seconds) */
        snprintf(p, sizeof p, "%s/%s/scope", ps, e->d_name);
        f = fopen(p, "r");
        t[0] = 0;
        if (f) { if (fgets(t, sizeof t, f)) t[strcspn(t, "\n")] = 0; fclose(f); }
        if (!strcmp(t, "Device")) continue;
        snprintf(p, sizeof p, "%s/%s/capacity", ps, e->d_name);
        st.batt = read_int(p, -1);
        snprintf(p, sizeof p, "%s/%s/status", ps, e->d_name);
        f = fopen(p, "r");
        st.charging = 0;
        if (f) { if (fgets(t, sizeof t, f)) st.charging = !strncmp(t, "Charging", 8) || !strncmp(t, "Full", 4); fclose(f); }
        break;
    }
    if (d) closedir(d);
    /* Wi-Fi: link quality of the first wireless interface, -1 = none */
    st.wifi_lvl = -1;
    FILE *f = fopen("/proc/net/wireless", "r");
    char l[256];
    for (int i = 0; f && fgets(l, sizeof l, f); i++) {
        float q;
        char ifn[32];
        if (i < 2 || sscanf(l, " %31[^:]: %*x %f", ifn, &q) != 2) continue;
        char op[64] = "", p[128];
        snprintf(p, sizeof p, "/sys/class/net/%s/operstate", ifn);
        FILE *o = fopen(p, "r");
        if (o) { if (fgets(op, sizeof op, o)) op[strcspn(op, "\n")] = 0; fclose(o); }
        if (strcmp(op, "up")) continue;
        st.wifi_lvl = q >= 50 ? 3 : q >= 35 ? 2 : q >= 20 ? 1 : 0;
        break;
    }
    if (f) fclose(f);
    /* mainline has no /proc/net/wireless: an up wireless interface = full bars */
    if (st.wifi_lvl < 0 && (d = opendir("/sys/class/net"))) {
        while ((e = readdir(d))) {
            char p[300], op[16] = "";
            snprintf(p, sizeof p, "/sys/class/net/%s/phy80211", e->d_name);
            if (access(p, F_OK)) continue;
            snprintf(p, sizeof p, "/sys/class/net/%s/operstate", e->d_name);
            FILE *o = fopen(p, "r");
            if (o) { if (fgets(op, sizeof op, o)) op[strcspn(op, "\n")] = 0; fclose(o); }
            if (!strcmp(op, "up")) { st.wifi_lvl = 3; break; }
        }
        closedir(d);
    }
    st.devmode = !access("/run/glassine/devmode", F_OK);
    tz_follow();
    time_t t = time(NULL);
    struct tm *tm = localtime(&t);
    char c12[512];
    snprintf(c12, sizeof c12, "%s/.config/glassine-shell/clock12", getenv("HOME") ? getenv("HOME") : "");
    if (access(c12, F_OK)) {                    /* 24 h, unless glassine-settings → Date & time says 12 */
        strftime(st.clock, sizeof st.clock, "%H:%M", tm);
    } else {                                    /* "8:11 pm", as the settings page shows it */
        snprintf(st.clock, sizeof st.clock, "%d:%02d %s", (tm->tm_hour + 11) % 12 + 1, tm->tm_min,
                 tm->tm_hour < 12 ? "am" : "pm");
    }
}

/* musl reads /etc/localtime once and keeps it while TZ stays the same string: a
 * time zone set later (a relinked /etc/localtime) reaches the clock only by
 * changing TZ -- ":/etc/localtime" and "/etc/localtime" name the same file.
 * Called with every status read (30 s, and at each minute) */
static void tz_follow(void)
{
    static struct stat seen;
    static int init, fixed, flip;
    struct stat a, l;
    if (!init) fixed = getenv("TZ") != NULL;                /* a TZ from the session: its choice */
    if (fixed) return;
    if (stat("/etc/localtime", &a)) memset(&a, 0, sizeof a);
    if (lstat("/etc/localtime", &l)) memset(&l, 0, sizeof l);
    a.st_ctime ^= l.st_ctime; a.st_mtime ^= l.st_mtime;     /* the link itself changes too */
    if (init && (a.st_ino != seen.st_ino || a.st_dev != seen.st_dev || a.st_mtime != seen.st_mtime || a.st_ctime != seen.st_ctime)) {
        flip = !flip;
        setenv("TZ", flip ? ":/etc/localtime" : "/etc/localtime", 1);
        tzset();
        LOG("time zone changed: re-read /etc/localtime");
    }
    seen = a;
    init = 1;
}

/* the device's language and formats (specs/028-languages) from the session's file: for the
 * shell's own texts, and for what it or D-Bus starts from now on */
static void locale_read(void)
{
    static const char *const K[] = { "LANG", "LC_TIME", "LC_NUMERIC", "LC_MONETARY", "LC_MEASUREMENT", "LC_PAPER" };
    const char *file = getenv("GLASSINE_LOCALE_FILE");
    char l[256], v[64], cmd[600] = "dbus-update-activation-environment";
    FILE *f = fopen(file ? file : "/etc/profile.d/glassine-locale.sh", "r");
    if (!f) return;
    for (size_t i = 1; i < sizeof K / sizeof *K; i++) unsetenv(K[i]);
    while (fgets(l, sizeof l, f))
        for (size_t i = 0; i < sizeof K / sizeof *K; i++) {
            const size_t n = strlen(K[i]);
            if (!strncmp(l, "export ", 7) && !strncmp(l + 7, K[i], n) && l[7 + n] == '=' && sscanf(l + 8 + n, "%63[A-Za-z0-9_.@-]", v) == 1) setenv(K[i], v, 1);
        }
    fclose(f);
    /* (a variable that is gone is set to the language: D-Bus can't be told to forget one) */
    for (size_t i = 0; i < sizeof K / sizeof *K; i++) {
        const char *e = getenv(K[i]), *la = getenv("LANG");
        snprintf(cmd + strlen(cmd), sizeof cmd - strlen(cmd), " %s=%s", K[i], e ? e : la ? la : "C.UTF-8");
    }
    run(cmd, NULL);
    i18n_load();
    LOG("language: %s", i18n.full);
}

/* ---- the size of the interface (spec 012) ----------------------------------------
 * The shell draws at its output's factor (S, be_init) and lays out for the output's
 * logical size. Text: the person's text size (~/.config/glassine/text-size) and the
 * minimums in millimetres, from the output's density (its line in
 * $XDG_RUNTIME_DIR/glassine/output-scale, else as glassine-swayd works it out: the size
 * it reports when plausible, the kept one, the fallback). Both files are watched
 * (size_watch): a change is drawn at once, as is one of the font (spec 022). A new factor starts the shell again
 * (the backend). */
static double size_mm, size_tf = 1;     /* what ui_metrics_voice has now */
static int size_font = -1;              /* the person's font (UI_FONT_*) and is Autograph there */

/* 1: the text size, the millimetres or the font changed */
static int size_metrics(void)
{
    UiOutputScale o;
    double density;
    if (ui_output_scale_find(NULL, be_out_key, &o)) density = o.density;
    else {
        int src;
        density = ui_density(be_mode_w, be_mode_h, be_mm_w, be_mm_h, ui_output_density_read(NULL, be_out_key), &src);
    }
    double mm = ui_mm_per_px(S, density), tf = ui_text_size_read(NULL) / 100.0;
    int changed = fabs(mm - size_mm) > 1e-9 || fabs(tf - size_tf) > 1e-9;
    size_mm = mm; size_tf = tf;
    ui_metrics_voice(T, mm, tf);
    int font = ui_font_get() == UI_FONT_AUTOGRAPH && ui_font_installed();
    if (font != size_font) {
        if (size_font >= 0 || font) LOG("font: %s", font ? "Autograph" : "the theme's own");
        changed |= size_font >= 0;
        size_font = font;
    }
    if (changed) {
        LOG("size: factor %.4f, %.4f mm per design px, text %.0f %%", S, mm, tf * 100);
        /* the text minimums (FR-022, FR-024b): what the smallest styles and the rows come to */
        double bpx, rpx;
        ui_metrics_get(NULL, NULL, &bpx, &rpx);
        LOG("size: text mm: 11 px %.2f, 13 px %.2f, body %.0f px %.2f, rows %.0f px %.2f", ui_grown_px(11) * mm,
             ui_grown_px(13) * mm, bpx, ui_grown_px(bpx) * mm, rpx, ui_grown_px(rpx) * mm);
    }
    return changed;
}

/* inotify on the config directory (text-size, font, output-density) and the runtime one
 * (output-scale); made when missing (the files are replaced by rename) */
static int size_ino = -1;
static void size_watch(void)
{
    char p[512];
    size_ino = inotify_init1(IN_NONBLOCK | IN_CLOEXEC);
    if (size_ino < 0) return;
    for (int k = 0; k < 2; k++) {
        if (!(k ? ui_output_scale_file(p, sizeof p) : ui_text_size_file(p, sizeof p))) continue;
        char *sl = strrchr(p, '/');
        if (!sl) continue;
        *sl = 0;
        char *up = strrchr(p, '/');
        if (up && up != p) { *up = 0; mkdir(p, 0700); *up = '/'; }
        mkdir(p, 0700);
        if (inotify_add_watch(size_ino, p, IN_MOVED_TO | IN_CLOSE_WRITE | IN_CREATE | IN_DELETE) < 0) LOG("size: %s not watched", p);
    }
}

/* 1: drawn text changes (draw again) */
static int size_event(void)
{
    char b[4096];
    int hit = 0;
    ssize_t l;
    while ((l = read(size_ino, b, sizeof b)) > 0)
        for (char *q = b; q < b + l;) {
            struct inotify_event *ie = (struct inotify_event *)q;
            if (ie->len && (!strcmp(ie->name, "text-size") || !strcmp(ie->name, "font") || !strcmp(ie->name, "output-scale") || !strcmp(ie->name, "output-density")))
                hit = 1;
            q += sizeof *ie + ie->len;
        }
    return hit && size_metrics();
}

/* the text scale of whole-scale-only apps (GTK 3; spec 012 FR-032) for what the shell
 * starts: the main output's remainder (its factor over the nearest whole scale; the
 * main output's line is output-scale's first), read at each start, so an app started
 * after a new interface size takes it. None (a whole factor): GDK_DPI_SCALE unset, as
 * the session has it then. (The shell's own process: the variable is for its children) */
static void app_env(void)
{
    UiOutputScale v[1];
    char b[16];
    if (ui_output_scale_read(NULL, v, 1) < 1) return;   /* no session factor: what the session started with */
    if (sz_text_scale(v[0].factor, b, sizeof b)) setenv("GDK_DPI_SCALE", b, 1);
    else unsetenv("GDK_DPI_SCALE");
}

/* ---- theme ------------------------------------------------------------------- */
static void theme_publish(void)
{
    be_theme_publish(T->name);
}

static void theme_set(const char *name, int save)
{
    T = ui_voice_find(name);
    size_metrics();                     /* (the minimums and text growth are the voice's) */
    if (save) {
        char p[512];
        state_path(p, sizeof p, ".config", "theme");
        FILE *f = fopen(p, "w");
        if (f) { fprintf(f, "%s\n", T->name); fclose(f); }
    }
    theme_publish();
    LOG("theme %s", T->name);
    /* the desktop follows: GTK3/GTK4 styles, UI font (glassine-theme-apply) */
    char cmd[128];
    snprintf(cmd, sizeof cmd, "/usr/bin/glassine-theme-apply %s", T->name);
    run(cmd, NULL);
}

/* ============================================================================
 * views (design px, screen coordinates)
 * ========================================================================== */
/* the overview's icon (Material's filter_N): two
 * overlapping sheets, num (may be "") printed on the front one */
#define GLASSINE_ICON_SHEETS "glassine:sheets"
static void sheets_icon(Gc *g, double cx, double cy, double px, const char *num, col c)
{
    cairo_t *cr = g->cr;
    double u = px / 24, x0 = cx - 12 * u, y0 = cy - 12 * u;
    cairo_save(cr);
    cairo_set_source_rgb(cr, ((c >> 16) & 255) / 255.0, ((c >> 8) & 255) / 255.0, (c & 255) / 255.0);
    cairo_set_line_width(cr, 2 * u);
    cairo_set_line_join(cr, CAIRO_LINE_JOIN_MITER);
    cairo_rectangle(cr, x0 + 8 * u, y0 + 3 * u, 13 * u, 13 * u);   /* the front sheet */
    cairo_move_to(cr, x0 + 4 * u, y0 + 7 * u);                      /* the back one, under it */
    cairo_line_to(cr, x0 + 4 * u, y0 + 20 * u);
    cairo_line_to(cr, x0 + 17 * u, y0 + 20 * u);
    cairo_stroke(cr);
    cairo_restore(cr);
    if (num && *num) {
        TFont nf = { "IBM Plex Mono", 600, 0, (float)((strlen(num) > 1 ? 8.5 : 10) * u) };
        double th;
        ui_text_w(g, &nf, num, &th);
        ui_text(g, &nf, num, x0 + 14.5 * u, y0 + 9.5 * u - th / 2, 1, 0, c, NULL);
    }
}

#define WS_MAX_APPS 4                   /* glassine-swayd's APPS_PER_WS */

/* ---- a screen's windows (spec 001): its groups from the tree (Layout) as
 * rectangles in fractions of the screen, every split even: what the bar's
 * reading order, the overview's slots and the move's arrows go by (not the
 * lines' positions) ---- */
typedef struct { const Client *c; WinId w; int gi; double x, y, wd, ht; } Rc;
#define MAXRC (4 * 4 + 1)               /* lay_rects: 4 groups of 4 (lay_read) and the full one */

static int lay_n(const Layout *L)
{
    int n = 0;
    for (int g = 0; g < L->ng; g++) n += L->gn[g];
    return n;
}

/* screen d's layout, windows the shell doesn't know left out */
static Layout lay_get(long d)
{
    Layout L = { 0 };
    if (d < 0 || d >= MAXDESK || d >= ndesk) return L;
    const Layout *s = &lay[d];
    L.side = s->side;
    for (int g = 0; g < s->ng; g++) {
        int k = 0;
        for (int j = 0; j < s->gn[g]; j++) if (client(s->w[g][j])) L.w[L.ng][k++] = s->w[g][j];
        if (k) L.gn[L.ng++] = k;
    }
    return L;
}

/* out: MAXRC */
static int lay_rects(const Layout *L, Rc *out)
{
    int n = 0;
    for (int g = 0; g < L->ng; g++)
        for (int p = 0; p < L->gn[g]; p++) {
            double a = (double)g / L->ng, b = 1.0 / L->ng, c = (double)p / L->gn[g], e = 1.0 / L->gn[g];
            Rc *r = &out[n++];
            r->w = L->w[g][p]; r->c = client(r->w); r->gi = g;
            if (L->side) { r->x = a; r->wd = b; r->y = c; r->ht = e; }
            else { r->x = c; r->wd = e; r->y = a; r->ht = b; }
        }
    return n;
}

/* screen d's windows as rectangles (at most MAXRC), in the tree's order or, with
 * reading, by rows top to bottom, then left to right */
static int scr_rects(long d, Rc *out, int reading)
{
    Layout L = lay_get(d);
    int n = lay_rects(&L, out);
    for (int a = 1; reading && a < n; a++)
        for (int b = a; b > 0 && (out[b].y < out[b - 1].y - 1e-6 ||
                                  (fabs(out[b].y - out[b - 1].y) < 1e-6 && out[b].x < out[b - 1].x)); b--) {
            Rc t = out[b]; out[b] = out[b - 1]; out[b - 1] = t;
        }
    return n;
}

/* the screen without window m (FR-018): a split half that loses a window
 * becomes whole again; a half left alone splits the other way */
static Layout lay_without(const Layout *L, WinId m)
{
    Layout o = { .side = L->side };
    for (int g = 0; g < L->ng; g++) {
        int k = 0;
        for (int j = 0; j < L->gn[g]; j++) if (L->w[g][j] != m) o.w[o.ng][k++] = L->w[g][j];
        if (k) o.gn[o.ng++] = k;
    }
    if (o.ng == 1 && o.gn[0] == 2) {
        Layout f = { .side = !o.side, .ng = 2, .gn = { 1, 1 } };
        f.w[0][0] = o.w[0][0]; f.w[1][0] = o.w[0][1];
        return f;
    }
    return o;
}

static int lay_same(const Layout *a, const Layout *b)
{
    if (a->ng != b->ng || (lay_n(a) > 1 && a->side != b->side)) return 0;
    for (int g = 0; g < a->ng; g++) {
        if (a->gn[g] != b->gn[g]) return 0;
        for (int j = 0; j < a->gn[g]; j++) if (a->w[g][j] != b->w[g][j]) return 0;
    }
    return 1;
}

/* the screen's immersive window (FR-012: sway's fullscreen, over the bar and the
 * screen's other windows), NULL: none */
static const Client *scr_full(const Rc *R, int n)
{
    for (int i = 0; i < n; i++) if (R[i].c && R[i].c->maxed) return R[i].c;
    return NULL;
}

static void app_icon(Gc *g, const Client *c, double px, double cx, double cy, col fg)
{
    if (!(c && c->icon[0] && ui_icon(g, c->icon, px, cx, cy, fg)))
        ui_icon(g, "application-x-executable-symbolic", px, cx, cy, fg);
}

/* the bar's small screen: a frame with a thick top edge (1.5 px sides, 5 px top, radius 4) */
static void screen_frame(Gc *g, double x, double y, double w, double h, col c)
{
    if (!g->paint) return;
    cairo_t *cr = g->cr;
    const double r = 4, sw = 1.5, top = 5, ir = r - sw;
    cairo_save(cr);
    cairo_new_path(cr);
    cairo_set_fill_rule(cr, CAIRO_FILL_RULE_EVEN_ODD);
    cairo_arc(cr, x + w - r, y + r, r, -M_PI / 2, 0);
    cairo_arc(cr, x + w - r, y + h - r, r, 0, M_PI / 2);
    cairo_arc(cr, x + r, y + h - r, r, M_PI / 2, M_PI);
    cairo_arc(cr, x + r, y + r, r, M_PI, 3 * M_PI / 2);
    cairo_close_path(cr);
    double ix = x + sw, iy = y + top, iw = w - 2 * sw, ih = h - top - sw;
    cairo_new_sub_path(cr);
    cairo_move_to(cr, ix, iy);
    cairo_line_to(cr, ix + iw, iy);
    cairo_arc(cr, ix + iw - ir, iy + ih - ir, ir, 0, M_PI / 2);
    cairo_arc(cr, ix + ir, iy + ih - ir, ir, M_PI / 2, M_PI);
    cairo_close_path(cr);
    cairo_set_source_rgba(cr, ((c >> 16) & 255) / 255.0, ((c >> 8) & 255) / 255.0, (c & 255) / 255.0, (c >> 24) / 255.0);
    cairo_fill(cr);
    cairo_restore(cr);
}

static const Box *plate(Gc *g, double x, double y, double w, double h, int on, col *fg)
{
    const Box *b = on ? &T->plateOn : &T->plateOff;
    ui_box(g, x, y, w, h, b);
    *fg = on ? T->plateOnFg : T->barFg;
    return b;
}

/* what a bar button with a plate shows now; -1: not one (its press is inverted) */
static int bar_state(int act)
{
    switch (act) {
    case A_BAR_HOME: return st.home_vis != 0;
    case A_BAR_QS: return st.view == V_QS;
    case A_BAR_NOTIF: return st.view == V_NOTIF;
    case A_BAR_WS: return st.view == V_WS;
    case A_BAR_REFRESH: case A_BAR_KBD: case A_BAR_CLOSE: return 0;
    }
    return -1;
}

static const char *wifi_icon(void)
{
    static const char *const L[4] = { "network-wireless-signal-weak-symbolic", "network-wireless-signal-ok-symbolic",
                                      "network-wireless-signal-good-symbolic", "network-wireless-signal-excellent-symbolic" };
    return st.wifi_lvl < 0 ? "network-wireless-offline-symbolic" : L[st.wifi_lvl];
}

/* bar show (FR-061): the bar is over an immersive app, until bar_up_due (ms) */
#define BAR_UP_MS 5000
static int bar_up;
static double bar_up_due;

/* the window the bar's title and close button are for (FR-005), or NULL: raised over
 * an immersive app, that app's window */
static const Client *bar_focused(void)
{
    if (st.home_vis || st.view == V_WS) return NULL;
    WinId im = bar_up ? be_immersive(curdesk) : 0;
    for (int i = 0; im && i < ncl; i++) if (cl[i].w == im) return &cl[i];
    if (!active) return NULL;
    for (int i = 0; i < ncl; i++) if (cl[i].w == active) return cl[i].desk == curdesk ? &cl[i] : NULL;
    return NULL;
}

/* the bar's spacing, and the close one a narrow bar takes (spec 029) */
typedef struct { double m, bw, sw, gap, pair, cpad, spad; } BarGeo;
static const BarGeo BAR_WIDE = { 10, 42, 38, 6, 2, 8, 10 }, BAR_TIGHT = { 4, 36, 34, 3, 0, 4, 6 };
/* what a narrow bar gives up, one more at each level (spec 029): the first four so that the
 * close button and a few letters of the title fit, the rest only for the close button */
enum { BF_ALL, BF_PCT, BF_TIGHT, BF_ICONS, BF_REFRESH, BF_CHG, BF_WIFI, BF_BATT };
static const TFont BAR_CHG_FONT = { "IBM Plex Mono", 500, 0, 12 };
static const TFont BAR_CNT_FONT = { "IBM Plex Mono", 600, 0, 11 };   /* the design: the counter is Plex Mono in every theme */

/* the developer sign's room: with the gaps beside it at least what a tap needs */
static double dev_w(const BarGeo *a) { return fmax(24, ui_min_tap() - 2 * a->gap); }

/* the width the bar needs at level lv without the title and the close button, napps icons
 * on the screen button (fw: its frame) */
static double bar_need(Gc *g, int lv, double fw, int napps)
{
    const BarGeo *a = lv >= BF_TIGHT ? &BAR_TIGHT : &BAR_WIDE;
    double w = 2 * a->m + 2 * a->bw + 2 * a->gap;                  /* Home, quick settings */
    w += 2 * a->spad + fw + (napps ? 8 + napps * 20 + (napps - 1) * 5 : 0) + a->gap;
    if (lv < BF_REFRESH) w += a->sw + a->pair;
    w += a->sw + a->gap;                                           /* the keyboard */
    if (st.batt >= 0 && lv < BF_BATT) {
        char pct[8];
        snprintf(pct, sizeof pct, "%d%%", st.batt);
        w += 26 + a->gap + (lv < BF_PCT ? ui_text_w(g, &T->numFont, pct, NULL) + 5 : 0);
    }
    if (lv < BF_WIFI) w += 24 + a->gap;
    if (st.devmode) w += dev_w(a) + a->gap;
    if (st.chg_label[0])
        w += 9 + 20 + 9 + (lv < BF_CHG ? 6 + ui_text_w(g, &BAR_CHG_FONT, st.chg_label, NULL) : 0) + a->gap;
    double cnt = 0;
    if (nnotes) {
        char c[8];
        snprintf(c, sizeof c, nnotes > 99 ? "99+" : "%d", nnotes);
        cnt = ui_text_w(g, &BAR_CNT_FONT, c, NULL) + 8;
        cnt = 6 + (cnt < 18 ? 18 : cnt);
    }
    return w + 2 * a->cpad + ui_text_w(g, &T->numFont, st.clock, NULL) + cnt + a->gap;
}

static void view_bar(Gc *g)
{
    double H = BH, cy = H / 2;
    bound(0, 0, LW, H + T->barShadowH, 0);
    ui_fill_rect(g, 0, 0, LW, H, T->barBg);
    if (T->barShadowH) ui_fill_rect(g, 0, H, LW, T->barShadowH, T->barShadowC);
    if (T->barDouble) { ui_hline(g, 0, H - 3, LW, 1, T->barBorderC, 0); ui_hline(g, 0, H - 1, LW, 1, T->barBorderC, 0); }
    else if (T->barBorderW) ui_hline(g, 0, H - T->barBorderW, LW, T->barBorderW, T->barBorderC, 0);
    if (T->stitch) {
        ui_hline(g, 6, 5 - .75, LW - 12, 1.5, T->stitchColor, 1);
        ui_hline(g, 6, H - 5 - .75, LW - 12, 1.5, T->stitchColor, 1);
    }
    col fg;
    /* the screen button's number, frame and apps */
    int hole = st.home_vis && st.hole > 0;
    long num = hole ? st.hole : curdesk + 1, total = ndesk > num ? ndesk : num;
    Rc R[MAXRC];
    int n = hole ? 0 : scr_rects(curdesk, R, 1);
    char lab[24];
    snprintf(lab, sizeof lab, "%ld/%ld", num, total);
    TFont nf = ui_font_px(&T->numFont, 13);
    double nh, lw = ui_text_w(g, &nf, lab, &nh), fw = 6 + lw + 6 + 3, FH = 26;
    /* what this width holds: room for the close button is kept whether a window has the
     * focus or not, so the bar does not rearrange with the focus */
    TFont tf = ui_font_px(&T->nameFont, 14);
    double tmin = ui_text_w(g, &tf, "Abc…", NULL);
    int lv = BF_ALL;
    while (lv < BF_REFRESH && bar_need(g, lv, fw, lv < BF_ICONS ? n : 0) + tmin + 10 +
           (lv >= BF_TIGHT ? BAR_TIGHT : BAR_WIDE).bw > LW) lv++;
    while (lv < BF_BATT && bar_need(g, lv, fw, 0) + (lv >= BF_TIGHT ? BAR_TIGHT : BAR_WIDE).bw > LW) lv++;
    const BarGeo *a = lv >= BF_TIGHT ? &BAR_TIGHT : &BAR_WIDE;
    const double bw_ = a->bw, sw = a->sw;

    double x = a->m;
    /* Home (spec 001 FR-001): pressed while Home is shown */
    plate(g, x, cy - 18, bw_, 36, bar_on(A_BAR_HOME, st.home_vis != 0), &fg);
    ui_icon(g, "go-home-symbolic", 24, x + bw_ / 2, cy, fg);
    hit(x, 0, bw_, H, A_BAR_HOME, 0, 0);
    x += bw_ + a->gap;

    double xr = LW - a->m;
    xr -= bw_;
    plate(g, xr, cy - 18, bw_, 36, bar_on(A_BAR_QS, st.view == V_QS), &fg);
    ui_icon(g, "preferences-system-symbolic", 22, xr + bw_ / 2, cy, fg);
    hit(xr, 0, bw_, H, A_BAR_QS, 0, 0);
    if (lv < BF_REFRESH) {              /* (quick settings have Refresh too) */
        xr -= a->gap + sw;
        fg = T->barFg;
        if (bar_on(A_BAR_REFRESH, 0)) plate(g, xr, cy - 18, sw, 36, 1, &fg);
        ui_icon(g, "view-refresh-symbolic", 22, xr + sw / 2, cy, fg);
        hit(xr, 0, sw, H, A_BAR_REFRESH, 0, 0);
        xr -= a->pair + sw;
    } else
        xr -= a->gap + sw;
    fg = T->barFg;
    if (bar_on(A_BAR_KBD, 0)) plate(g, xr, cy - 18, sw, 36, 1, &fg);
    ui_icon(g, "input-keyboard-symbolic", 22, xr + sw / 2, cy, fg);
    hit(xr, 0, sw, H, A_BAR_KBD, 0, 0);
    xr -= a->gap;
    if (st.batt >= 0 && lv < BF_BATT) {
        if (lv < BF_PCT) {
            char pct[8];
            snprintf(pct, sizeof pct, "%d%%", st.batt);
            double th, tw = ui_text_w(g, &T->numFont, pct, &th);
            xr -= tw;
            ui_text(g, &T->numFont, pct, xr, cy - th / 2, 0, 0, T->barFg, NULL);
            xr -= 5;
        }
        xr -= 26;
        if (g->paint) {
            ui_stroke_rrect(g, xr, cy - 6, 24, 12, 2, 1.5, T->barFg, 0);
            ui_fill_rect(g, xr + 3, cy - 3, 18 * st.batt / 100.0, 6, T->barFg);
            ui_fill_rect(g, xr + 24, cy - 2.5, 2, 5, T->barFg);
            if (st.charging) {          /* a bolt over the cell, cut out of the fill */
                cairo_t *cr = g->cr;
                cairo_move_to(cr, xr + 13, cy - 7); cairo_line_to(cr, xr + 8, cy + 1); cairo_line_to(cr, xr + 12, cy + 1);
                cairo_line_to(cr, xr + 11, cy + 7); cairo_line_to(cr, xr + 16, cy - 1); cairo_line_to(cr, xr + 12, cy - 1);
                cairo_close_path(cr);
                cairo_set_source_rgb(cr, ((T->barBg >> 16) & 255) / 255.0, ((T->barBg >> 8) & 255) / 255.0, (T->barBg & 255) / 255.0);
                cairo_set_line_width(cr, 1.5);
                cairo_stroke_preserve(cr);
                cairo_set_source_rgb(cr, ((T->barFg >> 16) & 255) / 255.0, ((T->barFg >> 8) & 255) / 255.0, (T->barFg & 255) / 255.0);
                cairo_fill(cr);
            }
        }
        xr -= a->gap;
    }
    if (lv < BF_WIFI) {
        xr -= 24;
        ui_icon(g, wifi_icon(), 20, xr + 12, cy, T->barFg);
        xr -= a->gap;
    }
    /* another computer can log in (specs/031): at every width */
    if (st.devmode) {
        double w = dev_w(a);
        xr -= w;
        ui_icon(g, "utilities-terminal-symbolic", 20, xr + w / 2, cy, T->barFg);
        hit(xr, 0, w, H, A_BAR_DEV, 0, 0);
        xr -= a->gap;
    }
    /* a system change runs (shell.change-running): its step count, in a dashed
     * outline; the tap opens Packages */
    if (st.chg_label[0]) {
        TFont cf = BAR_CHG_FONT;
        double ch, cw = ui_text_w(g, &cf, st.chg_label, &ch), w = 9 + 20 + (lv < BF_CHG ? 6 + cw : 0) + 9;
        xr -= w;
        ui_stroke_rrect(g, xr + .75, cy - 18 + .75, w - 1.5, 34.5, T->plateOff.r[0], 1.5, T->barFg, 1);
        ui_icon(g, "package-x-generic-symbolic", 20, xr + 9 + 10, cy, T->barFg);
        if (lv < BF_CHG) ui_text(g, &cf, st.chg_label, xr + 9 + 20 + 6, cy - ch / 2, 0, 0, T->barFg, NULL);
        hit(xr, 0, w, H, A_BAR_CHG, 0, 0);
        xr -= a->gap;
    }
    /* the clock + the notification counter: a plate, the notices open from it */
    double th, tw = ui_text_w(g, &T->numFont, st.clock, &th);
    char cnt[8] = "";
    TFont bf = BAR_CNT_FONT;
    double bw = 0, bh;
    if (nnotes) {
        snprintf(cnt, sizeof cnt, nnotes > 99 ? "99+" : "%d", nnotes);
        bw = ui_text_w(g, &bf, cnt, &bh) + 8;
        if (bw < 18) bw = 18;
    }
    double nw = a->cpad + tw + (nnotes ? 6 + bw : 0) + a->cpad;
    xr -= nw;
    const int non = bar_on(A_BAR_NOTIF, st.view == V_NOTIF);
    plate(g, xr, cy - 18, nw, 36, non, &fg);
    ui_text(g, &T->numFont, st.clock, xr + a->cpad, cy - th / 2, 0, 0, fg, NULL);
    if (nnotes) {
        /* inverted pill: the plate's ink, cut out in the bar's (or the on plate's) ground */
        col cut = non ? (T->plateOn.bg ? T->plateOn.bg : T->screenBg) : T->barBg;
        double px = xr + a->cpad + tw + 6;
        ui_rrect(g, px, cy - 9, bw, 18, 9, fg);
        ui_text(g, &bf, cnt, px + bw / 2, cy - bh / 2, 1, 0, cut, NULL);
    }
    hit(xr, 0, nw, H, A_BAR_NOTIF, 0, 0);
    xr -= a->gap;

    /* the screen button (FR-002..004), left after Home and as wide as it shows: "n/N"
     * in a small screen frame with a thick top edge, then its apps' icons in reading
     * order; with an empty screen under Home its number only. It names the screen, not
     * the focused window, and opens Overview (pressed while it is open). */
    double room = xr - x;
    if (room > 40) {
        /* the icons that fit beside the close button, and a few letters of the title
         * where both can be had */
        double base = room - 2 * a->spad - fw - 8 + 5 - a->gap - bw_;
        int fit = (int)((base - tmin - 10) / 25);
        if (lv < BF_ICONS && fit < n) fit = n;  /* (as measured: they all fit) */
        if (fit < 0) fit = 0;
        if (n > fit) n = fit;
        double pw = a->spad + fw + (n ? 8 + n * 20 + (n - 1) * 5 : 0) + a->spad;
        plate(g, x, cy - 18, pw, 36, bar_on(A_BAR_WS, st.view == V_WS), &fg);
        double sx = x + a->spad;
        screen_frame(g, sx, cy - FH / 2, fw, FH, fg);
        ui_text(g, &nf, lab, sx + fw / 2, cy - FH / 2 + 5 + (FH - 5 - 1.5 - nh) / 2, 1, 0, fg, NULL);
        sx += fw + 8;
        for (int i = 0; i < n; i++) {
            app_icon(g, R[i].c, 20, sx + 10, cy, fg);
            sx += 25;
        }
        hit(x, 0, pw, H, A_BAR_OV, 0, 0);
        x += pw + a->gap;
    }

    /* the focused window's title and its close button (FR-005): not with Home shown,
     * Overview open, or no focused window on this screen */
    const Client *fc = bar_focused();
    if (fc && xr - x >= bw_) {
        double cxr = xr - bw_;          /* the close button, right of the title, its own plate */
        plate(g, cxr, cy - 18, bw_, 36, bar_on(A_BAR_CLOSE, 0), &fg);
        ui_icon(g, "window-close-symbolic", 22, cxr + bw_ / 2, cy, fg);
        hit(cxr, 0, bw_, H, A_BAR_CLOSE, 0, fc->w);
        double tw = cxr - 10 - x;       /* 10 px clear of the close button */
        char t[160];
        be_title(fc->w, t, sizeof t);
        if (!t[0]) snprintf(t, sizeof t, "%s", fc->name);
        double th;
        ui_text_w(g, &tf, "Abcdef", &th);
        if (t[0] && tw >= tmin)
            ui_text(g, &tf, t, x + 4, cy - th / 2, 0, tw - 4, T->barFg, NULL);
    }
}

/* a label in the theme's label style */
static double lbl(Gc *g, const char *s, double x, double y, int align, col c, double *h)
{
    return ui_text(g, &T->lbl, s, x, y, align, 0, c, h);
}

/* an icon button (bw x bh) centred in a cw-wide cell, its label below */
static double cell(Gc *g, double x, double y, double cw, double bw, double bh, double gap, const Box *b, col fg,
                   const char *ic, double ipx, const char *label, int act, int arg, WinId win)
{
    double bx = x + (cw - bw) / 2;
    ui_box(g, bx, y, bw, bh, b);
    if (ic && !strcmp(ic, GLASSINE_ICON_SHEETS)) sheets_icon(g, bx + bw / 2, y + bh / 2, ipx, "", fg);
    else if (ic) ui_icon(g, ic, ipx, bx + bw / 2, y + bh / 2, fg);
    double lh;
    ui_text_w(g, &T->lbl, label, &lh);
    lbl(g, label, x + cw / 2, y + bh + gap, 1, act ? T->ink : T->sub, NULL);
    if (act) hit(x, y, cw, bh + gap + lh, act, arg, win);
    return bh + gap + lh;
}

/* the theme's ornaments (spec 022): which drawing a popup gets, its own each time */
enum { ORN_QS, ORN_PWR, ORN_OV, ORN_NOTIF };

/* a small sticker centred on cy, its left edge at x, where it ends before xr; -> its room with the
 * gap before it (0: the theme has none, or no room) */
static double sticker(Gc *g, unsigned pick, double x, double cy, double xr)
{
    const double GAP = 14;
    double w, h;
    if (!ui_decoration_size(T, UI_ACCENT_SMALL, pick, &w, &h) || x + GAP + w > xr) return 0;
    ui_decoration(g, UI_ACCENT_SMALL, pick, x + GAP, cy - h / 2);
    return GAP + w;
}

static void card_frame(Gc *g, double x, double y, double w, double h, unsigned pick)
{
    bound(x, y, w, h, 10);
    ui_box(g, x, y, w, h, &T->card);
    ui_underlay(g, UI_UNDERLAY_CORNER, pick, x, y, w, h, T->card.r[2]);
    if (T->emboss) ui_stroke_rrect(g, x + 6, y + 6, w - 12, h - 12, 2, 1, IL_RULE, 0);
}

/* ---- quick settings ---------------------------------------------------------- */
/* the Power popup: A_P_ACT's arg indexes these */
static const struct { const char *what, *name, *sub, *ic; } PWR[8] = {
    { "sleep", N_("Sleep"), N_("Keeps the page on screen, wakes in a second"), "weather-clear-night-symbolic" },
    { "hibernate", N_("Hibernate"), N_("Off without closing apps, the power key resumes"), "media-playback-pause-symbolic" },
    { "reboot", N_("Restart"), NULL, "system-reboot-symbolic" },     /* sub: soft or cold (pwr_restart_sub) */
    { "poweroff", N_("Power off"), N_("The last page stays on the panel"), "system-shutdown-symbolic" },
    { "android", N_("Android"), N_("This once — the next\nrestart returns here"), "phone-symbolic" },
    { "recovery", N_("TWRP"), N_("Recovery, for updates"), "applications-engineering-symbolic" },
    { "menu", N_("Start menu"), N_("Choose what starts"), "view-list-bullet-symbolic" },
    { "reboot-full", N_("Restart fully"), N_("Starts the hardware and the system again"), "view-refresh-symbolic" },
};
#define PWR_HIB 1                       /* the row shown only where hibernation is set up */
#define PWR_OFF 3                       /* the row drawn in the power-off style */
#define PWR_ROWS 4                      /* the first rows; then "Restart into" */
#define PWR_FULL 7                      /* "Restart fully": a row after Restart */
#define PWR_NROW 5                      /* rows drawn at most */
#define PWR_MENU 6                      /* the target that opens the loader's start menu (st.pwr_into) */
#define DEPLOY_CONF "/etc/glassine/deploy.conf"
/* hibernation is set up here: the tool, and its swap file on userdata
 * (GlassineOS/boot: <USERDATA_MNT>/<USERDATA_PREFIX>/swap/hibernate).
 * The shell runs as the user, who may not be allowed into the swap directory
 * (root only) or the userdata media directory: then the file can't be checked
 * and the row stays; only a file that is known to be missing hides it. */
static int pwr_hib_ok(void)
{
    if (access("/usr/sbin/glassine-hibernate", X_OK)) return 0;
    char mnt[256] = "/run/glassine/userdata", pre[256] = "media/glassine", l[512], p[600];
    FILE *f = fopen(DEPLOY_CONF, "r");
    while (f && fgets(l, sizeof l, f)) {
        l[strcspn(l, "\r\n")] = 0;
        char *v = strchr(l, '=');
        if (*l == '#' || !v) continue;
        *v++ = 0;
        if (*v == '\'' || *v == '"') { v++; if (*v && strchr("'\"", v[strlen(v) - 1])) v[strlen(v) - 1] = 0; }
        if (!strcmp(l, "HIBERNATE_SIZE_MB") && !strcmp(v, "0")) { fclose(f); return 0; }
        if (!strcmp(l, "USERDATA_MNT") && *v) snprintf(mnt, sizeof mnt, "%s", v);
        if (!strcmp(l, "USERDATA_PREFIX") && *v) snprintf(pre, sizeof pre, "%s", v);
    }
    if (f) fclose(f);
    snprintf(p, sizeof p, "%s/%s/swap/hibernate", mnt, pre);
    struct stat sb;
    if (stat(p, &sb) == 0) return S_ISREG(sb.st_mode);
    return errno == EACCES;
}
#define ROT_CONF "/etc/glassine/rotation"    /* auto | lock N (glassine-rotd) */
#define ROT_RUN "/run/glassine-rotation"     /* the turn now */
static const char *const ROT_NAME[4] = { N_("Upright"), N_("Turned right"), N_("Upside down"), N_("Turned left") };
/* an accelerometer the kernel offers (spec 026 FR-013): without one the screen turns only by hand */
static int rot_sensor(void)
{
    char d[256], p[600];
    snprintf(d, sizeof d, "%s/bus/iio/devices", sysfs());
    DIR *dir = opendir(d);
    int found = 0;
    for (struct dirent *e; dir && !found && (e = readdir(dir));) {
        if (strncmp(e->d_name, "iio:device", 10)) continue;
        snprintf(p, sizeof p, "%s/%s/in_accel_x_raw", d, e->d_name);
        found = !access(p, F_OK);
        snprintf(p, sizeof p, "%s/%s/scan_elements/in_accel_x_en", d, e->d_name);
        found |= !access(p, F_OK);
    }
    if (dir) closedir(dir);
    return found;
}
static void rot_read(void)
{
    st.rot_has = rot_sensor();
    char b[32] = "";
    FILE *f = fopen(ROT_CONF, "r");
    if (f) { if (!fgets(b, sizeof b, f)) b[0] = 0; fclose(f); }
    int n = -1;
    st.rot_auto = st.rot_has && strncmp(b, "lock", 4) != 0;
    st.rot_cur = 0;
    if ((f = fopen(ROT_RUN, "r"))) { if (fscanf(f, "%d", &st.rot_cur) != 1) st.rot_cur = 0; fclose(f); }
    if (st.rot_cur % 90 || st.rot_cur < 0 || st.rot_cur > 270) st.rot_cur = 0;
    st.rot_lock = !strncmp(b, "lock", 4) && sscanf(b + 4, "%d", &n) == 1 && n >= 0 && n <= 270 && n % 90 == 0 ? n : st.rot_cur;
}
static void rot_set(const char *v)
{
    char c[96];
    snprintf(c, sizeof c, "doas /usr/sbin/glassine-settings-root rotation %s", v);
    run(c, NULL);
}
/* held toggles open these (0-3: Wi-Fi, Bluetooth, Mute, Refresh; 4: a held
 * front light / warmth label): glassine-settings on its page */
static const struct { const char *opening, *page; } SETTINGS[5] = {
    { N_("Opening network settings…"), "wifi" },
    { N_("Opening Bluetooth settings…"), "bt" },
    { N_("Opening sound settings…"), "sound" },
    { N_("Opening display settings…"), "eink" },
    { N_("Opening light settings…"), "light" },
};
#define HOLD_MS 550
#define OPENING_ALL 6                   /* the settings button: glassine-settings itself */
static void raise_settings(void);        /* glassine-settings forward (below held) */

/* the Rotation row: Auto + the four turns, each a device held
 * upright with a T where the top of the screen will be; paint 0: height only */
static double qs_rotation(Gc *g, double x0, double y, double CW, double rowh)
{
    char v[96];
    int cur = st.rot_auto ? st.rot_cur : st.rot_lock;
    if (!st.rot_has) snprintf(v, sizeof v, "%s", tr(ROT_NAME[cur / 90]));
    else snprintf(v, sizeof v, "%s · %s", st.rot_auto ? _("Auto") : _("Locked"), tr(ROT_NAME[cur / 90]));
    lbl(g, _("Rotation"), x0, y, 0, T->lblC, NULL);
    ui_text(g, &T->numFont, v, x0 + CW, y, 2, 0, T->ink, NULL);
    y += rowh + 8;
    const int na = st.rot_has;           /* the Auto tile */
    const double GAP = 8, RH = 64, bw = (CW - (3 + na) * GAP) / (4 + na);
    TFont af = ui_font_px(&T->dateFont, 12);
    double ah;
    ui_text_w(g, &af, "Auto", &ah);
    /* toggle fills and shadows on the button's corners */
    Box ton = T->togOn, toff = T->tog;
    memcpy(ton.r, T->btn.r, sizeof ton.r);
    memcpy(toff.r, T->btn.r, sizeof toff.r);
    if (na) {   /* Auto */
        const Box *b = st.rot_auto ? &ton : &toff;
        col fg = st.rot_auto ? T->togOnFg : T->ink;
        ui_box(g, x0, y, bw, RH, b);
        double top = y + (RH - 24 - 4 - ah) / 2;
        ui_icon(g, "rotation-allowed-symbolic", 24, x0 + bw / 2, top + 12, fg);
        ui_text(g, &af, _("Auto"), x0 + bw / 2, top + 24 + 4, 1, bw, fg, NULL);
        hit(x0, y, bw, RH, A_QS_ROT, 4, 0);
    }
    for (int k = 0; k < 4; k++) {
        double bx = x0 + (k + na) * (bw + GAP);
        int sel = !st.rot_auto && st.rot_lock == k * 90;
        col fg = sel ? T->togOnFg : T->ink;
        ui_box(g, bx, y, bw, RH, sel ? &ton : &toff);
        if (st.rot_auto && st.rot_cur == k * 90) {   /* what the sensor turned it to */
            /* concentric with the tile's corners (its radius less the inset) */
            double m = (bw < RH ? bw : RH) / 2, r = toff.r[0] == HALF || toff.r[0] > m ? m : toff.r[0];
            ui_stroke_rrect(g, bx + 5, y + 5, bw - 10, RH - 10, r > 5 ? r - 5 : 0, 1.5, T->ink, 1);
        }
        /* the device: 24 x 33, its button below; the T points to the screen's top */
        double gx = bx + bw / 2, gy = y + RH / 2 - 2.5;
        ui_stroke_rrect(g, gx - 12, gy - 16.5, 24, 33, 4, 1.5, fg, 0);
        ui_rrect(g, gx - 4.5, gy + 16.5 - 6, 9, 2.5, 1, fg);
        static const int UX[4] = { 0, 1, 0, -1 }, UY[4] = { -1, 0, 1, 0 };
        double ux = UX[k], uy = UY[k];
        if (uy) {   /* bar horizontal, stem vertical */
            ui_rrect(g, gx - 4.5, gy + uy * 4.5 - 1, 9, 2, 0, fg);
            ui_rrect(g, gx - 1, gy - 4.5, 2, 9, 0, fg);
        } else {
            ui_rrect(g, gx + ux * 4.5 - 1, gy - 4.5, 2, 9, 0, fg);
            ui_rrect(g, gx - 4.5, gy - 1, 9, 2, 0, fg);
        }
        hit(bx, y, bw, RH, A_QS_ROT, k, 0);
    }
    return rowh + 8 + RH;
}

/* e-ink fluidity: four tiles as the rotation's (see FLUID) */
static double qs_fluidity(Gc *g, double x0, double y, double CW, double rowh)
{
    int cur = fluid_of(st.rhi);
    lbl(g, _("E-ink fluidity"), x0, y, 0, T->lblC, NULL);
    ui_text(g, &T->numFont, tr(FLUID[cur].name), x0 + CW, y, 2, 0, T->ink, NULL);
    y += rowh + 8;
    const double GAP = 8, RH = 64, bw = (CW - 3 * GAP) / 4;
    TFont af = ui_font_px(&T->dateFont, 12);
    double ah;
    ui_text_w(g, &af, "Balanced", &ah);
    for (int k = 0; k < 4; k++) {
        double bx = x0 + k * (bw + GAP);
        int sel = k == cur;
        col fg = sel ? T->togOnFg : T->ink;
        ui_box(g, bx, y, bw, RH, sel ? &T->togOn : &T->tog);
        double top = y + (RH - 24 - 4 - ah) / 2;
        ui_icon(g, FLUID[k].ic, 24, bx + bw / 2, top + 12, fg);
        ui_text(g, &af, tr(FLUID[k].name), bx + bw / 2, top + 24 + 4, 1, bw, fg, NULL);
        hit(bx, y, bw, RH, A_QS_FLUID, k, 0);
    }
    return rowh + 8 + RH;
}

static void view_qs(Gc *g)
{
    /* landscape: 860 wide (at most), two columns -- the title, toggles
     * and sliders left; responsiveness, rotation and the session right */
    const int LAND = LW > LH;
    /* (narrower when a large interface size leaves less: the columns share what there is) */
    const double W = LAND ? (LW - 24 < 860 ? LW - 24 : 860) : LW - 24 < 440 ? LW - 24 : 440, X = LW - 12 - W, Y = BH + 12, PX = 26, COLGAP = 32,
                 CW = LAND ? (W - 2 * PX - COLGAP) / 2 : W - 2 * PX;
    double th, dh, y;
    /* heights first (layout), then the card, then the content */
    char date[64];
    time_t t = time(NULL);
    i18n_date(date, sizeof date, _("%A, %-d %B"), localtime(&t));
    ui_text_w(g, &T->headFont, tr(T->qsTitle), &th);
    ui_text_w(g, &T->dateFont, date, &dh);
    if (st.opening == OPENING_ALL) snprintf(date, sizeof date, "%s", _("Opening Settings…"));
    ui_text_w(g, &T->dateFont, date, &dh);
    double hh = (th + 2 + dh > 48 ? th + 2 + dh : 48) + 10 + T->headRuleW, lh, nh;
    ui_text_w(g, &T->lbl, "Ag", &lh);
    ui_text_w(g, &T->numFont, "0", &nh);
    double rowh = lh > nh ? lh : nh;
    TFont hf = ui_font_px(&T->dateFont, 13);
    char hint[96];
    if (st.opening >= 0 && st.opening <= 4) snprintf(hint, sizeof hint, "%s", tr(SETTINGS[st.opening].opening));
    else snprintf(hint, sizeof hint, "%s", _("Hold an icon for its settings"));
    double hinth;
    ui_text_w(g, &hf, hint, &hinth);
    /* only what the device has (spec 026) */
    const int show[3] = { st.lamp != LAMP_NONE, lamp_warm(), st.sound }, nsl = show[0] + show[1] + show[2],
              fluid = !access(EPDD_CTL, F_OK) && fluid_has();
    double h_tog = 62 + 8 + lh, h_sl = nsl ? nsl * (rowh + 2 + 46) + (nsl - 1) * 4 : 0, h_mode = fluid ? rowh + 8 + 64 + 18 : 0,
           h_rot = rowh + 8 + 64;
    double left = hh + 18 + h_tog + 10 + hinth + (nsl ? 18 : 0) + h_sl, right = h_mode + h_rot;
    double H = 20 + (LAND ? (left > right ? left : right) : left + 18 + right) + 22;
    card_frame(g, X, Y, W, H, ORN_QS);

    y = Y + 20;
    double x0 = X + PX;
    /* the title over the date; power and settings buttons right */
    double cy = y + (hh - 10 - T->headRuleW) / 2;
    double tw = ui_text(g, &T->headFont, tr(T->qsTitle), x0, cy - (th + 2 + dh) / 2, 0, CW - 116, T->ink, NULL);
    double sw = ui_text_w(g, &T->dateFont, date, NULL);
    sticker(g, ORN_QS, x0 + (tw > sw ? tw : sw), cy, x0 + CW - 116);
    hit(x0, y, CW / 2, hh, A_QS_TITLE, 0, 0);
    ui_text(g, &T->dateFont, date, x0, cy - (th + 2 + dh) / 2 + th + 2, 0, CW - 116, T->sub, NULL);
    ui_box(g, x0 + CW - 48 - 10 - 48, cy - 24, 48, 48, &T->btn);
    ui_icon(g, "system-shutdown-symbolic", 26, x0 + CW - 48 - 10 - 24, cy, T->ink);
    hit(x0 + CW - 48 - 10 - 52, y, 52, hh, A_QS_PWR, 0, 0);
    ui_box(g, x0 + CW - 48, cy - 24, 48, 48, &T->btn);
    if (!ui_icon(g, "preferences-system", 26, x0 + CW - 24, cy, T->ink)) ui_icon(g, "emblem-system-symbolic", 26, x0 + CW - 24, cy, T->ink);
    hit(x0 + CW - 52, y, 52, hh, A_QS_SETTINGS, 0, 0);
    ui_hline(g, x0, y + hh - T->headRuleW, CW, T->headRuleW, T->headRuleC, T->headRuleDashed);
    y += hh + 18;

    /* toggles */
    const char *ti[4] = { "network-wireless-signal-excellent-symbolic", "bluetooth-symbolic", "audio-volume-muted-symbolic", "view-refresh-symbolic" };
    const char *tl[4] = { st.wifi_busy ? _("Wi-Fi…") : _("Wi-Fi"), st.bt_busy ? "Bluetooth…" : "Bluetooth", _("Mute"), _("Refresh") };
    int on[4] = { st.wifi, st.bt, st.mute, 0 }, ok[4] = { !st.wifi_busy, st.bt_ok && !st.bt_busy, st.vol_ok, 1 };
    const int ht[4] = { 1, st.bt_ok, st.sound, 1 }, nt = 2 + ht[1] + ht[2];
    /* four from edge to edge; fewer each in the middle of its share */
    double sp = nt == 4 ? (CW - 4 * 76) / 3 : CW / nt - 76, tx = nt == 4 ? x0 : x0 + sp / 2;
    for (int i = 0; i < 4; i++) {
        if (!ht[i]) continue;
        cell(g, tx, y, 76, 62, 62, 8, on[i] ? &T->togOn : &T->tog, on[i] ? T->togOnFg : ok[i] ? T->ink : T->sub,
             ti[i], 26, tl[i], ok[i] ? A_QS_TOGGLE : A_NONE, i, 0);
        tx += 76 + sp;
    }
    y += h_tog + 10;
    ui_text(g, &hf, hint, x0 + CW / 2, y, 1, 0, T->sub, NULL);
    y += hinth + (nsl ? 18 : 0);

    /* sliders */
    /* managed light: the schedule's value plus the offset, which the
     * slider sets from its centre (-50..+50) */
    const char *sl[3] = { st.selflit ? _("Brightness") : _("Front light"), _("Warmth"), _("Volume") };
    int sv[3] = { st.light, st.warm, st.vol }, sok[3] = { 1, 1, st.vol_ok };
    for (int i = 0, left_ = nsl; i < 3; i++) {
        if (!show[i]) continue;
        char v[24], lb[80];
        int man = i < 2 && st.managed, o = man ? st.off[i] : 0;
        snprintf(v, sizeof v, "%d", sv[i]);
        snprintf(lb, sizeof lb, "%s%s", sl[i], man ? _(" · managed") : "");
        if (man) snprintf(v, sizeof v, o ? "%d · %s%d" : "%d", sv[i], o > 0 ? "+" : "−", abs(o));
        lbl(g, lb, x0, y, 0, sok[i] ? T->ink : T->sub, NULL);
        ui_text(g, &T->numFont, sok[i] ? v : "–", x0 + CW, y, 2, 0, T->ink, NULL);
        if (i < 2) hit(x0, y - 6, CW, rowh + 6, A_QS_SLABEL, i, 0);     /* hold: the light settings */
        y += rowh + 2;
        double w = CW * (man ? 50 + o : sv[i]) / 100.0;
        Box gr = { .bg = T->grooveBg, .r = { T->grooveR, T->grooveR, T->grooveR, T->grooveR }, .nring = T->ngrooveRing };
        memcpy(gr.ring, T->grooveRing, sizeof T->grooveRing);
        ui_box(g, x0, y + T->grooveTop, CW, T->grooveH, &gr);
        if (man) ui_rrect(g, x0 + CW / 2 - 1, y + 8, 2, 30, 0, T->ink);         /* the schedule mark */
        if (sok[i]) {
            if (man) {
                if (o) ui_rrect(g, x0 + CW * (o < 0 ? 50 + o : 50) / 100.0, y + T->fillTop, CW * abs(o) / 100.0, T->fillH, T->grooveR, T->accent);
            } else
                ui_rrect(g, x0, y + T->fillTop, w, T->fillH, T->grooveR, T->accent);
            Box kn = { .bg = T->knobBg, .bw = T->knobBw, .bc = T->knobBc, .r = { T->knobR, T->knobR, T->knobR, T->knobR } };
            ui_box(g, x0 + w + T->knobML, y + T->knobTop, T->knobW, T->knobH, &kn);
            hit(x0 - 10, y, CW + 20, 46, A_QS_SLIDER, i, 0);
            slider_geo[i].x = x0; slider_geo[i].w = CW;
        }
        y += 46 + (--left_ ? 4 : 0);
    }
    if (LAND) { x0 += CW + COLGAP; y = Y + 20; }
    else y += 18;

    if (fluid) y += qs_fluidity(g, x0, y, CW, rowh) + 18;

    /* rotation */
    y += qs_rotation(g, x0, y, CW, rowh);
}

/* "Closes Firefox, Terminal and 3 more" (the Power popup's Restart) */
static void pwr_closes(char *out, size_t len)
{
    be_read_desktop();
    const char *nm[64];
    int n = 0;
    for (int i = 0; i < ncl && n < 64; i++) {
        App *a = app_of(cl[i].w);
        const char *x = a && a->name[0] ? a->name : cl[i].name;
        int dup = !x[0];
        for (int j = 0; j < n && !dup; j++) dup = !strcmp(nm[j], x);
        if (!dup) nm[n++] = x;
    }
    if (!n) snprintf(out, len, "%s", _("No apps open"));
    else if (n == 1) snprintf(out, len, _("Closes %s"), nm[0]);
    else if (n == 2) snprintf(out, len, _("Closes %s and %s"), nm[0], nm[1]);
    else snprintf(out, len, _("Closes %s, %s and %d more"), nm[0], nm[1], n - 2);
}

/* Restart's second line: a soft restart closes the apps and keeps the device on; a
 * cold one is an ordinary restart, with why in the shell's words (spec 013 FR-007) */
static const char *rs_words(const char *w)
{
    static const struct { const char *w, *s; } R[] = {
        { "off", N_("soft restarts are off") }, { "plain", N_("this system starts only from the hardware") },
        { "bare", N_("this start is a bare one") }, { "first-start", N_("setup is not finished") },
        { "test-role", N_("this is a test start") }, { "kernel-trial", N_("a system update is on trial") },
        { "no-assembly", N_("this start kept nothing to restart from") }, { "kernel", N_("a system update is being written") },
        { "kernel-candidate", N_("a system update waits for its test") }, { "no-target", N_("no system to start") },
        { "modules", N_("the next system needs a new kernel") }, { "not-covered", N_("the next system needs a new kernel") },
        { "not-healthy", N_("this start has not settled yet") }, { "loader-request", N_("the next start is chosen at start-up") },
        { "loader-default", N_("another kernel starts next") }, { "loader-unreadable", N_("the start record can't be read") },
        { "init", N_("the system can't restart softly") },
    };
    for (size_t i = 0; i < sizeof R / sizeof *R; i++) if (!strcmp(R[i].w, w)) return tr(R[i].s);
    return NULL;
}
static void pwr_restart_sub(char *out, size_t len, const char *closes)
{
    if (st.rs_kind == 1) snprintf(out, len, _("%s, the device stays on"), closes);
    else if (st.rs_kind == 0) {
        const char *s = rs_words(st.rs_why);
        if (s) snprintf(out, len, _("An ordinary restart: %s"), s);
        else snprintf(out, len, "%s", _("An ordinary restart"));
    } else snprintf(out, len, "%s", closes);
}

/* ---- power ------------------------------------------------- */
static void view_power(Gc *g)
{
    const double PX = 26;
    double W = LW - 24 < 440 ? LW - 24 : 440;
    double Y = LW > LH ? BH + 24 : 110;
    double th, mh, lh;
    const char *msg = _("Open apps will be closed for restart and power off");
    int rows[PWR_NROW], nr = 0, hib = pwr_hib_ok();
    for (int i = 0; i < PWR_ROWS; i++) {
        if (i != PWR_HIB || hib) rows[nr++] = i;
        if (!strcmp(PWR[i].what, "reboot")) rows[nr++] = PWR_FULL;    /* "Restart fully" beside Restart */
    }
    ui_text_w(g, &T->headFont, C_("popup", "Power"), &th);
    double mw = ui_text_w(g, &T->dateFont, msg, &mh);
    (void)mw;
    ui_text_w(g, &T->lbl, "Ag", &lh);
    char closes[160], rsub[224];
    pwr_closes(closes, sizeof closes);
    pwr_restart_sub(rsub, sizeof rsub, closes);
    TFont sf = ui_font_px(&T->dateFont, 12), nf = ui_font_px(&T->nameFont, 15);
    int tg[3], nt = 0;                  /* "Restart into" */
    if (st.pwr_into & INTO_ANDROID) tg[nt++] = PWR_ROWS;
    if (st.pwr_into & INTO_RECOVERY) tg[nt++] = PWR_ROWS + 1;
    if (st.pwr_into & INTO_MENU) tg[nt++] = PWR_MENU;
    double hh = th + 2 + mh + 10 + T->headRuleW;
    double rowH[PWR_NROW], h_rows = 0, H = 0;
    /* rows 68 high, or as low as their text (56 at least) where the card wouldn't fit
     * between the bar and the bottom (a landscape screen with every row). Where that is still
     * too high, the card is wide: the rows in two columns, the targets on one line; else the
     * targets have two columns, a third one a line of its own */
    int wide = 0, tcol = 2;
    for (double m = 68;; m -= 12) {
        if (m < 56) {
            if (wide || LW <= LH) break;
            wide = 1; m = 68;
            W = LW - 24 < 780 ? LW - 24 : 780;
            tcol = nt > 2 ? 3 : 2;
        }
        const int trows = (nt + tcol - 1) / tcol;
        const double h_into = nt ? lh + 8 + trows * 64 + (trows - 1) * 10 + 18 : 0;
        h_rows = 0;
        for (int r = 0; r < nr; r++) {
            const int i = rows[r];
            double nh, sh;
            ui_text_w(g, &T->nameFont, tr(PWR[i].name), &nh);
            ui_text_w(g, &T->dateFont, PWR[i].sub ? tr(PWR[i].sub) : rsub, &sh);
            double c = 6 + nh + 4 + sh + 6;
            rowH[r] = c > m ? c : m;
            if (wide && r % 2) {        /* two of a line: the higher one's height */
                h_rows -= rowH[r - 1];
                if (rowH[r] > rowH[r - 1]) rowH[r - 1] = rowH[r]; else rowH[r] = rowH[r - 1];
            }
            h_rows += rowH[r];
        }
        H = 20 + hh + 18 + h_rows + 18 + h_into + 48 + 22;
        if (H <= LH - 8 - (BH + 4)) break;
    }
    const double X = (LW - W) / 2, CW = W - 2 * PX, RW = wide ? (CW - 20) / 2 : CW;
    if (Y + H > LH - 8) Y = LH - H - 8 > BH + 4 ? LH - H - 8 : BH + 4;   /* a landscape screen: up to the bar */
    card_frame(g, X, Y, W, H, ORN_PWR);
    double x0 = X + PX, y = Y + 20;
    double tw = ui_text(g, &T->headFont, C_("popup", "Power"), x0, y, 0, CW, T->ink, NULL), sw = ui_text_w(g, &T->dateFont, msg, NULL);
    sticker(g, ORN_PWR, x0 + (tw > sw ? tw : sw), y + (hh - 10 - T->headRuleW) / 2, x0 + CW);
    ui_text(g, &T->dateFont, msg, x0, y + th + 2, 0, CW, T->sub, NULL);
    ui_hline(g, x0, y + hh - T->headRuleW, CW, T->headRuleW, T->headRuleC, T->headRuleDashed);
    y += hh + 18;
    for (int r = 0; r < nr; r++) {
        const int i = rows[r];
        double rh = rowH[r], cy = y + rh / 2, rx = x0 + (wide && r % 2 ? RW + 20 : 0), nh, sh;
        const Box *b = i == PWR_OFF ? &T->pwr : &T->btn;
        col fg = i == PWR_OFF ? T->pwrFg : T->ink;
        ui_box(g, rx, cy - 24, 48, 48, b);
        ui_icon(g, PWR[i].ic, 24, rx + 24, cy, fg);
        const char *sub = PWR[i].sub ? tr(PWR[i].sub) : rsub;
        ui_text_w(g, &T->nameFont, tr(PWR[i].name), &nh);
        ui_text_w(g, &T->dateFont, sub, &sh);
        double ty = cy - (nh + 4 + sh) / 2;
        ui_text(g, &T->nameFont, tr(PWR[i].name), rx + 64, ty, 0, RW - 64, T->ink, NULL);
        ui_text(g, &T->dateFont, sub, rx + 64, ty + nh + 4, 0, RW - 64, T->sub, NULL);
        ui_hline(g, rx, y + rh - T->sepW, RW, T->sepW, T->sepC, T->sepDashed);
        hit(rx, y, RW, rh, A_P_ACT, i, 0);
        if (!wide || r % 2 || r == nr - 1) y += rh;
    }
    y += 18;
    if (nt) {
        lbl(g, _("Restart into"), x0, y, 0, T->lblC, NULL);
        y += lh + 8;
    }
    double cw = (CW - (tcol - 1) * 10) / tcol;
    for (int k = 0; k < nt; k++) {
        const int i = tg[k];
        double bx = x0 + (k % tcol) * (cw + 10), nh, sh;
        if (k && k % tcol == 0) y += 64 + 10;
        ui_box(g, bx, y, cw, 64, &T->btn);
        ui_icon(g, PWR[i].ic, 22, bx + 12 + 11, y + 32, T->ink);
        ui_text_w(g, &nf, tr(PWR[i].name), &nh);
        /* a line with a \n takes two (Android: "This once ..."), each drawn as it is: no
         * wrapping, so every output density draws the same card */
        ui_text_w(g, &sf, "Ag", &sh);
        const char *sub = tr(PWR[i].sub), *nl = strchr(sub, '\n');
        double ty = y + (64 - nh - 2 - sh * (nl ? 2 : 1)) / 2;
        ui_text(g, &nf, tr(PWR[i].name), bx + 12 + 22 + 10, ty, 0, cw - 56, T->ink, NULL);
        if (nl) {
            char l1[96];
            snprintf(l1, sizeof l1, "%.*s", (int)(nl - sub), sub);
            ui_text(g, &sf, l1, bx + 12 + 22 + 10, ty + nh + 2, 0, cw - 56, T->sub, NULL);
            ui_text(g, &sf, nl + 1, bx + 12 + 22 + 10, ty + nh + 2 + sh, 0, cw - 56, T->sub, NULL);
        } else {
            ui_text(g, &sf, sub, bx + 12 + 22 + 10, ty + nh + 2, 0, cw - 56, T->sub, NULL);
        }
        hit(bx, y, cw, 64, A_P_ACT, i, 0);
    }
    if (nt) y += 64 + 18;
    ui_box(g, x0, y, CW, 48, &T->btn);
    double ch;
    ui_text_w(g, &T->lbl, _("Cancel"), &ch);
    lbl(g, _("Cancel"), x0 + CW / 2, y + (48 - ch) / 2, 1, T->ink, NULL);
    hit(x0, y, CW, 48, A_P_CANCEL, 0, 0);
}

/* ---- workspaces ------------------------------------------------------------ */
/* the minimized windows (a swipe set to Minimize, default three fingers
 * down; sway's scratchpad): a row of chips under the workspaces, a tap
 * brings one back to this workspace.
 * paint 0: the height only */
/* from: the first chip drawn; maxh: rows end there (0: all); next: the first chip left out */
static double ws_minimized(Gc *g, double x, double y, double w, col fg, int paint, int from, double maxh, int *next)
{
    int n = 0, j = 0;
    for (int k = 0; k < ncl; k++) n += cl[k].desk < 0;
    if (!n) return 0;
    const double CH = 44, GAP = 10;
    double lh = 0;
    if (paint) lbl(g, _("Minimized · tap to bring back"), x, y, 0, fg, &lh);
    else ui_text_w(g, &T->lbl, _("Minimized · tap to bring back"), &lh);
    double cx = x, cy = y + lh + 10;
    for (int k = 0; k < ncl; k++) {
        if (cl[k].desk >= 0) continue;
        if (j++ < from) continue;
        double nh, nw = ui_text_w(g, &T->folderFont, cl[k].name, &nh);
        if (nw > w - 60) nw = w - 60;
        double cw = 12 + (cl[k].icon[0] ? 26 : 0) + nw + 14;
        if (cx > x && cx + cw > x + w) {
            if (maxh > 0 && cy + 2 * CH + GAP > y + maxh) { j--; break; }
            cx = x; cy += CH + GAP;
        }
        if (paint) {
            ui_stroke_rrect(g, cx, cy, cw, CH, CH / 2, 1.5, fg, 0);
            double ix = 0;
            if (cl[k].icon[0] && ui_icon(g, cl[k].icon, 20, cx + 12 + 10, cy + CH / 2, fg)) ix = 26;
            ui_text(g, &T->folderFont, cl[k].name, cx + 12 + ix, cy + (CH - nh) / 2, 0, nw, fg, NULL);
            hit(cx, cy, cw, CH, A_WS_RESTORE, k, cl[k].w);
        }
        cx += cw + GAP;
    }
    if (next) *next = j;
    return cy + CH - y;
}

/* ---- the overview (spec 001 FR-010..019) ----------------------------------------
 * Each screen is its live preview (be_snap; else its tiles in miniature), 2 x 2 a
 * page; tap = go there. App icons in four slots around it, two per side, for the
 * screen's quarters: a window's icon takes the first quarter it covers, so an app
 * alone sits top left. Under each preview: move it earlier, close it with its
 * apps, move it later. Tap an icon: the app is picked up, switching screens
 * pauses, the previews fade, every app's icon sits inside its screen, arrows beside
 * an app put the moving app on that side of it (ov_targets) and the moving app's
 * own actions sit in a half-circle around its icon (ov_actions). */
static void pg_btn(Gc *g, double x, double y, double sz, int next, int on, int act, int arg);

/* the screen's title: its apps in order; an immersive one says so (FR-012):
 * "<App> immersive · <others> hidden" */
static void ov_title(const Rc *R, int n, char *out, size_t len)
{
    const Client *f = scr_full(R, n);
    size_t o = 0;
    out[0] = 0;
    if (f) o += snprintf(out, len, _("%s immersive"), f->name);
    int k = 0;
    for (int i = 0; i < n && o < len; i++) {
        if (!R[i].c || R[i].c == f) continue;
        o += snprintf(out + o, len - o, "%s%s", f ? " · " : k ? " · " : "", R[i].c->name);
        k++;
    }
    if (f && k && o < len) snprintf(out + o, len - o, "%s", _(" hidden"));
    if (!n) snprintf(out, len, "%s", _("Empty"));
}

/* as the last drawing had them: screens a page (4; 1 where four do not fit, spec 029),
 * and the pages of minimized apps after the screens' */
static int ov_per = 4, ov_minpages;

static int ov_pages(int *npages, int *page)
{
    int ns = ((int)ndesk + ov_per - 1) / ov_per, np, p;
    const Client *m = st.mv ? client(st.mv) : NULL;
    if (ns < 1) ns = 1;
    np = ns + ov_minpages;
    p = st.ov_page >= 0 ? st.ov_page : (int)((m ? m->desk : curdesk) >= 0 ? (m ? m->desk : curdesk) / ov_per : 0);
    if (p > np - 1) p = np - 1;
    *npages = np; *page = p;
    return p;
}

static void ov_turn_page(int dir)
{
    int np, p;
    ov_pages(&np, &p);
    int q = p + dir < 0 ? 0 : p + dir > np - 1 ? np - 1 : p + dir;
    if (q == p) return;
    st.ov_page = q;
    render_pop();
}

/* the still: be_snap's picture of the screen, else its tiles in miniature (an
 * immersive app: it alone, the whole preview) */
static void ov_thumb(Gc *g, long d, double x, double y, double w, double h)
{
    ui_fill_rect(g, x, y, w, h, T->ink);   /* the gaps between the tiles: ink (design) */
    cairo_surface_t *snap = g->paint ? be_snap(d) : NULL;
    if (snap) {                         /* an A8 mask: 255 = ink */
        cairo_t *cr = g->cr;
        int sw = cairo_image_surface_get_width(snap), sh = cairo_image_surface_get_height(snap);
        ui_fill_rect(g, x, y, w, h, T->paper);
        cairo_save(cr);
        cairo_rectangle(cr, x, y, w, h);
        cairo_clip(cr);
        cairo_translate(cr, x, y);
        cairo_scale(cr, w / sw, h / sh);
        cairo_set_source_rgb(cr, ((T->ink >> 16) & 255) / 255.0, ((T->ink >> 8) & 255) / 255.0, (T->ink & 255) / 255.0);
        cairo_pattern_t *m = cairo_pattern_create_for_surface(snap);
        cairo_pattern_set_filter(m, CAIRO_FILTER_GOOD);
        cairo_mask(cr, m);
        cairo_pattern_destroy(m);
        cairo_restore(cr);
        return;
    }
    Rc R[MAXRC];
    int n = scr_rects(d, R, 0);
    if (!n || scr_full(R, n)) { ui_fill_rect(g, x, y, w, h, T->paper); return; }   /* (immersive: the whole preview is its) */
    for (int i = 0; i < n; i++) {
        const Client *c = R[i].c;
        if (!c || warea[2] <= 0 || warea[3] <= 0) continue;
        double rx = x + (c->x - warea[0]) * w / warea[2], ry = y + (c->y - warea[1]) * h / warea[3];
        double rw = c->wd * w / warea[2], rh = c->ht * h / warea[3];
        if (rx < x) rx = x;
        if (ry < y) ry = y;
        if (rx + rw > x + w) rw = x + w - rx;
        if (ry + rh > y + h) rh = y + h - ry;
        if (rw < 4 || rh < 4) continue;
        ui_fill_rect(g, rx, ry, rw, rh, T->paper);
    }
}

/* a 48 px button with an app's icon; ring: the heavy edge of an immersive app */
static void ov_icon_btn(Gc *g, const Client *c, double x, double y, int hi, int ring, int act)
{
    ui_box(g, x, y, 48, 48, hi ? &T->sel : &T->btn);
    if (ring) ui_stroke_rrect(g, x + 1.25, y + 1.25, 45.5, 45.5, T->btn.r[0] > 1.25 ? T->btn.r[0] - 1.25 : 0, 2.5, T->ink, 0);
    app_icon(g, c, 24, x + 24, y + 24, hi ? T->selFg : T->ink);
    if (act) hit(x, y, 48, 48, act, 0, c->w);
}

/* an arrow of the move (FR-015): its centre in preview px, the side it puts the
 * moving app on, the window it sits beside */
enum { SIDE_UP, SIDE_DOWN, SIDE_LEFT, SIDE_RIGHT };
static const char *const SIDE_W[4] = { "up", "down", "left", "right" };
typedef struct { double x, y; int side; WinId k; } Tgt;

/* the arrows on screen d for moving m, worked out on the screen as it would be
 * without m (so m's own screen works too); an arrow that would change nothing
 * is left out. R, n: d's rectangles now; W, H: the preview */
static int ov_targets(long d, const Client *m, const Rc *R, int n, double W, double H, Tgt *out)
{
    static const double DX[4] = { 0, 0, -54, 54 }, DY[4] = { -54, 54, 0, 0 };
    int src = m->desk == d, nt = 0;
    Layout X = lay_get(d), B;
    if (src) { if (n < 2) return 0; B = lay_without(&X, m->w); }
    else { if (n >= WS_MAX_APPS) return 0; B = X; }
    int nb = lay_n(&B);
    if (!nb) return 0;
    Rc RB[MAXRC];
    int nrb = lay_rects(&B, RB);
    struct { WinId k; int side; Layout nx; } C[16];
    int nc = 0;
    if (nb == 1) {
        WinId a = B.w[0][0];
        for (int sd = 0; sd < 4; sd++) {
            Layout nx = { .side = sd >= SIDE_LEFT, .ng = 2, .gn = { 1, 1 } };
            int first = sd == SIDE_UP || sd == SIDE_LEFT;
            nx.w[0][0] = first ? m->w : a; nx.w[1][0] = first ? a : m->w;
            C[nc].k = a; C[nc].side = sd; C[nc].nx = nx; nc++;
        }
    } else
        for (int i = 0; i < nrb && nc < 15; i++) {
            int gi = RB[i].gi;
            if (gi < 0 || B.gn[gi] != 1) continue;
            for (int before = 1; before >= 0; before--) {
                Layout nx = B;
                nx.gn[gi] = 2;
                nx.w[gi][0] = before ? m->w : RB[i].w; nx.w[gi][1] = before ? RB[i].w : m->w;
                C[nc].k = RB[i].w; C[nc].nx = nx;
                C[nc].side = B.side ? (before ? SIDE_UP : SIDE_DOWN) : (before ? SIDE_LEFT : SIDE_RIGHT);
                nc++;
            }
        }
    for (int i = 0; i < nc; i++) {
        if (src && lay_same(&C[i].nx, &X)) continue;
        const Rc *r = NULL;
        for (int k = 0; k < n && !r; k++) if (R[k].w == C[i].k) r = &R[k];
        for (int k = 0; k < nrb && !r; k++) if (RB[k].w == C[i].k) r = &RB[k];
        if (!r) continue;
        double tx = (r->x + r->wd / 2) * W + DX[C[i].side], ty = (r->y + r->ht / 2) * H + DY[C[i].side];
        tx = tx < -30 ? -30 : tx > W + 30 ? W + 30 : tx;
        ty = ty < 18 ? 18 : ty > H - 18 ? H - 18 : ty;
        out[nt++] = (Tgt){ tx, ty, C[i].side, C[i].k };
    }
    return nt;
}

/* the moving app's actions (FR-016): Close app, Immersive (or Leave immersive) and,
 * with others on its screen, New screen, in a half-circle around its
 * icon that bulges out of the screen: sideways for a window narrower than the
 * screen (Close toward the nearest edge, Immersive above, New screen below),
 * up or down for a full-width half (Close toward that edge, Immersive left,
 * New screen right). A spot within 46 px of another icon, arrow or action, or
 * off the preview (x: by more than the rail beside it, 30 px; y: by more than
 * 8 px) moves to the first free spot around the icon. Preview px. */
typedef struct { double x, y; int act; } OvAct;
static int ov_actions(const Client *m, const Rc *R, int n, const Tgt *tg, int nt, double W, double H, OvAct *out)
{
    const Rc *me = NULL;
    for (int i = 0; i < n && !me; i++) if (R[i].w == m->w) me = &R[i];
    if (!me) return 0;
    double mx = (me->x + me->wd / 2) * W, my = (me->y + me->ht / 2) * H, edge = mx < W / 2 ? -50 : 50;
    int vert = me->wd >= .999 && me->ht < .999;
    double outY = my < H / 2 ? -46 : 46;
    double P[3][2];
    if (vert) { P[0][0] = 0; P[0][1] = outY; P[1][0] = -50; P[1][1] = 0; P[2][0] = 50; P[2][1] = 0; }
    else { P[0][0] = edge; P[0][1] = 0; P[1][0] = 0; P[1][1] = -46; P[2][0] = 0; P[2][1] = 46; }
    const double OFF[10][2] = { { 0, -46 }, { 0, 46 }, { edge, 0 }, { -edge, 0 }, { edge, -50 }, { edge, 50 },
                                { -edge, -50 }, { -edge, 50 }, { 2 * edge, 0 }, { -2 * edge, 0 } };
    double taken[48][2];
    int nk = 0;
    for (int i = 0; i < n; i++)
        if (R[i].w != m->w) { taken[nk][0] = (R[i].x + R[i].wd / 2) * W; taken[nk][1] = (R[i].y + R[i].ht / 2) * H; nk++; }
    for (int i = 0; i < nt && nk < 40; i++) { taken[nk][0] = tg[i].x; taken[nk][1] = tg[i].y; nk++; }
    taken[nk][0] = mx; taken[nk][1] = my; nk++;
    static const int ACT[3] = { A_OV_CLOSEAPP, A_OV_FULL, A_OV_NEW };
    int na = 0, want = n > 1 ? 3 : 2;
    for (int a = 0; a < want; a++) {
        double sx = 0, sy = 0;
        int found = 0;
        for (int k = -1; k < 10 && !found; k++) {
            double x = mx + (k < 0 ? P[a][0] : OFF[k][0]), y = my + (k < 0 ? P[a][1] : OFF[k][1]);
            if (x < -30 || x > W + 30 || y < 14 || y > H - 14) continue;
            int ok = 1;
            for (int t = 0; t < nk && ok; t++) ok = hypot(taken[t][0] - x, taken[t][1] - y) >= 46;
            if (ok) { sx = x; sy = y; found = 1; }
        }
        if (!found) continue;
        taken[nk][0] = sx; taken[nk][1] = sy; nk++;
        out[na++] = (OvAct){ sx, sy, ACT[a] };
    }
    return na;
}

/* the glyph of New screen (the design's add_to_queue): a screen with a plus */
static void newscreen_glyph(Gc *g, double cx, double cy, col c)
{
    ui_stroke_rrect(g, cx - 10, cy - 8, 20, 14, 1.5, 1.75, c, 0);
    ui_fill_rect(g, cx - 5, cy + 9, 10, 1.75, c);
    ui_fill_rect(g, cx - 4, cy - 1.875, 8, 1.75, c);
    ui_fill_rect(g, cx - .875, cy - 5, 1.75, 8, c);
}

static void view_ov(Gc *g)
{
    const double X = 8, Y = BH + 8, W = LW - 16, H = LH - BH - 16, PX = 14, CW = W - 2 * PX;
    if (st.mv && !client(st.mv)) st.mv = 0;     /* it closed meanwhile */
    const Client *mc = st.mv ? client(st.mv) : NULL;
    /* what there is for the grid, and how many screens fit it. The header, the grid, the
     * minimized apps, the hint. */
    double rowh = 52, th, dh, hh;
    double tw = ui_text_w(g, &T->headFont, tr(T->oTitle), &th);
    TFont hf = ui_font_px(&T->dateFont, 13);
    ui_text_w(g, &hf, "Ag", &hh);
    const double CG = 14, RG = 12, RAIL = 48, RGAP = 6, ACTS = 48;
    const double top = Y + 10 + rowh + 6 + T->headRuleW + 10, bottom = Y + H - 10 - hh - 10;
    double mall = ws_minimized(g, 0, 0, CW, T->ink, 0, 0, 0, NULL), nh;
    ui_text_w(g, &T->appNameFont, "Ag", &nh);
    double titleH = nh > 20 ? nh : 20;
    double asp = warea[3] > 0 ? (double)warea[2] / warea[3] : .75;
    /* four: each preview must hold two 48 px apps one above the other and, while moving,
     * three controls side by side. Else one screen a page (spec 029) */
    double qw = (CW - CG) / 2 - 2 * (RAIL + RGAP);
    double qh = (bottom - top - (mall ? mall + 10 : 0) - RG) / 2 - titleH - 6 - 6 - ACTS;
    if (qw / asp < qh) qh = qw / asp; else qw = qh * asp;
    const int one = qw < 3 * RAIL || qh < 2 * RAIL;
    ov_per = one ? 1 : 4;
    /* one a page and the minimized apps need more than a row: pages of their own */
    double mrow = 0;
    if (mall) {
        double lh;
        ui_text_w(g, &T->lbl, "Ag", &lh);
        mrow = lh + 10 + 44;
    }
    const int mapart = one && mall > mrow + .5;
    int mfrom[16] = { 0 }, nmin = 0;
    ov_minpages = 0;
    if (mapart && !mc) {
        for (int k = 0; k < ncl; k++) nmin += cl[k].desk < 0;
        for (int from = 0; from < nmin && ov_minpages < 15; ) {
            int next = from;
            ws_minimized(g, 0, 0, CW, T->ink, 0, from, bottom - top, &next);
            from = next > from ? next : from + 1;
            mfrom[++ov_minpages] = from;
        }
    }
    int np, page;
    ov_pages(&np, &page);
    int nwin = 0;
    for (int k = 0; k < ncl; k++) nwin += cl[k].desk >= 0;
    char sub[200], hint[300], pl[16];
    if (mc) {
        snprintf(sub, sizeof sub, _("Moving %s · switching screens is paused"), mc->name);
        if (one) snprintf(hint, sizeof hint, _("Arrows place %s · ‹ › another screen"), mc->name);
        else snprintf(hint, sizeof hint, _("Tap an arrow to put %s on that side of an app · its own actions sit around it · "
                      "tap another app to pick it instead"), mc->name);
    } else {
        int o = snprintf(sub, sizeof sub, P_(ndesk, "%ld screen", "%ld screens"), ndesk);
        o += snprintf(sub + o, sizeof sub - o, " · ");
        snprintf(sub + o, sizeof sub - o, P_(nwin, "%d window", "%d windows"), nwin);
        snprintf(hint, sizeof hint, "%s", one ? _("Tap a screen to open it, an app to move it")
                 : _("Tap a screen to go to it · tap an app to move it, make it immersive or close it · arrows reorder screens"));
    }
    snprintf(pl, sizeof pl, "%d/%d", page + 1, np);

    /* the header: the title, the line, the pager, close (undo while moving: FR-017) */
    ui_text_w(g, &T->dateFont, sub, &dh);
    card_frame(g, X, Y, W, H, ORN_OV);
    double x0 = X + PX, y = Y + 10, cy = y + rowh / 2;
    ui_text(g, &T->headFont, tr(T->oTitle), x0, cy - th / 2, 0, 0, T->ink, NULL);
    double xr = x0 + CW - 48;
    ui_box(g, xr, cy - 24, 48, 48, &T->btn);
    ui_icon(g, mc ? "edit-undo-symbolic" : "window-close-symbolic", 24, xr + 24, cy, T->ink);
    hit(xr, cy - 24, 48, 48, mc ? A_OV_CANCEL : A_OV_X, 0, 0);
    if (np > 1) {
        double px = xr - 10 - 48;
        pg_btn(g, px, cy - 24, 48, 1, page < np - 1, A_OV_NEXT, 0);
        double ph;
        ui_text_w(g, &T->pageFont, pl, &ph);
        ui_text(g, &T->pageFont, pl, px - 4 - 15, cy - ph / 2, 1, 0, T->ink, NULL);
        pg_btn(g, px - 4 - 30 - 4 - 48, cy - 24, 48, 0, page > 0, A_OV_PREV, 0);
        xr = px - 4 - 30 - 4 - 48;
    }
    /* (one screen a page: not where it would be cut off; the pager and the hint say it) */
    const int subfits = !one || ui_text_w(g, &T->dateFont, sub, NULL) <= xr - 10 - (x0 + tw + 10);
    double stw = subfits ? ui_text(g, &T->dateFont, sub, x0 + tw + 10, cy - dh / 2, 0, xr - 10 - (x0 + tw + 10), T->sub, NULL) : 0;
    sticker(g, ORN_OV, x0 + tw + 10 + stw, cy, xr - 10);
    y += rowh + 6;
    ui_hline(g, x0, y, CW, T->headRuleW, T->headRuleC, T->headRuleDashed);
    y += T->headRuleW + 10;

    double mh = mc || mapart ? 0 : mall;
    double gridY = y, gridH = Y + H - 10 - hh - 10 - (mh ? mh + 10 : 0) - gridY;
    hit(X, gridY, W, gridH, A_NONE, 0, 0);  /* the gaps: no backdrop close (a swipe starts there) */

    double cw = one ? CW : (CW - CG) / 2, rh = one ? gridH : (gridH - RG) / 2;
    double pw = cw - 2 * (RAIL + RGAP), ph = pw / asp, phmax = rh - titleH - 6 - 6 - ACTS;
    if (ph > phmax) { ph = phmax; pw = ph * asp; }

    for (int i = 0; i < ov_per && page * ov_per + i < ndesk; i++) {
        long d = page * ov_per + i;
        double cx = x0 + (i % 2) * (cw + CG), ry = gridY + (i / 2) * (rh + RG);
        Rc R[MAXRC];
        int n = scr_rects(d, R, 0), isCur = d == curdesk, isSrc = mc && mc->desk == d;
        int nofit = mc && !isSrc && n >= WS_MAX_APPS;
        const Client *full = scr_full(R, n);
        char title[300], num[16];
        ov_title(R, n, title, sizeof title);
        if (nofit) snprintf(title + strlen(title), sizeof title - strlen(title), "%s", _(" · no room"));
        if (g->paint) LOG("overview: screen %ld: %s%s", d + 1, title, full ? " (ring)" : "");
        snprintf(num, sizeof num, "%ld", d + 1);
        TFont tf = T->appNameFont;
        if (isCur && !mc) tf.weight = 700;
        double nw = ui_text(g, &T->pageFont, num, cx + 2, ry + (titleH - nh) / 2, 0, 0, T->ink, NULL);
        ui_text(g, &tf, title, cx + 2 + nw + 6, ry + (titleH - nh) / 2, 0, cw - 4 - nw - 6, T->ink, NULL);
        double py = ry + titleH + 6, px = cx + (cw - pw) / 2;
        /* the preview */
        ov_thumb(g, d, px, py, pw, ph);
        if (mc) ui_fill_rect(g, px, py, pw, ph, 0xd1ffffff);    /* faded: design 0.18 */
        ui_stroke_rrect(g, px - .75, py - .75, pw + 1.5, ph + 1.5, 0, 1.5, T->ink, 0);
        if (isCur) ui_stroke_rrect(g, px - 5.25, py - 5.25, pw + 10.5, ph + 10.5, 0, 2.5, T->ink, 0);   /* the double frame */
        if (!mc) {
            hit(px, py, pw, ph, A_WS_GOTO, (int)d, 0);
            /* the four slots: TL, TR, BL, BR; a window takes the first quarter it covers */
            const Rc *slot[4] = { 0 };
            static const double QX[4] = { .25, .75, .25, .75 }, QY[4] = { .25, .25, .75, .75 };
            for (int k = 0; k < n; k++) {
                const Rc *r = &R[k];
                for (int q = 0; q < 4; q++)
                    if (QX[q] > r->x && QX[q] < r->x + r->wd && QY[q] > r->y && QY[q] < r->y + r->ht) {
                        if (!slot[q]) slot[q] = r;
                        break;
                    }
            }
            for (int q = 0; q < 4; q++) {
                if (!slot[q] || !slot[q]->c) continue;
                double sx = q % 2 ? px + pw + RGAP : px - RGAP - RAIL;
                double sy = py + (q < 2 ? ph / 4 : 3 * ph / 4) - RAIL / 2;
                ov_icon_btn(g, slot[q]->c, sx, sy, 0, slot[q]->c == full, A_OV_PICK);
            }
            /* earlier, close the screen with its apps, later (FR-013): faint at the ends */
            double by = py + ph + 6, bx = cx + cw / 2 - (3 * 48 + 2 * 8) / 2;
            static const char *const SI[3] = { "go-previous-symbolic", "window-close-symbolic", "go-next-symbolic" };
            int on[3] = { d > 0, ndesk > 1, d < ndesk - 1 }, A[3] = { A_SCR_PREV, A_SCR_CLOSE, A_SCR_NEXT };
            for (int b = 0; b < 3; b++) {
                double bxx = bx + b * (48 + 8);
                ui_box(g, bxx, by, 48, 48, &T->btn);
                ui_icon(g, SI[b], 22, bxx + 24, by + 24, on[b] ? T->ink : IL_DIM);
                if (on[b]) hit(bxx, by, 48, 48, A[b], (int)d, 0);
            }
        } else {
            /* every app inside, at its window's centre (FR-014): another one picks
             * it instead, the moving one's own icon cancels */
            for (int k = 0; k < n; k++) {
                if (!R[k].c) continue;
                double ic = px + (R[k].x + R[k].wd / 2) * pw, jc = py + (R[k].y + R[k].ht / 2) * ph;
                int me = R[k].w == st.mv;
                ov_icon_btn(g, R[k].c, ic - 24, jc - 24, me, 0, me ? A_OV_CANCEL : A_OV_PICK);
            }
            Tgt tg[16];
            int nt = ov_targets(d, mc, R, n, pw, ph, tg);
            for (int t = 0; t < nt; t++) {
                static const char *const AI[4] = { "go-up-symbolic", "go-down-symbolic", "go-previous-symbolic", "go-next-symbolic" };
                double tx = px + tg[t].x - 24, ty = py + tg[t].y - 24;
                ui_rrect(g, tx, ty, 48, 48, T->btn.r[0], T->highlight);   /* the move's arrows */
                ui_stroke_rrect(g, tx + 1, ty + 1, 46, 46, T->btn.r[0] > 1 ? T->btn.r[0] - 1 : 0, 2, T->ink, 1);
                ui_icon(g, AI[tg[t].side], 26, tx + 24, ty + 24, T->ink);
                hit(tx, ty, 48, 48, A_OV_PUT, tg[t].side, tg[t].k);
            }
            if (isSrc && !one) {
                OvAct oa[3];
                int na = ov_actions(mc, R, n, tg, nt, pw, ph, oa);
                Box b = T->btn;
                b.bw = 1.5; b.bc = T->ink;
                for (int a = 0; a < na; a++) {
                    double ax = px + oa[a].x - 22, ay = py + oa[a].y - 22;
                    ui_box(g, ax, ay, 44, 44, &b);
                    if (oa[a].act == A_OV_CLOSEAPP) ui_icon(g, "window-close-symbolic", 24, ax + 22, ay + 22, T->ink);
                    else if (oa[a].act == A_OV_FULL)
                        ui_icon(g, mc->maxed ? "view-restore-symbolic" : "view-fullscreen-symbolic", 24, ax + 22, ay + 22, T->ink);
                    else newscreen_glyph(g, ax + 22, ay + 22, T->ink);
                    hit(ax, ay, 44, 44, oa[a].act, oa[a].act == A_OV_FULL && mc->maxed, mc->w);
                    if (oa[a].act == A_OV_FULL && g->paint)
                        LOG("overview: %s's action %s", mc->name, mc->maxed ? "Leave immersive" : "Immersive");
                }
            }
            if (nofit) ui_fill_rect(g, cx, ry, cw, rh, 0x8cffffff);   /* design: opacity .45 */
        }
    }
    /* one screen a page: the moving app's actions in a row under the preview, where the
     * screen's own buttons sit otherwise, on every page */
    if (one && mc) {
        Rc R[MAXRC];
        int n = scr_rects(mc->desk, R, 0), na = n > 1 ? 3 : 2;
        static const int ACT[3] = { A_OV_CLOSEAPP, A_OV_FULL, A_OV_NEW };
        double by = gridY + titleH + 6 + ph + 6, bx = x0 + CW / 2 - (na * 48 + (na - 1) * 8) / 2;
        Box b = T->btn;
        b.bw = 1.5; b.bc = T->ink;
        for (int a = 0; a < na; a++, bx += 48 + 8) {
            ui_box(g, bx, by, 48, 48, &b);
            if (ACT[a] == A_OV_CLOSEAPP) ui_icon(g, "window-close-symbolic", 24, bx + 24, by + 24, T->ink);
            else if (ACT[a] == A_OV_FULL)
                ui_icon(g, mc->maxed ? "view-restore-symbolic" : "view-fullscreen-symbolic", 24, bx + 24, by + 24, T->ink);
            else newscreen_glyph(g, bx + 24, by + 24, T->ink);
            hit(bx, by, 48, 48, ACT[a], ACT[a] == A_OV_FULL && mc->maxed, mc->w);
        }
    }
    double yb = gridY + gridH + 10;
    if (mapart && !mc && page >= np - ov_minpages) {
        int m = page - (np - ov_minpages);
        ws_minimized(g, x0, gridY, CW, T->ink, 1, mfrom[m], gridH, NULL);
    }
    if (mh) { ws_minimized(g, x0, yb, CW, T->ink, 1, 0, 0, NULL); yb += mh + 10; }
    ui_text(g, &hf, hint, x0 + CW / 2, yb, 1, CW, T->sub, NULL);
}

static App *notice_app(const char *entry, const char *app)
{
    load_apps();
    char e[96];
    snprintf(e, sizeof e, "%s", entry);
    size_t l = strlen(e);
    if (l > 8 && !strcmp(e + l - 8, ".desktop")) e[l - 8] = 0;
    for (int i = 0; e[0] && i < napps; i++) if (!strcmp(apps[i].id, e)) return &apps[i];
    for (int i = 0; app[0] && i < napps; i++)
        if (!strcasecmp(apps[i].name, app) || !strcasecmp(apps[i].id, app) ||
            (apps[i].wmclass[0] && !strcasecmp(apps[i].wmclass, app)) || (apps[i].exe[0] && !strcasecmp(apps[i].exe, app)))
            return &apps[i];
    return NULL;
}

static const char *notice_icon(const Notice *n)
{
    if (n->icon[0]) return n->icon;
    App *a = notice_app(n->entry, n->app);
    return a ? a->icon : "dialog-information-symbolic";
}

/* "now", "12 min ago", "14:32" (today), "Yesterday 14:32", "Mon 14:32", "3 Sep" */
static void notice_when(time_t t, char *out, size_t n)
{
    time_t now = time(NULL);
    long d = (long)(now - t);
    if (d < 60) { snprintf(out, n, "%s", _("now")); return; }
    if (d < 3600) { snprintf(out, n, _("%ld min ago"), d / 60); return; }
    struct tm a = *localtime(&t), b = *localtime(&now);
    struct tm a0 = a, b0 = b;
    a0.tm_hour = a0.tm_min = a0.tm_sec = 0; b0.tm_hour = b0.tm_min = b0.tm_sec = 0;
    a0.tm_isdst = b0.tm_isdst = -1;
    long days = lround(difftime(mktime(&b0), mktime(&a0)) / 86400);
    i18n_date(out, n, days <= 0 ? "%H:%M" : days == 1 ? _("Yesterday %H:%M") : days < 7 ? "%a %H:%M" : _("%-d %b"), &a);
}

static void view_notif(Gc *g)
{
    const double X = 12, Y = BH + 12, W = LW - 24, PX = 22, CW = W - 2 * PX;
    double th, lh, ch;
    ui_text_w(g, &T->headFont, tr(T->nTitle), &th);
    ui_text_w(g, &T->lbl, "Ag", &lh);
    double hh = (th > 44 ? th : 44) + 10 + T->headRuleW;
    TFont hf = ui_font_px(&T->dateFont, 13);
    double fh, eh;
    ui_text_w(g, &hf, _("Tap a notice to open it"), &fh);
    ui_text_w(g, &T->dateFont, _("Nothing new"), &eh);
    /* the notices that fit on the screen, newest first */
    double tx = PX + 44 + 14, tw = CW - 44 - 14 - 14 - 44, room = LH - Y - 12 - (18 + hh + 10 + fh + 14);
    double ih[MAXNOTE];
    int shown = 0;
    double list_h = 0;
    for (int i = 0; i < nnotes; i++) {
        double nh = notes[i].title[0] ? ui_text_wrap(g, &T->nTitleFont, notes[i].title, 0, 0, tw, 2, 0, 0) : 0;
        double bh = notes[i].body[0] ? ui_text_wrap(g, &T->nBodyFont, notes[i].body, 0, 0, tw, 4, T->nBodyLh, 0) : 0;
        double c = lh + 3 + nh + (bh ? 3 + bh : 0);
        ih[i] = 14 + (c > 44 ? c : 44) + 14;
        if (list_h + ih[i] > room) break;
        list_h += ih[i];
        shown++;
    }
    double ew = 0, edh = 0;             /* an empty list: a sticker over the line */
    if (!nnotes && ui_decoration_size(T, UI_ACCENT_MEDIUM, ORN_NOTIF, &ew, &edh)) edh += 16;
    if (!nnotes) list_h = 34 + edh + eh + 24;
    double H = 18 + hh + list_h + 10 + fh + 14;
    card_frame(g, X, Y, W, H, ORN_NOTIF);

    double x0 = X + PX, y = Y + 18;
    double ttw = ui_text(g, &T->headFont, tr(T->nTitle), x0, y + (hh - 10 - T->headRuleW - th) / 2, 0, 0, T->ink, NULL);
    /* clear all */
    col cf = nnotes ? T->ink : IL_DIM;
    double cw = lbl(g, _("Clear all"), 0, 0, 0, 0, &ch);
    double cx = x0 + CW - cw, cy = y + (hh - 10 - T->headRuleW) / 2;
    if (nnotes) sticker(g, ORN_NOTIF, x0 + ttw, cy, cx - 44);      /* (empty: the one over "Nothing new") */
    lbl(g, _("Clear all"), cx, cy - ch / 2, 0, cf, NULL);
    ui_icon(g, "edit-clear-all-symbolic", 20, cx - 6 - 10, cy, cf);
    if (nnotes) hit(cx - 6 - 20 - 8, y, cw + 34 + 8, hh - T->headRuleW, A_N_CLEAR, 0, 0);
    ui_hline(g, x0, y + hh - T->headRuleW, CW, T->headRuleW, T->headRuleC, T->headRuleDashed);
    y += hh;
    for (int i = 0; i < shown; i++) {
        const Notice *n = &notes[i];
        double iy = y + 14;
        ui_box(g, x0, iy, 44, 44, &T->btn);
        if (!ui_icon(g, notice_icon(n), 22, x0 + 22, iy + 22, T->ink))
            ui_icon(g, "dialog-information-symbolic", 22, x0 + 22, iy + 22, T->ink);
        char when[32], meta[160];
        notice_when(n->t, when, sizeof when);
        App *na = notice_app(n->entry, n->app);
        snprintf(meta, sizeof meta, "%s · %s", na ? na->name : n->app[0] ? n->app : _("Notice"), when);
        lbl(g, meta, x0 + tx - PX, iy, 0, T->lblC, NULL);
        double ty = iy + lh + 3;
        if (n->title[0]) ty += ui_text_wrap(g, &T->nTitleFont, n->title, x0 + tx - PX, ty, tw, 2, 0, T->ink) + 3;
        if (n->body[0]) ui_text_wrap(g, &T->nBodyFont, n->body, x0 + tx - PX, ty, tw, 4, T->nBodyLh, T->ink);
        hit(x0, y, CW - 44 - 7, ih[i], A_N_OPEN, (int)n->id, 0);
        ui_icon(g, "window-close-symbolic", 22, x0 + CW - 22, iy + 22, T->ink);
        hit(x0 + CW - 44 - 7, y, 44 + 7, ih[i], A_N_DISMISS, (int)n->id, 0);
        y += ih[i];
        if (i < shown - 1) ui_hline(g, x0, y - T->sepW, CW, T->sepW, T->sepC, T->sepDashed);
    }
    if (!nnotes) {
        if (ew > 0) ui_decoration(g, UI_ACCENT_MEDIUM, ORN_NOTIF, x0 + (CW - ew) / 2, y + 34);
        ui_text(g, &T->dateFont, _("Nothing new"), x0 + CW / 2, y + 34 + edh, 1, 0, T->sub, NULL);
        y += list_h;
    }
    char foot[128];
    if (shown < nnotes) snprintf(foot, sizeof foot, _("%d more · tap a notice to open it"), nnotes - shown);
    else snprintf(foot, sizeof foot, "%s", _("Tap a notice to open it"));
    ui_text(g, &hf, foot, x0 + CW / 2, y + 10, 1, 0, T->sub, NULL);
}

/* ---- apps ------------------------------------------------------------------- */
static const char *cat_icon(const char *cat)
{
    static const struct { const char *c, *i; } m[] = {
        { "Office", "x-office-document-symbolic" }, { "Reading", "accessories-dictionary-symbolic" },
        { "Multimedia", "applications-multimedia-symbolic" }, { "Games", "applications-games-symbolic" },
        { "Education", "applications-science-symbolic" }, { "Internet", "applications-internet-symbolic" },
        { "System", "applications-system-symbolic" },
    };
    for (unsigned i = 0; i < sizeof m / sizeof *m; i++) if (!strcmp(m[i].c, cat)) return m[i].i;
    return "application-x-executable-symbolic";
}

/* a ‹ › pager button */
static void pg_btn(Gc *g, double x, double y, double sz, int next, int on, int act, int arg)
{
    ui_box(g, x, y, sz, sz, &T->btn);
    ui_icon(g, next ? "go-next-symbolic" : "go-previous-symbolic", 24, x + sz / 2, y + sz / 2, on ? T->ink : IL_DIM);
    if (on) hit(x - 6, y - 6, sz + 12, sz + 12, act, arg, 0);
}

/* ---- divider mode ----------------------------------------------------------- */
static void pictogram(Gc *g, int kind, double cx, double cy, col c)
{
    double lw = 1.5;
    switch (kind) {
    case 0: /* rows */
        ui_stroke_rrect(g, cx - 12, cy - 13, 24, 12, 2, lw, c, 0);
        ui_stroke_rrect(g, cx - 12, cy + 1, 24, 12, 2, lw, c, 0);
        break;
    case 1: /* side */
        ui_stroke_rrect(g, cx - 13, cy - 12, 12, 24, 2, lw, c, 0);
        ui_stroke_rrect(g, cx + 1, cy - 12, 12, 24, 2, lw, c, 0);
        break;
    }
}

/* two arrows along the way Swap exchanges (the design's swap_vert, swap_horiz) */
static void swap_glyph(Gc *g, double cx, double cy, int horiz, col c)
{
    if (!g->paint) return;
    cairo_t *cr = g->cr;
    const double L = 9, O = 4.5, H = 4;
    cairo_save(cr);
    cairo_translate(cr, cx, cy);
    if (horiz) cairo_rotate(cr, M_PI / 2);
    cairo_set_source_rgb(cr, ((c >> 16) & 255) / 255.0, ((c >> 8) & 255) / 255.0, (c & 255) / 255.0);
    cairo_set_line_width(cr, 2);
    cairo_move_to(cr, -O, L); cairo_line_to(cr, -O, -L);
    cairo_move_to(cr, -O - H, -L + H); cairo_line_to(cr, -O, -L); cairo_line_to(cr, -O + H, -L + H);
    cairo_move_to(cr, O, -L); cairo_line_to(cr, O, L);
    cairo_move_to(cr, O - H, L - H); cairo_line_to(cr, O, L); cairo_line_to(cr, O + H, L - H);
    cairo_stroke(cr);
    cairo_restore(cr);
}

/* the crossing toggle's glyph (26 px): the through-line solid, the other axis
 * as two short stubs off each other (they are separate lines); horiz: the
 * through-line runs left to right */
static void cross_glyph(Gc *g, double cx, double cy, int horiz, col c)
{
    double x = cx - 13, y = cy - 13;
    if (horiz) {
        ui_rrect(g, x, y + 11.5, 26, 3, 1.5, c);
        ui_rrect(g, x + 8, y + 1, 1.5, 8, .75, c);
        ui_rrect(g, x + 16.5, y + 17, 1.5, 8, .75, c);
    } else {
        ui_rrect(g, x + 11.5, y, 3, 26, 1.5, c);
        ui_rrect(g, x + 1, y + 8, 8, 1.5, .75, c);
        ui_rrect(g, x + 17, y + 16.5, 8, 1.5, .75, c);
    }
}

/* a divider button: btn with an ink edge; round: the crossing toggle */
static void div_btn(Gc *g, double x, double y, double sz, int round_, int act, int arg, WinId w)
{
    Box b = T->btn;
    b.bw = 1.5; b.bc = T->ink;
    if (round_) for (int k = 0; k < 4; k++) b.r[k] = HALF;
    bound(x, y, sz, sz, 4);
    ui_box(g, x, y, sz, sz, &b);
    hit(x, y, sz, sz, act, arg, w);
}

/* shell.divider: Swap on every divider at its middle (the main one a quarter
 * along, away from where the inner lines meet it); on a two-window screen
 * Direction next to it; on a 2 x 2 screen the round crossing toggle on the
 * through-line where the separate lines would meet. No menu; they stay until
 * a divider is tapped again, a tap anywhere else or Escape. */
static void view_div(Gc *g)
{
    const double BS = 52, BG = 8, CS = 44;
    int main_i = -1, ninner = 0;
    double cross = 0;                   /* where the inner lines meet the main one (along it, logical px) */
    for (int i = 0; i < st.ndv; i++) if (st.dv[i].level == 0 && main_i < 0) main_i = i;
    if (main_i >= 0)
        for (int i = 0; i < st.ndv; i++) {
            const typeof(st.dv[0]) *d = &st.dv[i];
            if (d->level == 0) continue;
            cross += st.dv[main_i].vert ? (d->y + d->h / 2.0) / S : (d->x + d->w / 2.0) / S;
            ninner++;
        }
    if (ninner) cross /= ninner;
    for (int i = 0; i < st.ndv; i++) {
        const typeof(st.dv[0]) *d = &st.dv[i];
        double x = d->x / S, y = d->y / S, w = d->w / S, h = d->h / S;
        double f = .5;
        if (d->level == 0 && ninner) {
            double c = d->vert ? (cross - y) / h : (cross - x) / w;
            f = c < .5 ? .75 : .25;
        }
        double cx = d->vert ? x + w / 2 : x + w * f, cy = d->vert ? y + h * f : y + h / 2;
        int two = st.dv_n == 2 && d->level == 0;
        double bw = two ? 2 * BS + BG : BS, bx = cx - bw / 2, by = cy - BS / 2;
        div_btn(g, bx, by, BS, 0, A_DIV_SWAP, i, d->a);
        swap_glyph(g, bx + BS / 2, by + BS / 2, d->vert, T->ink);
        if (two) {
            double ex = bx + BS + BG;
            div_btn(g, ex, by, BS, 0, A_DIV_DIR, i, d->a);
            pictogram(g, d->vert ? 0 : 1, ex + BS / 2, by + BS / 2, T->ink);   /* the arrangement it switches to */
        }
        if (d->level == 0 && st.dv_n == 4 && ninner == 2) {
            double tx = d->vert ? x + w / 2 : cross, ty = d->vert ? cross : y + h / 2;
            div_btn(g, tx - CS / 2, ty - CS / 2, CS, 1, A_DIV_CROSS, i, d->a);
            cross_glyph(g, tx, ty, !d->vert, T->ink);
        }
    }
}

/* the dividers under their buttons: only the buttons of the popup take input and the
 * catch-all leaves the gaps free, so a tap (closes) or a drag (resizes, the buttons
 * stay and follow) reaches the handle itself */
static void div_input(void)
{
    int gaps[4][4], btn[12][4], ng = 0, nb = 0;
    if (st.view == V_DIV) {
        for (int i = 0; i < st.ndv; i++) { gaps[ng][0] = st.dv[i].x; gaps[ng][1] = st.dv[i].y; gaps[ng][2] = st.dv[i].w; gaps[ng][3] = st.dv[i].h; ng++; }
        for (int i = 0; i < pop.nhit && nb < 12; i++) {
            const Hit *h = &pop.hit[i];
            if (h->act != A_DIV_SWAP && h->act != A_DIV_DIR && h->act != A_DIV_CROSS) continue;
            btn[nb][0] = (int)(h->x * S); btn[nb][1] = (int)(h->y * S); btn[nb][2] = (int)(h->w * S); btn[nb][3] = (int)(h->h * S);
            nb++;
        }
    }
    be_grab_holes(gaps, ng);
    be_pop_input(btn, nb);
}

static void view_pop(Gc *g)
{
    switch (st.view) {
    case V_QS: view_qs(g); break;
    case V_WS: view_ov(g); break;
    case V_NOTIF: view_notif(g); break;
    case V_DIV: view_div(g); break;
    case V_PWR: view_power(g); break;
    }
    if (st.focus >= 0 && g->paint) {    /* the keyboard's ring: focusW thick, focusOff out */
        int k = 0;
        double o = T->focusOff + T->focusW / 2;     /* the stroke's centre line */
        for (int i = 0; i < pop.nhit; i++) {
            const Hit *h = &pop.hit[i];
            if (h->act == A_NONE) continue;
            if (k++ == st.focus) {
                ui_stroke_rrect(g, h->x - o, h->y - o, h->w + 2 * o, h->h + 2 * o, T->focusR - T->focusW / 2, T->focusW, T->ink, 0);
                break;
            }
        }
    }
}

/* ---- resizing: the snap rail (the dragged bar itself is all else: design
 * "Dragging the divider shows only the line") --------------------------------- */
static void view_rail(Gc *g)
{
    double top = st.dr_a0 / S, len = st.dr_alen / S, rx = LW - 10 - 6;
    const char *L[3] = { T->frac ? "⅓" : "1/3", T->frac ? "½" : "1/2", T->frac ? "⅔" : "2/3" };
    double f[3] = { 1 / 3.0, .5, 2 / 3.0 };
    bound(rx - 60, top + 16, 66, len - 32, 0);
    ui_rrect(g, rx, top + 16, 6, len - 32, 3, T->ink);
    for (int i = 0; i < 3; i++) {
        double y = top + f[i] * len, th, tw = ui_text_w(g, &T->snapFont, L[i], &th);
        ui_fill_rect(g, rx - 10 - tw - 6, y - th / 2, tw + 6, th, T->screenBg);
        ui_text(g, &T->snapFont, L[i], rx - 13, y - th / 2, 2, 0, T->ink, NULL);
        ui_fill_rect(g, rx, y - .75, 6, 1.5, T->screenBg);
    }
}

/* ============================================================================
 * input
 * ========================================================================== */
static void render_pop(void)
{
    if (st.view == V_IDLE) { surf_hide(&pop); return; }
    surf_render(&pop, view_pop);
    if (!pop.grabbed && pop.mapped) {
        /* everything to the popup: a tap outside closes it, the bar still works */
        if (be_grab_pointer(&pop))
            pop.grabbed = 1;
        else LOG("pointer grab failed");
    }
}

static void render_bar(void) { surf_render(&bar, view_bar); }
static void notices_changed(void) { render_bar(); if (st.view == V_NOTIF) render_pop(); }
static void render_all(void) { render_bar(); if (st.view != V_IDLE) render_pop(); }


static double refresh_due, press_long_due;

/* the bar's gestures. The backend reports when the finger really goes down and
 * up (ev_raw) besides the press and release: a raw press starts a gesture (seq), the bar
 * acts at most once per gesture, and a workspace button acts only at the raw
 * lift -- HOLD_MS after a raw press still down, a gesture that pressed a
 * workspace button is a hold: the workspaces open, no tap follows. */
static double ws_hold_due;
/* the shutdown screen (spec 009, see shutdown_screen) */
static struct {
    int on;                             /* the overlay is up: nothing else is drawn or taken */
    int phase;                          /* 1 wait for the frame, 2 settle, 3 refresh, 0 done */
    int presented, held;
    double due, t0;                     /* t0: the request */
    char line[160];
} sd;

/* ---- the volume after a volume key (spec 034): a card low on the screen that takes no input,
 * only on a display the kernel drives (e-ink would redraw for every press) ------ */
#define VOLUME_MS 1500
static void view_volume(Gc *g)
{
    double w = fmin(320, LW - 32), h = 56, x = (LW - w) / 2, y = LH - h - 72, m = 2, cy = y + h / 2;
    for (int i = 0; i < T->card.nring; i++) {
        const Ring *r = &T->card.ring[i];
        m = fmax(m, fmax(fabs(r->x), fabs(r->y)) + fabs(r->spread) + 2);
    }
    bound(x, y, w, h, m);
    ui_box(g, x, y, w, h, &T->card);
    ui_icon(g, st.mute || !st.vol ? "audio-volume-muted-symbolic" : "audio-volume-high-symbolic", 22, x + 30, cy, T->ink);
    char v[16];
    snprintf(v, sizeof v, "%d", st.vol);
    double th;
    ui_text_w(g, &T->numFont, v, &th);
    ui_text(g, &T->numFont, v, x + w - 18, cy - th / 2, 2, 0, st.mute ? T->sub : T->ink, NULL);
    double bx = x + 54, bw = w - 54 - 66;
    Box gr = { .bg = T->grooveBg, .r = { T->grooveR, T->grooveR, T->grooveR, T->grooveR }, .nring = T->ngrooveRing };
    memcpy(gr.ring, T->grooveRing, sizeof T->grooveRing);
    ui_box(g, bx, cy - T->grooveH / 2, bw, T->grooveH, &gr);
    if (!st.mute && st.vol) ui_rrect(g, bx, cy - T->fillH / 2, bw * fmin(st.vol, 100) / 100.0, T->fillH, T->grooveR, T->accent);
}
static void volume_show(void)
{
    /* quick settings have the slider; the shutdown screen is the last thing shown */
    if (!display_selflit() || !st.vol_ok || st.view == V_QS || sd.on) return;
    if (!osd.mapped) be_surf_passthrough(&osd);
    surf_render(&osd, view_volume);
    vk.until = now_ms() + VOLUME_MS;
}
static void volume_key(void)
{
    double t = now_ms();
    if (vk.ask && t - vk.asked < 1000) { vk.ask = 2; return; }     /* asked again when that answer is here */
    vk.ask = 1;
    vk.asked = t;
    query_vol();
}

static struct {
    int raw, down, held, pending;   /* raw: raw events arrive; pending: a workspace tap waits for the lift */
    unsigned seq, acted, ws;        /* the gesture; the last one the bar acted in; the last to press a ws button */
    Hit tap;
    double tap_x;
} gest;

/* the front light as power.conf / glassine-powerd's schedule have it now (others
 * change it: glassine-settings, glassine-powerd's managed light, a brightness key) */
static void light_read(void)
{
    lamp_find();
    st.selflit = display_selflit();
    int br = conf_get(POWER_CONF, "light_br", -1), ct = conf_get(POWER_CONF, "light_ct", 12);
    if (br < 0) br = st.lamp == LAMP_ONE ? lamp_br() : 0;       /* nothing saved: as it is */
    st.br_max = st.lamp == LAMP_BRCT ? read_int(lamp_path("onyx_bl_br", "max_brightness"), 28) : 28;
    st.ct_max = st.lamp == LAMP_BRCT ? read_int(lamp_path("onyx_bl_ct", "max_brightness"), 24) : 24;
    st.light = (int)lround(br * 10.0 / st.br_max) * 10;
    st.warm = (int)lround(ct * 10.0 / st.ct_max) * 10;
    st.sched[0] = conf_get(LIGHT_RUN, "b", -1);
    st.sched[1] = conf_get(LIGHT_RUN, "w", -1);
    st.managed = conf_get(POWER_CONF, "light_managed", 0) && st.sched[0] >= 0 && st.sched[1] >= 0;
    st.off[0] = conf_get(POWER_CONF, "light_b_off", 0);
    st.off[1] = conf_get(POWER_CONF, "light_w_off", 0);
    if (st.managed) light_managed_now();
}

/* "light up|down|warmer|cooler" (the brightness keys): one 10 % step
 * of what the quick settings' slider shows, saved as a slider tap saves it (a
 * managed light: the user's offset from the schedule, which glassine-powerd follows) */
static void light_step(const char *how)
{
    int i = !strcmp(how, "warmer") || !strcmp(how, "cooler");
    int d = !strcmp(how, "up") || !strcmp(how, "warmer") ? 10 : !strcmp(how, "down") || !strcmp(how, "cooler") ? -10 : 0;
    if (!d) return;
    light_read();
    if (!st.lamp || (i && !lamp_warm())) { LOG("light %s: not on this device", how); return; }
    if (st.managed) {
        int o = st.off[i] + d;
        st.off[i] = o < -50 ? -50 : o > 50 ? 50 : o;
        char c[16];
        snprintf(c, sizeof c, "%d", st.off[i]);
        conf_set(POWER_CONF, i ? "light_w_off" : "light_b_off", c);
        light_managed_now();
        light_hw((int)lround(st.light * st.br_max / 100.0), (int)lround(st.warm * st.ct_max / 100.0));
    } else {
        int *v = i ? &st.warm : &st.light;
        *v = *v + d < 0 ? 0 : *v + d > 100 ? 100 : *v + d;
        if (st.selflit && st.light < LIGHT_FLOOR) st.light = LIGHT_FLOOR;
        set_light((int)lround(st.light * st.br_max / 100.0), (int)lround(st.warm * st.ct_max / 100.0));
    }
    LOG("light %s: %d %% warmth %d %%%s", how, st.light, st.warm, st.managed ? " (managed)" : "");
    if (st.view == V_QS) render_pop();
}

static void bar_lower(void);

static void set_view(int v)
{
    if (v == st.view) v = V_IDLE;       /* the bar buttons toggle */
    if (v == V_WS && !pop.mapped) be_snap_fresh();  /* the visible screen's still, before the popup covers it */
    if (pop.grabbed) { be_ungrab_pointer(); pop.grabbed = 0; }
    st.view = v;
    st.opening = -1;
    if (v != V_WS) st.mv = 0, st.ov_page = -1;
    st.focus = -1;
    if (v == V_QS) {
        light_read();
        eink_range(&st.rlo, &st.rhi);
        rot_read();
        st.bt = bt_on();
        st.sound = st.bt_ok || has_soundcard();
        query_wifi();
        query_vol();
    }
    if (v == V_PWR) { query_pwr_into(); query_restart(); }
    if (v == V_WS || v == V_DIV) be_read_desktop();
    LOG("view %d", v);
    if (v == V_IDLE && bar_up && now_ms() >= bar_up_due) bar_lower();  /* the raised bar's popup closed after its 5 s */
    render_bar();
    render_pop();
    div_input();
    if (v != V_IDLE) be_grab_keyboard(&pop);   /* Escape, Tab, Enter (a keyboard's; the panel has none) */
    else be_ungrab_keyboard();
}

/* run `cmd` detached (as run(cmd, NULL)); returns the pid of the sh that runs
 * it (it execs a single command: then that is the app's pid), 0 if unknown */
/* Launch boost (opt-in until measured and felt): /etc/glassine/launch-boost
 * holds "MIN MS", e.g. "1024 2500". The launched process starts with
 * uclamp.min MIN (inherited by its threads and children, so schedutil picks a
 * high OPP for the whole start instead of ramping up), and MS ms later a
 * helper resets it on every task of the process tree. Absent or unreadable:
 * no boost. The launch time to compare is the placeholder's "closed (N s)" in
 * the log (sway). */
#define LAUNCH_BOOST "/etc/glassine/launch-boost"
struct glassine_sched_attr {
    uint32_t size, sched_policy;
    uint64_t sched_flags;
    int32_t sched_nice;
    uint32_t sched_priority;
    uint64_t sched_runtime, sched_deadline, sched_period;
    uint32_t sched_util_min, sched_util_max;
};

static int set_umin(pid_t tid, int v)          /* policy and priority kept; -1 = reset */
{
    struct glassine_sched_attr a = { .size = sizeof a };
    a.sched_flags = 0x08 | 0x10 | 0x20;         /* KEEP_POLICY | KEEP_PARAMS | UTIL_CLAMP_MIN */
    a.sched_util_min = v < 0 ? (uint32_t)-1 : (uint32_t)(v > 1024 ? 1024 : v);
    return syscall(SYS_sched_setattr, tid, &a, 0);
}

static pid_t ppid_of(pid_t p)
{
    char path[48], b[512];
    snprintf(path, sizeof path, "/proc/%d/stat", (int)p);
    FILE *f = fopen(path, "r");
    if (!f) return 0;
    size_t n = fread(b, 1, sizeof b - 1, f);
    fclose(f);
    b[n] = 0;
    char *q = strrchr(b, ')');              /* comm may hold spaces */
    int pp = 0;
    return q && sscanf(q + 1, " %*c %d", &pp) == 1 ? pp : 0;
}

/* the boost off again on root and all its descendants' threads; twice, for a
 * child forked during the first walk. Returns the tasks reset. */
static int unboost_tree(pid_t root)
{
    int n = 0;
    for (int pass = 0; pass < 2; pass++) {
        DIR *d = opendir("/proc");
        struct dirent *e;
        while (d && (e = readdir(d))) {
            pid_t p = atoi(e->d_name), q = p;
            if (p <= 1) continue;
            for (int k = 0; q > 1 && q != root && k < 64; k++) q = ppid_of(q);
            if (q != root) continue;
            char tp[48];
            snprintf(tp, sizeof tp, "/proc/%d/task", (int)p);
            DIR *t = opendir(tp);
            struct dirent *te;
            while (t && (te = readdir(t)))
                if (atoi(te->d_name) > 0 && !set_umin(atoi(te->d_name), -1) && !pass) n++;
            if (t) closedir(t);
        }
        if (d) closedir(d);
    }
    return n;
}

/* starts argv as the app ID (its desktop id), detached; its pid (0: unknown). Through
 * glassine-app-run where that is installed ($GLASSINE_APP_RUN: another one): the app runs in a
 * group of its own, named after its id, which the session's services know it by (the app model,
 * GlassineOS/docs decision 0019). The pid is the app's all the same: the helper becomes it */
#define APP_RUN "/usr/bin/glassine-app-run"
static pid_t run_launch(const char *id, char **argv)
{
    app_env();
    const char *ar = getenv("GLASSINE_APP_RUN");
    if (!ar || !*ar) ar = APP_RUN;
    char **wrapped = NULL;
    if (!access(ar, X_OK)) {
        guint n = g_strv_length(argv);
        wrapped = g_new0(char *, n + 3);
        wrapped[0] = (char *)ar;
        wrapped[1] = (char *)id;
        memcpy(wrapped + 2, argv, n * sizeof *argv);
    }
    if (verbose) {
        gchar *j = g_strjoinv("\" \"", argv);
        LOG("run: \"%s\"", j);
        g_free(j);
    }
    int bmin = 0, bms = 0;
    FILE *bf = fopen(LAUNCH_BOOST, "r");
    if (bf) {
        if (fscanf(bf, "%d %d", &bmin, &bms) != 2 || bmin <= 0 || bms <= 0) bmin = 0;
        fclose(bf);
    }
    if (bmin) LOG("launch boost: uclamp.min %d for %d ms", bmin, bms);
    int pf[2];
    if (pipe2(pf, O_CLOEXEC)) pf[0] = pf[1] = -1;   /* started all the same, its pid unknown */
    int ef[2];                              /* the exec's errno, closed by a good exec (O_CLOEXEC) */
    if (pipe2(ef, O_CLOEXEC)) ef[0] = ef[1] = -1;
    pid_t p = fork(), g = 0;
    if (p == 0) {
        setsid();
        pid_t c = fork();
        if (c == 0) {
            int fd = open("/dev/null", O_RDWR);
            dup2(fd, 0); dup2(fd, 1);
            for (int i = 3; i < 256; i++) if (i != ef[1]) close(i);
            if (bmin && set_umin(0, bmin)) bmin = 0;
            if (wrapped) execv(ar, wrapped);    /* (not there after all: started without it) */
            execvp(argv[0], argv);          /* never a shell: a file name stays one word (FR-046) */
            int e = errno;
            if (ef[1] >= 0 && write(ef[1], &e, sizeof e) != sizeof e) {}
            _exit(127);
        }
        if (pf[1] >= 0 && write(pf[1], &c, sizeof c) != sizeof c) {}
        if (ef[1] >= 0) {                   /* a failed exec says why, in the shell's log (stderr) */
            int e = 0;
            close(ef[1]);
            if (c > 0 && read(ef[0], &e, sizeof e) == sizeof e) {
                fprintf(stderr, "glassine-shell: launch: can't run \"%s\": %s\n", argv[0], strerror(e));
                c = -1;                     /* (no boost helper for a process that never ran) */
            }
        }
        if (bmin && c > 0 && fork() == 0) {     /* the helper: reparented when we exit */
            for (int i = 0; i < 256; i++) close(i);
            struct timespec ts = { bms / 1000, (bms % 1000) * 1000000L };
            nanosleep(&ts, NULL);
            unboost_tree(c);
            _exit(0);
        }
        _exit(0);
    }
    if (pf[1] >= 0) close(pf[1]);
    if (ef[0] >= 0) { close(ef[0]); close(ef[1]); }
    if (p > 0) {
        if (pf[0] < 0 || read(pf[0], &g, sizeof g) != sizeof g) g = 0;
        waitpid(p, NULL, 0);
    }
    if (pf[0] >= 0) close(pf[0]);
    g_free(wrapped);
    return g > 0 ? g : 0;
}

/* a launch placeholder's tile (device px): the app's icon and name, at once
 * at the tap; the app takes the tile over when it maps (glassine-swayd) */
void ev_placeholder_draw(cairo_t *cr, int w, int h, double f, const App *a)
{
    Gc g = { cr, 1, T };
    cairo_save(cr);
    cairo_scale(cr, f, f);
    double lw = w / f, lh = h / f, th = 0;
    ui_fill_rect(&g, 0, 0, lw, lh, T->screenBg);
    double cy = lh / 2 - 30;
    if (!ui_icon(&g, a->icon, 64, lw / 2, cy, T->ink)) ui_icon(&g, cat_icon(a->cat), 64, lw / 2, cy, T->ink);
    ui_text_w(&g, &T->headFont, a->name, &th);
    ui_text(&g, &T->headFont, a->name, lw / 2, cy + 48, 1, lw - 40, T->ink, NULL);
    ui_text(&g, &T->lbl, _("starting …"), lw / 2, cy + 48 + th + 8, 1, lw - 40, T->sub, NULL);
    cairo_restore(cr);
}

/* the words of an Exec line with ARG (NULL: none) where a field code for files or URLs (%f %F
 * %u %U) stands, else appended; the other field codes give nothing. Quoting as the desktop
 * entry spec has it. NULL: no words (err set) */
static char **exec_words(const char *exec, const char *arg, GError **err)
{
    GString *s = g_string_new("");
    int used = 0;
    for (const char *p = exec; *p; p++) {
        if (*p != '%') { g_string_append_c(s, *p); continue; }
        if (!p[1]) break;
        p++;
        if (*p == '%') g_string_append_c(s, '%');
        else if (strchr("fFuU", *p) && arg && !used) {
            gchar *q = g_shell_quote(arg);
            g_string_append(s, q);
            g_free(q);
            used = 1;
        }
    }
    if (arg && !used) {
        gchar *q = g_shell_quote(arg);
        g_string_append_c(s, ' ');
        g_string_append(s, q);
        g_free(q);
    }
    gchar **argv = NULL;
    if (!g_shell_parse_argv(s->str, NULL, &argv, err)) argv = NULL;
    g_string_free(s, TRUE);
    return argv;
}

/* the app's command line (its desktop entry's Exec, in a terminal if it asks for one) with ARG
 * where the entry wants a file, the words going to execvp, never to a shell. The program is the
 * entry's own: an Exec whose first word is a field code (or empty) with a file would make the
 * file the command, so it is refused. NULL: no command line (logged, "refused") */
static char **launch_argv(const App *a, const char *arg)
{
    GError *err = NULL;
    char **argv = exec_words(a->exec, arg, &err);
    char **bare = argv && arg ? exec_words(a->exec, NULL, NULL) : NULL;     /* without ARG: the program the entry names */
    const char *why = NULL;
    if (!argv) why = err ? err->message : "empty";
    else if (arg && (!bare || strcmp(bare[0], argv[0]))) why = "no program word before the field code";
    if (why) {
        fprintf(stderr, "glassine-shell: launch %s: refused: its Exec line can't be run (%s)\n", a->id, why);
        g_strfreev(argv);
        argv = NULL;
    }
    g_clear_error(&err);
    g_strfreev(bare);
    if (argv && a->terminal) {          /* foot runs the words after it as the command */
        guint n = g_strv_length(argv);
        char **t = g_new0(char *, n + 2);
        t[0] = g_strdup("foot");
        for (guint i = 0; i < n; i++) t[i + 1] = argv[i];
        g_free(argv);
        argv = t;
    }
    return argv;
}

/* why ARG can't go to the app (NULL: it can): Settings takes the name of a page it opens on, every
 * other app an absolute path of a regular file that is there (FR-045, FR-047). The page names are
 * Settings' own (settings/app.py: TOPICS, START, START_ALIAS; test/settings/files.py checks that
 * these lists are the same): a tab or sub-page, an alias, a tab's section as "power#2", or the page of
 * one app, "app:" and its desktop id (letters, digits and . _ + -, up to 200; an app Settings doesn't
 * list opens the Apps list) */
#define SETTINGS_ID "org.glassine.Settings"   /* its desktop entry's name = its app id; the window says glassine-settings */
static const char *const SETTINGS_TABS[] = { /* TOPICS */
    "eink", "apps", "power", "appearance", "pen", "wifi", "sound", "light", "bt", "accounts", "keyboard", "gestures", "time",
    "language", "storage", "about", NULL };
static const char *const SETTINGS_SUBS[] = { /* START without TOPICS */
    "packages", "pkg-updates", "pkg-changes", "origins", "render-apps", "light-range", "time-zone", "bt-add", "developer", NULL };
static const char *const SETTINGS_ALIAS[][2] = { /* START_ALIAS */
    { "network", "wifi" }, { "bluetooth", "bt" }, { "display", "eink" }, { "clock", "time" }, { "locale", "language" },
    { "updates", "pkg-updates" }, { NULL, NULL } };

static int in_list(const char *const *l, const char *w, size_t n)
{
    for (; *l; l++) if (strlen(*l) == n && !strncmp(*l, w, n)) return 1;
    return 0;
}

static int settings_page_ok(const char *arg)
{
    size_t n = strlen(arg);
    if (!strncmp(arg, "app:", 4)) {      /* an app's page: "app:" and its desktop id (Home's Configure) */
        const char *id = arg + 4;
        size_t k = strlen(id);
        if (!k || k > 200 || !isalnum((unsigned char)id[0])) return 0;
        for (const char *p = id; *p; p++)
            if (!isalnum((unsigned char)*p) && !strchr("._+-", *p)) return 0;
        return 1;
    }
    if (!n || n > 64 || !isalnum((unsigned char)arg[0])) return 0;
    for (const char *p = arg; *p; p++)
        if (!isalnum((unsigned char)*p) && !strchr("-_#", *p)) return 0;
    const char *h = strchr(arg, '#');
    size_t bn = h ? (size_t)(h - arg) : n;
    const char *base = arg;
    char mapped[65];
    for (int i = 0; SETTINGS_ALIAS[i][0]; i++)
        if (strlen(SETTINGS_ALIAS[i][0]) == bn && !strncmp(arg, SETTINGS_ALIAS[i][0], bn)) {
            snprintf(mapped, sizeof mapped, "%s", SETTINGS_ALIAS[i][1]);
            base = mapped; bn = strlen(mapped);
        }
    int topic = in_list(SETTINGS_TABS, base, bn);
    if (!topic && !in_list(SETTINGS_SUBS, base, bn)) return 0;
    if (!h) return 1;                   /* a section: only of a tab, and its number */
    if (!topic || !h[1]) return 0;
    for (const char *p = h + 1; *p; p++) if (!isdigit((unsigned char)*p)) return 0;
    return 1;
}

static const char *launch_arg_bad(const App *a, const char *arg)
{
    if (!strcmp(a->id, SETTINGS_ID)) return settings_page_ok(arg) ? NULL : "not a Settings page";
    struct stat sb;
    if (arg[0] != '/') return "not an absolute path";
    if (stat(arg, &sb)) return "no such file";
    if (!S_ISREG(sb.st_mode)) return "not a regular file";
    return NULL;
}

/* starts argv (the app's command line, launch_argv's) and puts a's placeholder where "next"
 * said; frees argv */
/* the placeholder of a launch with a place of its own waits for glassine-swayd's word ("placed")
 * that sway knows the place, so it opens there at its size (spec 030); 300 ms at the most */
static struct { int on, pid; App app; guint t; } ph_next;
static void placed(void)
{
    if (!ph_next.on) return;
    if (ph_next.t) g_source_remove(ph_next.t);
    ph_next.on = 0;
    ph_next.t = 0;
    be_placeholder(&ph_next.app, ph_next.pid);
}
static gboolean placed_late(gpointer u)
{
    (void)u;
    LOG("launch: glassine-swayd said nothing about the place");
    ph_next.t = 0;
    placed();
    return G_SOURCE_REMOVE;
}

static void launch_run(App *a, char **argv, int wait)
{
    int pid = run_launch(a->id, argv);
    placed();                           /* (one still waiting) */
    if (wait) {
        ph_next.on = 1;
        ph_next.pid = pid;
        ph_next.app = *a;
        ph_next.t = g_timeout_add(300, placed_late, NULL);
    } else be_placeholder(a, pid);
    g_strfreev(argv);
    /* recent: this one first */
    char p[512], l[128], buf[4096];
    state_path(p, sizeof p, ".local/state", "recent");
    size_t k = snprintf(buf, sizeof buf, "%s\n", a->id);
    FILE *f = fopen(p, "r");
    int cnt = 1;
    while (f && fgets(l, sizeof l, f) && cnt < 16) {
        l[strcspn(l, "\n")] = 0;
        if (!strcmp(l, a->id) || !l[0]) continue;
        k += snprintf(buf + k, sizeof buf - k, "%s\n", l);
        cnt++;
    }
    if (f) fclose(f);
    f = fopen(p, "w");
    if (f) { fputs(buf, f); fclose(f); }
}

/* started and without a window yet: a second tap meanwhile starts no second copy (FR-049) */
static int starting(const App *a)
{
    if (!(ph_next.on && !strcmp(ph_next.app.id, a->id)) && !be_starting(a->id)) return 0;
    LOG("%s: still starting, not started again", a->id);
    return 1;
}

static void launch_app(App *a, const char *arg)
{
    char **argv = launch_argv(a, arg);
    if (argv) launch_run(a, argv, 0);
}

/* where the next new window goes, told to glassine-swayd before the app starts
 * (its launch placeholder takes it): the empty screen under Home if there is
 * one, else where (new: a screen of its own after this one, here: beside the
 * apps on this one; NULL: as glassine-swayd places it) */
static int focus_window_of(App *a);

static void launch_where(App *a, const char *where, const char *arg)
{
    /* runs once: one copy, whatever the app itself does with a second start (the entry's key
     * promises one window, not that a second process hands over and exits: Circles opened a
     * second window). Nothing to hand over: its window, or the start under way, is the answer */
    if (a->single && !arg && (focus_window_of(a) || starting(a))) return;
    /* the command line first: one that can't be made starts nothing and leaves glassine-swayd's
     * "next" alone (FR-047; it stays armed for 10 s and would take another app's window) */
    char **argv = launch_argv(a, arg);
    if (!argv) return;
    /* its running copy may be frozen (hidden for long): many apps hand a second
     * start to the running one over D-Bus (GApplication without SingleMainWindow
     * too), and a frozen one never answers, so the start hangs. Thaw it first */
    be_read_desktop();
    for (int k = 0; k < ncl; k++) if (app_of(cl[k].w) == a) be_thaw(cl[k].w);
    /* runs once and is open, with an argument (FR-049): the new process hands it to the
     * running one and exits, so no "next" and no placeholder (it would hold an empty screen): run
     * it all the same, then go to the window it has */
    if (a->single && focus_window_of(a)) {
        run_launch(a->id, argv);
        g_strfreev(argv);
        LOG("launch %s: runs once and has a window: focused, no new place", a->id);
        return;
    }
    int wait = 1;
    if (st.home_vis && st.hole > 0) tile_cmd("next hole");
    else if (where && (!strcmp(where, "new") || !strcmp(where, "here"))) tile_cmd("next %s", where);
    else wait = 0;
    launch_run(a, argv, wait);
}

/* Home shown or hidden (spec 001 FR-030, FR-031): glassine-swayd owns it */
static void home_toggle(void)
{
    if (st.view != V_IDLE) set_view(V_IDLE);
    tile_cmd("home toggle");
}

/* the screen button: Overview on or off (FR-003). Opening it leaves Home
 * (an empty screen under it goes); not while Home holds the only screen */
static void overview(void)
{
    if (st.view != V_WS) {
        be_read_desktop();
        if (st.home_vis && st.hole > 0 && ndesk <= 1) return;
        if (st.home_vis) tile_cmd("home hide");
    }
    st.mv = 0; st.ov_page = -1;
    set_view(V_WS);
}

/* a's window comes forward: one here first, then one on another screen, a
 * minimized one last (back here). Home over it goes. 0: a has no window */
static int focus_window_of(App *a)
{
    be_read_desktop();
    int best = -1, rank = 3;
    for (int k = 0; k < ncl; k++) {
        if (app_of(cl[k].w) != a) continue;
        int r = cl[k].desk == curdesk ? 0 : cl[k].desk >= 0 ? 1 : 2;
        if (r < rank) { rank = r; best = k; }
    }
    if (best < 0) return 0;
    LOG("%s: its window %lu is there", a->id, (unsigned long)cl[best].w);
    if (st.view != V_IDLE) set_view(V_IDLE);
    if (st.home_vis) tile_cmd("home hide");
    if (cl[best].desk < 0) { be_restore(cl[best].w); return 1; }
    if (cl[best].desk != curdesk) be_goto_desk(cl[best].desk);
    be_activate(cl[best].w);
    return 1;
}

/* an app that already has a window comes forward (minimized: back here)
 * instead of a second copy (KOReader ran twice on one book); else it starts */
/* where an app the person opens goes: glassine-settings > Appearance > Windows,
 * a screen of its own (the default; the file app-shared-workspace turns it off);
 * an empty current one is used as it is */
static const char *open_where(void)
{
    char shared[512];
    const char *home = getenv("HOME");
    snprintf(shared, sizeof shared, "%s/.config/glassine/app-shared-workspace", home ? home : "");
    be_read_desktop();
    int busy = 0;
    for (int k = 0; k < ncl; k++) if (cl[k].desk == curdesk) busy = 1;
    return access(shared, F_OK) && busy ? "new" : NULL;
}

static void open_app(App *a)
{
    if (focus_window_of(a) || starting(a)) return;
    launch_where(a, open_where(), NULL);
}

/* glassine-settings on PAGE (NULL: as it was) from the bar or quick settings: as a
 * drawer tap (open_where), so a first start gets its own screen when the setting
 * says so; a running one turns its page and comes forward (launch_where: it runs once) */
static void open_settings(const char *page)
{
    App *a = notice_app(SETTINGS_ID, "");
    if (a) { launch_where(a, open_where(), page); return; }
    char c[128];                        /* no desktop entry (a bare checkout): as before */
    snprintf(c, sizeof c, "/usr/bin/glassine-settings%s%s", page ? " " : "", page ? page : "");
    run(c, NULL);
    raise_settings();
}

/* a notice without a "default" action: bring its app forward (a window of
 * the app: its workspace + raise), or start it */
static void notice_raise(const char *entry, const char *app)
{
    App *a = notice_app(entry, app);
    be_read_desktop();
    for (int k = 0; k < ncl; k++) {
        App *ca = app_of(cl[k].w);
        if ((a && ca == a) || (app[0] && !strcasecmp(cl[k].name, app))) {
            if (cl[k].desk < 0) { be_restore(cl[k].w); return; }     /* minimized: back here */
            if (cl[k].desk != curdesk) be_goto_desk(cl[k].desk);
            be_activate(cl[k].w);
            return;
        }
    }
    if (a && !starting(a)) launch_app(a, NULL);
}

static void act(const Hit *h, double rx)
{
    LOG("act %d/%d", h->act, h->arg);
    switch (h->act) {
    case A_BAR_HOME:
        if (st.view != V_IDLE) set_view(V_IDLE);
        tile_cmd("home toggle");        /* glassine-swayd shows or hides it (and keeps an empty screen's rule) */
        break;
    case A_BAR_WS:
        if (st.view != V_IDLE) set_view(V_IDLE);
        if (h->arg != curdesk) be_goto_desk(h->arg);
        break;
    case A_BAR_NOTIF: set_view(V_NOTIF); break;
    case A_BAR_CHG:
        if (st.view != V_IDLE) set_view(V_IDLE);
        open_settings("packages");
        break;
    case A_BAR_DEV:
        if (st.view != V_IDLE) set_view(V_IDLE);
        open_settings("developer");
        break;
    case A_BAR_QS: set_view(V_QS); break;
    case A_BAR_KBD: run("/usr/bin/glassine-osk", NULL); break;
    case A_BAR_REFRESH:
        /* close first: the refresh should clean the screen without the popup */
        if (st.view != V_IDLE) set_view(V_IDLE);
        refresh_due = now_ms() + 250;
        break;
    case A_BACKDROP: set_view(V_IDLE); break;
    case A_QS_TITLE: {
        int i = 0;
        while (i < ui_nvoices && strcmp(ui_voices[i]->name, T->name)) i++;
        theme_set(ui_voices[(i + 1) % ui_nvoices]->name, 1);
        render_all();
        break;
    }
    case A_QS_TOGGLE:
        if (h->arg == 0) {
            st.wifi_busy = 1;
            run(st.wifi ? "nmcli radio wifi off" : "nmcli radio wifi on", wifi_set_done);
        } else if (h->arg == 1) {
            st.bt_busy = 1;
            char c[400];
            snprintf(c, sizeof c, "gdbus call --system --dest org.blueman.Mechanism --object-path /org/blueman/mechanism "
                     "--method org.blueman.Mechanism.SetRfkillState %s", bt_on() ? "false" : "true");
            run(c, bt_done);
        } else if (h->arg == 2) {
            st.mute = !st.mute;
            run("pactl set-sink-mute @DEFAULT_SINK@ toggle", vol_set_done);
        } else {
            set_view(V_IDLE);
            refresh_due = now_ms() + 250;
            return;
        }
        render_pop();
        break;
    case A_QS_SLIDER: {
        int v = (int)lround((rx - slider_geo[h->arg].x) / slider_geo[h->arg].w * 10) * 10;
        v = v < 0 ? 0 : v > 100 ? 100 : v;
        if (h->arg == 2) {
            st.vol = v;
            char c[96];
            snprintf(c, sizeof c, "pactl set-sink-volume @DEFAULT_SINK@ %d%%", v);
            run(c, vol_set_done);
        } else if (st.managed) {        /* the offset from the schedule, steps of 5 */
            int o = (int)lround(((rx - slider_geo[h->arg].x) / slider_geo[h->arg].w * 100 - 50) / 5) * 5;
            st.off[h->arg] = o < -50 ? -50 : o > 50 ? 50 : o;
            char c[16];
            snprintf(c, sizeof c, "%d", st.off[h->arg]);
            conf_set(POWER_CONF, h->arg ? "light_w_off" : "light_b_off", c);   /* glassine-powerd follows */
            light_managed_now();
            light_hw((int)lround(st.light * st.br_max / 100.0), (int)lround(st.warm * st.ct_max / 100.0));
        } else {
            if (h->arg == 0) st.light = st.selflit && v < LIGHT_FLOOR ? LIGHT_FLOOR : v; else st.warm = v;
            set_light((int)lround(st.light * st.br_max / 100.0), (int)lround(st.warm * st.ct_max / 100.0));
        }
        render_pop();
        break;
    }
    case A_QS_FLUID: if (h->arg != fluid_of(st.rhi)) set_fluid(h->arg); render_pop(); break;
    case A_QS_SETTINGS:
        st.opening = OPENING_ALL;
        st.opening_t = now_ms();
        open_settings(NULL);
        render_pop();
        break;
    case A_QS_SLABEL: break;             /* hold only */
    case A_QS_PWR: set_view(V_PWR); break;
    case A_P_CANCEL: set_view(V_IDLE); break;
    case A_P_ACT: {                     /* one tap: the popup is the confirmation */
        char c[128];
        set_view(V_IDLE);               /* first: Sleep's banner must not show the popup */
        snprintf(c, sizeof c, "doas /usr/sbin/glassine-power-root %s", PWR[h->arg].what);
        run(c, NULL);
        break;
    }
    case A_QS_ROT:
        if (h->arg == 4) {              /* Auto: off locks the turn it is at now */
            char v[8];
            st.rot_auto = !st.rot_auto;
            st.rot_lock = st.rot_cur;
            snprintf(v, sizeof v, "%d", st.rot_cur);
            rot_set(st.rot_auto ? "auto" : v);
        } else {
            char v[8];
            st.rot_auto = 0;
            st.rot_lock = h->arg * 90;
            snprintf(v, sizeof v, "%d", st.rot_lock);
            rot_set(v);
        }
        render_pop();
        break;
    case A_WS_GOTO: be_goto_desk(h->arg); set_view(V_IDLE); break;
    case A_WS_RESTORE: be_restore(h->win); set_view(V_IDLE); break;
    case A_BAR_OV: overview(); break;
    case A_BAR_CLOSE: if (h->win) be_close(h->win); break;
    case A_OV_X: set_view(V_IDLE); break;
    case A_OV_PICK: st.mv = h->win; st.ov_page = -1; render_pop(); break;
    case A_OV_CANCEL: st.mv = 0; st.ov_page = -1; render_pop(); break;
    case A_OV_PUT:
        tile_cmd("place %lx %lx %s", st.mv, h->win, SIDE_W[h->arg & 3]);
        st.mv = 0; st.ov_page = -1;
        render_pop();
        break;
    case A_OV_NEW: be_new_screen(st.mv, 0); st.mv = 0; st.ov_page = -1; render_pop(); break;
    case A_OV_CLOSEAPP: be_close(st.mv); st.mv = 0; st.ov_page = -1; render_pop(); break;
    case A_OV_FULL: tile_cmd("full %lx", st.mv); st.mv = 0; st.ov_page = -1; render_pop(); break;
    case A_SCR_PREV: case A_SCR_NEXT: {    /* the page follows the screen (FR-013) */
        int to = h->arg + (h->act == A_SCR_NEXT ? 1 : -1);
        tile_cmd("scrmove %d %d", h->arg + 1, h->act == A_SCR_NEXT ? 1 : -1);
        st.ov_page = to / ov_per;
        render_pop();
        break;
    }
    case A_SCR_CLOSE: tile_cmd("scrclose %d", h->arg + 1); break;
    case A_OV_PREV: case A_OV_NEXT: ov_turn_page(h->act == A_OV_NEXT ? 1 : -1); break;
    case A_N_CLEAR: notify_clear(); render_bar(); render_pop(); break;
    case A_N_DISMISS: notify_dismiss((unsigned)h->arg); render_bar(); render_pop(); break;
    case A_N_OPEN: {
        char entry[96] = "", app[64] = "";
        int def = 0;
        for (int i = 0; i < nnotes; i++)
            if (notes[i].id == (unsigned)h->arg) {
                def = notes[i].has_default;
                snprintf(entry, sizeof entry, "%s", notes[i].entry);
                snprintf(app, sizeof app, "%s", notes[i].app);
            }
        notify_invoke((unsigned)h->arg);
        set_view(V_IDLE);
        if (!def) notice_raise(entry, app);
        break;
    }
    case A_DIV_SWAP:                    /* the buttons stay: several swaps take one tap each */
        tile_cmd("%s %lx", st.dv[h->arg].level == 0 ? "swaphalves" : "swapin", h->win);
        break;
    case A_DIV_DIR: tile_cmd("direction %lx", h->win); break;
    case A_DIV_CROSS: tile_cmd("cross %lx", h->win); break;
    }
}

static const Hit *hit_at(Surf *s, double x, double y)
{
    if (!s->mapped) return NULL;
    for (int i = s->nhit - 1; i >= 0; i--) {
        const Hit *h = &s->hit[i];
        if (h->act != A_NONE && x >= h->tx && x < h->tx + h->tw && y >= h->ty && y < h->ty + h->th) return h;
    }
    return NULL;
}

/* glassine-settings is one window (a GApplication): a second start only turns its
 * page, and on Wayland it can't bring itself forward (no activation token), so
 * the shell does: its workspace + focus (minimized: back here). Not running: the
 * new window opens here anyway (a held drawer app didn't
 * reach the open Settings) */
static void raise_settings(void)
{
    be_read_desktop();
    for (int k = 0; k < ncl; k++) {
        const App *ap = app_of(cl[k].w);
        if (!ap || strcmp(ap->id, "org.glassine.Settings")) continue;
        if (cl[k].desk < 0) { be_restore(cl[k].w); return; }
        if (cl[k].desk != curdesk) be_goto_desk(cl[k].desk);
        be_activate(cl[k].w);
        return;
    }
}

/* a target held: a quick-settings toggle or
 * slider label (its settings app: the hint says so for a second, then the card
 * goes), a bar workspace button (the workspaces, no switch) */
static void held(int a, int arg)
{
    LOG("held %d/%d", a, arg);
    if (a == A_QS_TOGGLE || a == A_QS_SLABEL) {
        st.opening = a == A_QS_SLABEL ? 4 : arg;
        st.opening_t = now_ms();
        open_settings(SETTINGS[st.opening].page);
        press.s = NULL;             /* no inverted target: the hint is the feedback */
        render_pop();
    } else if (a == A_BAR_WS) {
        if (press.s == &bar) { press.s = NULL; if (barl.act == a) barl.until = now_ms() + BAR_LOOK_MS; render_bar(); }
        if (st.view != V_WS) set_view(V_WS);
    }
}

/* a right click (a mouse's right button) = a long press */
void ev_long_press(int rx_dev, int ry_dev)
{
    if (sd.on) return;
    double x = rx_dev / S, y = ry_dev / S;
    Surf *s = y < BH ? &bar : &pop;
    if (s == &pop && !pop.mapped) return;
    const Hit *h = hit_at(s, x, y);
    LOG("right click %.0f,%.0f %s: hit %d/%d", x, y, s == &bar ? "bar" : "pop", h ? h->act : -1, h ? h->arg : -1);
    if (!h) return;
    int a = h->act;
    if ((s == &pop && (a == A_QS_TOGGLE || a == A_QS_SLABEL)) || (s == &bar && a == A_BAR_WS)) held(a, h->arg);
}

static void bar_act(const Hit *c, double x)
{
    if (gest.raw && gest.acted == gest.seq) { LOG("bar: gesture %u already acted", gest.seq); return; }
    if (gest.raw && gest.down && c->act == A_BAR_WS) {     /* a tap or a hold: the lift decides */
        gest.tap = *c; gest.tap_x = x; gest.pending = 1;
        return;
    }
    gest.acted = gest.seq;
    act(c, x);
}

void ev_pointer(int down, int rx_dev, int ry_dev)
{
    if (sd.on) return;                  /* the shutdown screen takes all input: nothing happens */
    double x = rx_dev / S, y = ry_dev / S;
    Surf *s = y < BH ? &bar : &pop;
    const Hit *h = hit_at(s, x, y);
    static double sw_x, sw_y;           /* the overview: where the press was (a sideways swipe turns its page) */
    static int sw_on;
    if (down) { sw_x = x; sw_y = y; sw_on = st.view == V_WS && s == &pop; }
    else if (sw_on && st.view == V_WS && fabs(x - sw_x) > 90 && fabs(x - sw_x) > 2 * fabs(y - sw_y)) {
        sw_on = 0;
        press.s = NULL; press.down = 0; press_long_due = 0;
        LOG("overview: swipe %.0f", x - sw_x);
        ov_turn_page(x < sw_x ? 1 : -1);
        return;
    }
    if (down && s == &bar && bar_up) bar_up_due = now_ms() + BAR_UP_MS;    /* a touch on the raised bar */
    if (down) {
        LOG("press %.0f,%.0f %s: hit %d/%d t=%.0f", x, y, s == &bar ? "bar" : "pop", h ? h->act : -1, h ? h->arg : -1, now_ms());
        press.down = 1;
        if (!h && st.view != V_IDLE && s == &pop && !(x >= pop.x / S && x < (pop.x + pop.wd) / S &&
                                                      y >= pop.y / S && y < (pop.y + pop.ht) / S)) {
            press.s = NULL; press.act = A_BACKDROP; press.consumed = 0;
            return;
        }
        if (!h) { press.s = NULL; press.act = A_NONE; return; }
        press.s = s; press.act = h->act; press.arg = h->arg; press.win = h->win;
        press.x = h->x; press.y = h->y; press.w = h->w; press.h = h->h; press.consumed = 0;
        press.t = now_ms();
        press_long_due = h->act == A_QS_TOGGLE || h->act == A_QS_SLABEL ? press.t + HOLD_MS : 0;
        if (s == &bar && h->act == A_BAR_WS) gest.ws = gest.seq;
        barl.act = -1;
        if (s == &bar && bar_state(h->act) >= 0) { barl.act = h->act; barl.on = !bar_state(h->act); barl.until = 0; }
        if (h->act != A_QS_SLIDER && h->act != A_QS_SLABEL) {
            if (s == &bar) render_bar(); else render_pop();
        }
        return;
    }
    /* release */
    Surf *ps = press.s;
    int pact = press.act, parg = press.arg, consumed = press.consumed;
    WinId pwin = press.win;
    int wasdown = press.down;
    press.s = NULL;
    press.down = 0;
    press_long_due = 0;
    LOG("release %.0f,%.0f %s: hit %d/%d win %lx, pressed %d/%d win %lx%s", x, y, s == &bar ? "bar" : "pop",
        h ? h->act : -1, h ? h->arg : -1, h ? h->win : 0, pact, parg, pwin, consumed ? " consumed" : wasdown ? "" : " (no press)");
    if (ps == &bar && barl.act >= 0) {  /* a tap that shows or hides something keeps the look until that is there */
        if (h && !consumed && h->act == pact && h->arg == parg && h->win == pwin &&
            pact != A_BAR_REFRESH && pact != A_BAR_KBD && pact != A_BAR_CLOSE) barl.until = now_ms() + BAR_LOOK_MS;
        else barl.act = -1;
    }
    if (ps) { if (ps == &bar) render_bar(); else if (ps->mapped) render_pop(); }
    if (pact == A_BACKDROP) {
        if (!h && s == &pop && st.view != V_IDLE) set_view(V_IDLE);
        return;
    }
    if (!h || consumed || h->act != pact || h->arg != parg || h->win != pwin) return;
    Hit c = *h;
    if (s == &bar) bar_act(&c, x); else act(&c, x);
}

/* (the e-ink range slider was the only drag; its fluidity tiles are taps) */
void ev_motion(int rx_dev, int ry_dev) { (void)rx_dev; (void)ry_dev; }

void ev_raw(int down, int up)
{
    if (sd.on) return;
    gest.raw = 1;
    if (down && !gest.down) {
        gest.seq++; gest.down = 1; gest.held = 0; gest.pending = 0;
        ws_hold_due = now_ms() + HOLD_MS;
        LOG("gesture %u t=%.0f", gest.seq, now_ms());
    } else if (up && gest.down) {
        gest.down = 0;
        ws_hold_due = 0;
        LOG("gesture %u lift t=%.0f", gest.seq, now_ms());
        if (gest.pending && !gest.held) {
            gest.pending = 0;
            gest.acted = gest.seq;
            Hit c = gest.tap;
            act(&c, gest.tap_x);
        }
    }
}

static void ws_hold_check(void)
{
    ws_hold_due = 0;
    if (!gest.down || gest.ws != gest.seq) return;
    gest.held = 1; gest.pending = 0; gest.acted = gest.seq;
    held(A_BAR_WS, 0);
}

/* the popup's targets, for the keyboard */
static int focus_count(void)
{
    int k = 0;
    for (int i = 0; i < pop.nhit; i++) k += pop.hit[i].act != A_NONE;
    return k;
}
static const Hit *focus_hit(void)
{
    int k = 0;
    for (int i = 0; i < pop.nhit; i++)
        if (pop.hit[i].act != A_NONE && k++ == st.focus) return &pop.hit[i];
    return NULL;
}

void ev_key(int k, const char *b, int n)
{
    if (sd.on) return;
    if (st.view == V_IDLE) return;
    if (k == SK_ESC) {                  /* the top one: a move, then the panel (FR-050) */
        if (st.mv) { st.mv = 0; st.ov_page = -1; st.focus = -1; render_pop(); }
        else set_view(V_IDLE);
    } else if (k == SK_TAB || k == SK_BACKTAB) {
        int c = focus_count();
        if (!c) return;
        st.focus = k == SK_TAB ? (st.focus + 1) % c : st.focus <= 0 ? c - 1 : st.focus - 1;
        render_pop();
    } else if (k == SK_ENTER || (n == 1 && b[0] == ' ')) {
        const Hit *h = focus_hit();
        if (h) { Hit c = *h; act(&c, c.x + c.w / 2); }
    } else if (k == SK_LEFT || k == SK_RIGHT) {     /* a slider moves by its step */
        const Hit *h = focus_hit();
        if (!h || h->act != A_QS_SLIDER) return;
        int sv[3] = { st.light, st.warm, st.vol }, i = h->arg, man = i < 2 && st.managed;
        double w = slider_geo[i].w, x = slider_geo[i].x;
        double now = man ? 50 + st.off[i] : sv[i], stp = man ? 5 : 10, to = now + (k == SK_LEFT ? -stp : stp);
        Hit c = *h;
        act(&c, x + w * (to < 0 ? 0 : to > 100 ? 100 : to) / 100);
    }
}

static void bar_lower(void)
{
    if (!bar_up) return;
    bar_up = 0;
    be_bar_over(0);
    LOG("bar: back under the immersive app");
}

/* "bar show": over the current screen's immersive app (sway's fullscreen covers the
 * top layer) for BAR_UP_MS after the last touch on it; no immersive app: nothing */
static void bar_show(void)
{
    be_read_desktop();
    if (!be_immersive(curdesk)) { LOG("bar show: no immersive app on this screen: nothing to do"); return; }
    bar_up_due = now_ms() + BAR_UP_MS;
    if (!bar_up) { bar_up = 1; be_bar_over(1); }
    LOG("bar: over the immersive app for %d s", BAR_UP_MS / 1000);
    render_bar();
}

void ev_desktop(void)
{
    be_read_desktop();
    if (bar_up && !be_immersive(curdesk)) bar_lower();     /* it ended, or another screen */
    render_bar();
    if (st.view == V_WS) render_pop();
}

/* the bar's title (FR-005): a title that keeps changing (a page loading, a clock in
 * it) repaints the bar at most once a second -- each repaint is an e-ink update */
#define TITLE_MS 1000
static guint title_timer;
static double title_last;
static gboolean title_tick(gpointer u)
{
    (void)u;
    title_timer = 0;
    title_last = now_ms();
    render_bar();
    return G_SOURCE_REMOVE;
}
void ev_title(void)
{
    double t = now_ms();
    if (title_timer) return;            /* due already: it paints the latest */
    if (t - title_last >= TITLE_MS) { title_last = t; render_bar(); return; }
    title_timer = g_timeout_add((guint)(TITLE_MS - (t - title_last)) + 1, title_tick, NULL);
}

/* ============================================================================
 * the shutdown screen (spec 009)
 * ========================================================================== */
/* "shutdown-screen LINE" (glassine-shutdown-screen, as the system goes down): the
 * overlay -- a white page, the boot splash's mark and LINE beneath it -- above
 * everything, taking all input; from then on the shell takes no request and draws
 * nothing else. Once the compositor reports its first frame on screen, the screen
 * is held (display_hold), then the answer goes to $XDG_RUNTIME_DIR/glassine-shutdown-screen.shown:
 * "held" or "shown" (FR-009). */
#define SHUT_FRAME_MAX_MS 1500          /* no frame reported by then: shown, not held */

/* holding the screen (FR-010): on a display that keeps its picture (where the panel
 * daemon's control FIFO is), one full refresh of what is shown, then the panel paused;
 * elsewhere nothing. Separate writes: "pause" in the same read as "full" would win */
#define HOLD_SETTLE_MS 150              /* the frame on screen -> the panel daemon has it */
#define HOLD_REFRESH_MS 300             /* "full" -> its refresh has started ("pause" lets it finish) */


/* WHAT as a line in $XDG_RUNTIME_DIR/NAME, the answer to a request */
static void answer(const char *name, const char *what)
{
    const char *d = getenv("XDG_RUNTIME_DIR");
    char p[512], t[520];
    snprintf(p, sizeof p, "%s/%s", d && *d ? d : "/tmp", name);
    snprintf(t, sizeof t, "%s.tmp", p);
    FILE *f = fopen(t, "w");
    if (!f) return;
    fprintf(f, "%s\n", what);
    if (fclose(f) || rename(t, p)) unlink(t);
}

static void shut_answer(const char *what)
{
    answer("glassine-shutdown-screen.shown", what);
    fprintf(stderr, "glassine-shell: shutdown screen %s, %.0f ms after the request\n", what, now_ms() - sd.t0);
}

/* the mark's greys: the boot splash's (ink, highlight, pen on white) */
#define MARK_INK (26 / 255.0)
#define MARK_LEAF (208 / 255.0)

static void mark_rrect(cairo_t *cr, double x, double y, double w, double h, double r)
{
    cairo_new_sub_path(cr);
    cairo_arc(cr, x + w - r, y + r, r, -M_PI / 2, 0);
    cairo_arc(cr, x + w - r, y + h - r, r, 0, M_PI / 2);
    cairo_arc(cr, x + r, y + h - r, r, M_PI / 2, M_PI);
    cairo_arc(cr, x + r, y + r, r, M_PI, 3 * M_PI / 2);
    cairo_close_path(cr);
}

/* the GlassineOS mark (the boot splash's shapes, from the documentation site's logo) in
 * its 48-unit view box, drawn at unit px per unit from (ox, oy): a sheet's outline, a
 * second sheet turned 6 degrees over it, a pen stroke on that sheet */
static void mark(cairo_t *cr, double ox, double oy, double unit)
{
    cairo_save(cr);
    cairo_translate(cr, ox, oy);
    cairo_scale(cr, unit, unit);
    mark_rrect(cr, 2, 4, 30, 34, 5);    /* the sheet: x=2 y=4 30x34 rx 5, outline 2.5 wide */
    cairo_set_line_width(cr, 2.5);
    cairo_set_source_rgb(cr, MARK_INK, MARK_INK, MARK_INK);
    cairo_stroke(cr);
    cairo_translate(cr, 29, 27);        /* the leaf: x=14 y=10 30x34 rx 5, turned 6 degrees about (29, 27) */
    cairo_rotate(cr, 6 * M_PI / 180);
    cairo_translate(cr, -29, -27);
    mark_rrect(cr, 14, 10, 30, 34, 5);
    cairo_set_source_rgb(cr, MARK_LEAF, MARK_LEAF, MARK_LEAF);
    cairo_fill_preserve(cr);
    cairo_clip(cr);
    cairo_move_to(cr, 20, 30);          /* the pen stroke on the leaf, 3 wide, round ends */
    cairo_curve_to(cr, 26, 24, 30, 34, 38, 26);
    cairo_set_line_width(cr, 3);
    cairo_set_line_cap(cr, CAIRO_LINE_CAP_ROUND);
    cairo_set_source_rgb(cr, MARK_INK, MARK_INK, MARK_INK);
    cairo_stroke(cr);
    cairo_restore(cr);
}

/* the whole screen (logical px): white, the mark centred with its centre at 44 % of the
 * height, 41 % of the narrow side wide; the line beneath it in the heading font (FR-001) */
static void view_shut(Gc *g)
{
    bound(0, 0, LW, LH, 0);
    cairo_t *cr = g->cr;
    cairo_set_source_rgb(cr, 1, 1, 1);
    cairo_paint(cr);
    double unit = fmin(LW, LH) * 0.41 / 48.0;
    double ox = (LW - 48 * unit) / 2.0, oy = LH * 0.44 - 24 * unit;
    mark(cr, ox, oy, unit);
    if (!sd.line[0]) return;
    UiFont f = ui_font_px(&T->headFont, 30);
    /* beneath the mark (its view box ends at 48 units; the turned leaf a little lower) */
    ui_text(g, &f, sd.line, LW / 2, oy + 50 * unit + 40, 1, LW - 48, T->ink, NULL);
}

static void shutdown_screen(const char *line)
{
    if (sd.on) return;
    if (sp.mode) { sp.mode = NULL; sp.due = 0; surf_drop(&slp); }   /* (the overlay covers its place) */
    sd.on = 1;
    sd.t0 = now_ms();
    snprintf(sd.line, sizeof sd.line, "%s", line ? line : "");
    if (st.view != V_IDLE) set_view(V_IDLE);
    if (st.drag) { st.drag = 0; surf_hide(&rail); }
    refresh_due = press_long_due = ws_hold_due = 0;
    press.s = NULL; press.down = 0; barl.act = -1;
    run(be_osk_cmd(0), NULL);
    be_surf_frame(&shut, &sd.presented);
    surf_render(&shut, view_shut);
    be_grab_keyboard(&shut);            /* keys to it: they do nothing */
    sd.phase = 1;
    sd.due = now_ms() + SHUT_FRAME_MAX_MS;
    LOG("shutdown screen: \"%s\"", sd.line);
}

/* the steps after the overlay is up (main loop); returns the next due time, 0: none */
static double shutdown_step(double t)
{
    if (sd.phase == 1 && sd.presented) { sd.phase = 2; sd.due = t + HOLD_SETTLE_MS; }
    if (sd.phase == 1 && t >= sd.due) {
        sd.phase = 0;
        shut_answer("shown");           /* (no frame reported: nothing held, a late frame still shows) */
    }
    if (sd.phase == 2 && t >= sd.due) {
        if (access(EPDD_CTL, F_OK) == 0 && epdd("full\n")) { sd.phase = 3; sd.due = t + HOLD_REFRESH_MS; }
        else { sd.phase = 0; shut_answer("shown"); }    /* no panel control: the overlay alone */
    }
    if (sd.phase == 3 && t >= sd.due) {
        sd.phase = 0;
        sd.held = epdd("pause\n");
        shut_answer(sd.held ? "held" : "shown");
    }
    return sd.phase ? sd.due : 0;
}

/* ============================================================================
 * the sleep picture (spec 032)
 * ========================================================================== */
/* "sleep-picture sleep|hibernate|off" (glassine-sleep-picture, the sleep service's hook on
 * a panel the kernel drives): the sleep pill on a surface of its own over everything,
 * taking no input; while it is there the shell draws nothing else (frozen), so the panel
 * is not refreshed while the device goes down. The answer goes to
 * $XDG_RUNTIME_DIR/glassine-sleep-picture.shown: "shown" once the compositor reports the
 * frame on screen, "failed" when it doesn't in time, "off". */
#define SLEEP_ANSWER "glassine-sleep-picture.shown"
#define SLEEP_FRAME_MAX_MS 1500
/* a wake that never reaches the shell (the hook killed, the sleep service gone) must not
 * leave the pill and a still bar: after this long awake without a sleep, the pill goes by
 * itself (FR-015: why this long). GLASSINE_SLEEP_AWAKE_MS says another (host tests) */
#define SLEEP_AWAKE_MS 90000
#define SLEPT_MIN_MS 100                /* (less between the clocks: no sleep) */

static double awake_max(void)
{
    const char *e = getenv("GLASSINE_SLEEP_AWAKE_MS");
    return e && atoi(e) > 0 ? atoi(e) : SLEEP_AWAKE_MS;
}

/* the time the system has been suspended since it started: CLOCK_BOOTTIME counts it,
 * CLOCK_MONOTONIC doesn't. GLASSINE_SLEPT_FILE (host tests): milliseconds more, from a file */
static double slept_ms(void)
{
    struct timespec b, m;
    clock_gettime(CLOCK_BOOTTIME, &b);
    clock_gettime(CLOCK_MONOTONIC, &m);
    double v = (b.tv_sec - m.tv_sec) * 1e3 + (b.tv_nsec - m.tv_nsec) / 1e6, more = 0;
    const char *file = getenv("GLASSINE_SLEPT_FILE");
    FILE *f = file ? fopen(file, "r") : NULL;
    if (f) { if (fscanf(f, "%lf", &more) != 1) more = 0; fclose(f); }
    return v + more;
}

static void view_sleep(Gc *g)
{
    double box[4];
    if (pill_draw(g, sp.mode, LW, LH, sp.since, box) > PILL_MAX_H) return;
    double m = 2;                       /* the card's rings reach out of its box */
    for (int i = 0; i < g->t->card.nring; i++) {
        const Ring *r = &g->t->card.ring[i];
        m = fmax(m, fmax(fabs(r->x), fabs(r->y)) + fabs(r->spread) + 2);
    }
    bound(box[0], box[1], box[2], box[3], m);
}

/* everything that waited, drawn */
static void sleep_picture_off(void)
{
    sp.mode = NULL; sp.due = 0;
    surf_drop(&slp);
    refresh_due = press_long_due = ws_hold_due = 0;
    press.s = NULL; press.down = 0; barl.act = -1;
    read_status();
    render_bar();
    render_pop();
    if (!st.drag) surf_hide(&rail);
}

static void sleep_picture(const char *what)
{
    if (!strcmp(what, "off")) {
        if (sp.mode) sleep_picture_off();
        answer(SLEEP_ANSWER, "off");
        return;
    }
    const PillMode *m = pill_mode(what);
    if (!m || !strcmp(what, "resume")) { LOG("sleep-picture %s: unknown", what); return; }
    sp.awake = now_ms();                /* (asked again: the sleep service is there) */
    sp.slept = slept_ms();
    if (sp.mode == m) {                 /* up already: nothing to draw, and no frame would come */
        if (!sp.due) answer(SLEEP_ANSWER, sp.presented ? "shown" : "failed");
        return;
    }
    if (!sp.mode) pill_since(m, sp.since, sizeof sp.since);
    sp.mode = m;
    if (!slp.mapped) be_surf_passthrough(&slp);
    be_surf_frame(&slp, &sp.presented);
    surf_render(&slp, view_sleep);
    if (!slp.mapped) {                  /* no usable fonts */
        sleep_picture_off();
        answer(SLEEP_ANSWER, "failed");
        return;
    }
    sp.due = now_ms() + SLEEP_FRAME_MAX_MS;
}

/* while the pill is up (main loop): its frame reported or given up on; a sleep since the
 * last look starts the time awake again; too long awake, the pill goes as on "off" */
static void sleep_picture_step(double t)
{
    double slept = slept_ms();
    if (slept > sp.slept + SLEPT_MIN_MS) { sp.slept = slept; sp.awake = t; }
    else if (t - sp.awake >= awake_max()) {
        fprintf(stderr, "glassine-shell: sleep picture: no wake after %.0f s awake, taken away\n", (t - sp.awake) / 1000);
        sleep_picture_off();
        return;
    }
    if (!sp.due || (!sp.presented && t < sp.due)) return;
    sp.due = 0;
    answer(SLEEP_ANSWER, sp.presented ? "shown" : "failed");
    LOG("sleep picture %s", sp.presented ? "shown" : "not reported on screen");
}

/* when to look next: often enough to see a sleep soon after it */
static double sleep_picture_due(double t)
{
    double due = fmin(t + awake_max() / 10, sp.awake + awake_max());
    return sp.due ? fmin(due, sp.due) : due;
}

/* ============================================================================
 * requests
 * ========================================================================== */
static void request(char *msg, int len)
{
    char *w[16];
    int n = 0;
    msg[len] = 0;
    for (char *p = msg; n < 16 && p < msg + len; p += strlen(p) + 1) w[n++] = p;
    if (!n) return;
    if (sd.on) { LOG("request %s: the shutdown screen is up, ignored", w[0]); return; }
    LOG("request %s", w[0]);
    if (!strcmp(w[0], "shutdown-screen")) { shutdown_screen(n > 1 ? w[1] : ""); return; }
    if (!strcmp(w[0], "sleep-picture") && n > 1) { sleep_picture(w[1]); return; }
    if (!strcmp(w[0], "toggle") && n > 1) {
        /* "launcher": the sway session's gesture action of that name (Home replaced the launcher) */
        if (!strcmp(w[1], "home") || !strcmp(w[1], "launcher")) { home_toggle(); return; }
        if (!strcmp(w[1], "overview") || !strcmp(w[1], "workspaces")) { overview(); return; }
        int v = !strcmp(w[1], "quick") ? V_QS : !strcmp(w[1], "notices") ? V_NOTIF : !strcmp(w[1], "power") ? V_PWR : V_IDLE;
        set_view(v);
    } else if (!strcmp(w[0], "home")) {
        if (n == 1) { home_toggle(); return; }  /* the bar's button, the gesture */
        /* glassine-swayd: "home VISIBLE HOLE" on every change */
        st.home_vis = atoi(w[1]) != 0;
        st.hole = n > 2 ? atoi(w[2]) : 0;
        LOG("home %d hole %d", st.home_vis, st.hole);
        render_bar();
    } else if (!strcmp(w[0], "placed")) {
        placed();
    } else if (!strcmp(w[0], "bar") && n > 1 && !strcmp(w[1], "show")) {
        bar_show();
    } else if (!strcmp(w[0], "close")) {
        if (st.view != V_IDLE) set_view(V_IDLE);
    } else if (!strcmp(w[0], "theme") && n > 1) {
        theme_set(w[1], 1);
        render_all();
    } else if ((!strcmp(w[0], "divider-tap") || !strcmp(w[0], "dividers")) && n >= 2) {
        /* glassine-swayd: "N,ORIENT0" then "x,y,w,h,vert,level,a,b,pos" per divider
         * (level 0 main, 1/2 the inner line of half 0/1; pos: a fraction) */
        st.ndv = 0;
        sscanf(w[1], "%d,%d", &st.dv_n, &st.dv_o);
        for (int i = 2; i < n && st.ndv < 4; i++) {
            typeof(st.dv[0]) *d = &st.dv[st.ndv];
            d->pos = .5;
            if (sscanf(w[i], "%d,%d,%d,%d,%d,%d,%lx,%lx,%lf", &d->x, &d->y, &d->w, &d->h, &d->vert, &d->level, &d->a, &d->b, &d->pos) >= 8) {
                int x1 = swayd_dev(d->x + d->w), y1 = swayd_dev(d->y + d->h);
                d->x = swayd_dev(d->x); d->y = swayd_dev(d->y); d->w = x1 - d->x; d->h = y1 - d->y;
                st.ndv++;
            }
        }
        if (verbose) {                  /* the list as parsed: "LEVEL:A:B" per line (the host tests read it) */
            char dl[256] = "";
            size_t k = 0;
            for (int i = 0; i < st.ndv && k < sizeof dl; i++)
                k += snprintf(dl + k, sizeof dl - k, " %d:%lx:%lx", st.dv[i].level, (unsigned long)st.dv[i].a, (unsigned long)st.dv[i].b);
            LOG("%s %d,%d%s", w[0], st.dv_n, st.dv_o, dl);
        }
        if (w[0][7] == '-') { if (st.ndv) set_view(V_DIV); }    /* the tap: open, or (again) close */
        else if (st.view == V_DIV) { if (st.ndv) { render_pop(); div_input(); } else set_view(V_IDLE); }
    } else if (!strcmp(w[0], "change")) {    /* a system change: "change PID 3/12"; "change" alone: over */
        st.chg_pid = n >= 3 ? atoi(w[1]) : 0;
        snprintf(st.chg_label, sizeof st.chg_label, "%s", n >= 3 ? w[2] : "");
        render_bar();
    } else if (!strcmp(w[0], "drag") && n >= 7) {
        st.dr_vert = atoi(w[1]);
        st.dr_pos = swayd_dev(atoi(w[2])); st.dr_a0 = swayd_dev(atoi(w[3]));
        st.dr_alen = swayd_dev(atoi(w[3]) + atoi(w[4])) - st.dr_a0;
        st.dr_c0 = swayd_dev(atoi(w[5])); st.dr_clen = swayd_dev(atoi(w[5]) + atoi(w[6])) - st.dr_c0;
        if (st.dr_alen <= 0) return;
        if (st.view != V_IDLE && st.view != V_DIV) set_view(V_IDLE);    /* (the divider's buttons stay: a drag resizes) */
        if (!st.drag && !st.dr_vert) surf_render(&rail, view_rail);
        st.drag = 1;
    } else if (!strcmp(w[0], "devmode")) {   /* developer access was switched (glassine-settings) */
        read_status();
        render_bar();
    } else if (!strcmp(w[0], "locale")) {    /* the device's language changed (glassine-settings-root language) */
        locale_read();
        apps_dirty = 1;
        load_apps();
        be_read_desktop();
        surf_render(&rail, view_rail);
        render_bar();
        if (st.view != V_IDLE) render_pop();
    } else if (!strcmp(w[0], "status")) {    /* glassine-settings changed the time zone or 12/24 h: show it now */
        read_status();
        render_bar();
    } else if (!strcmp(w[0], "launch") && n > 1) {    /* "launch ID [new|here [ARG]]" (Home's taps) */
        App *a = notice_app(w[1], "");
        const char *where = n > 2 ? w[2] : NULL, *arg = n > 3 ? w[3] : NULL, *why = NULL;
        /* checked before "next" goes to glassine-swayd: a refused launch leaves it alone (FR-047) */
        if (!a) why = "no such app";
        else if (n > 4) why = "more than one argument";
        else if (arg && strcmp(where, "new") && strcmp(where, "here")) why = "the argument needs new or here before it";
        else if (arg) why = launch_arg_bad(a, arg);
        if (why) fprintf(stderr, "glassine-shell: launch %s%s%s: refused: %s\n", w[1], arg ? " " : "", arg ? arg : "", why);
        else launch_where(a, where, arg);
    } else if (!strcmp(w[0], "open") && n > 1) {    /* as a drawer tap: its window if there is one */
        App *a = notice_app(w[1], "");
        if (a) open_app(a);
        else LOG("open %s: no such app", w[1]);
    } else if (!strcmp(w[0], "light") && n > 1) {
        light_step(w[1]);
    } else if (!strcmp(w[0], "volume")) {    /* a volume key changed it */
        volume_key();
    } else if (!strcmp(w[0], "verbose")) {
        verbose = !verbose;
        fprintf(stderr, "glassine-shell: verbose %s\n", verbose ? "on" : "off");
    } else if (!strcmp(w[0], "dragend")) {
        st.drag = 0;
        surf_hide(&rail);
    }
}

static int sock_path(char *out, size_t n)
{
    const char *d = getenv("XDG_RUNTIME_DIR");
    return snprintf(out, n, "%s/glassine-shell", d && *d ? d : "/tmp") < (int)n;
}

static int send_request(int argc, char **argv)
{
    struct sockaddr_un a = { .sun_family = AF_UNIX };
    if (!sock_path(a.sun_path, sizeof a.sun_path)) return 1;
    char msg[4400];                     /* a launch's file: up to PATH_MAX */
    size_t n = 0;
    for (int i = 0; i < argc; i++) {
        size_t l = strlen(argv[i]) + 1;
        if (n + l > sizeof msg) return 1;
        memcpy(msg + n, argv[i], l);
        n += l;
    }
    int fd = socket(AF_UNIX, SOCK_DGRAM, 0);
    int r = sendto(fd, msg, n - 1, 0, (struct sockaddr *)&a, sizeof a) == (ssize_t)(n - 1) ? 0 : 1;
    if (r) fprintf(stderr, "glassine-shell: not running (%s)\n", a.sun_path);
    close(fd);
    return r;
}

/* ============================================================================
 * main
 * ========================================================================== */
static volatile sig_atomic_t quit;
static void on_term(int s) { (void)s; quit = 1; }

int main(int argc, char **argv)
{
    if (argc > 1 && !strcmp(argv[1], "theme") && argc > 2) {
        char p[512];
        state_path(p, sizeof p, ".config", "theme");
        FILE *f = fopen(p, "w");
        if (f) { fprintf(f, "%s\n", ui_voice_find(argv[2])->name); fclose(f); }
        send_request(2, argv + 1);
        return 0;
    }
    if (argc > 1 && (!strcmp(argv[1], "toggle") || !strcmp(argv[1], "close") || !strcmp(argv[1], "verbose") || !strcmp(argv[1], "home") ||
                     !strcmp(argv[1], "bar") ||
                     !strcmp(argv[1], "status") || !strcmp(argv[1], "locale") || !strcmp(argv[1], "devmode") || !strcmp(argv[1], "launch") || !strcmp(argv[1], "open") ||
                     !strcmp(argv[1], "light") || !strcmp(argv[1], "volume") || !strcmp(argv[1], "shutdown-screen") || !strcmp(argv[1], "sleep-picture")))
        return send_request(argc - 1, argv + 1);
    for (int i = 1; i < argc; i++) if (!strcmp(argv[i], "-v")) verbose = 1;

    i18n_load();
    bar.dock = 1;                       /* (be_init makes the bar's surface: its preferred scale) */
    if (!be_init()) return 1;
    LW = be_lw; LH = be_lh;             /* the layout fills the output's logical size (spec 012 FR-020) */
    char tp[512], tn[32] = "white";
    state_path(tp, sizeof tp, ".config", "theme");
    FILE *tf = fopen(tp, "r");
    if (tf) { if (fscanf(tf, "%31s", tn) != 1) snprintf(tn, sizeof tn, "white"); fclose(tf); }
    theme_set(tn, 0);
    size_watch();

    double t0 = now_ms();
    ui_draw_init();
    LOG("draw init %.0f ms", now_ms() - t0);

    struct sockaddr_un sa = { .sun_family = AF_UNIX };
    sock_path(sa.sun_path, sizeof sa.sun_path);
    unlink(sa.sun_path);
    int sfd = socket(AF_UNIX, SOCK_DGRAM | SOCK_CLOEXEC | SOCK_NONBLOCK, 0);
    if (bind(sfd, (struct sockaddr *)&sa, sizeof sa)) { perror("glassine-shell: bind"); return 1; }

    signal(SIGTERM, on_term);
    signal(SIGINT, on_term);
    signal(SIGPIPE, SIG_IGN);
    be_read_desktop();
    read_status();
    t0 = now_ms();
    render_bar();
    LOG("bar %.0f ms", now_ms() - t0);
    load_apps();
    query_pwr_into();
    notify_init(notices_changed);

    /* warm the caches (fonts of all popups, icons): the first tap is as fast as any */
    {
        cairo_surface_t *m = cairo_image_surface_create(CAIRO_FORMAT_ARGB32, 64, 64);
        cairo_t *cr = cairo_create(m);
        cairo_scale(cr, S, S);
        Gc g = { cr, 1, T };
        Surf dummy = { 0 };
        cur_s = &dummy; cur_g = &g;
        t0 = now_ms();
        for (int v = V_QS; v <= V_NOTIF; v++) { st.view = v; view_pop(&g); }
        st.view = V_IDLE;
        cairo_destroy(cr);
        cairo_surface_destroy(m);
        LOG("warm %.0f ms", now_ms() - t0);
    }

    GMainContext *gctx = g_main_context_default();
    g_main_context_acquire(gctx);
    double status_due = now_ms() + 30000;
    while (!quit) {
        be_dispatch();
        be_flush();
        if (sd.on) shutdown_step(now_ms());     /* (a frame callback just dispatched: on at once) */
        if (sp.mode) sleep_picture_step(now_ms());
        /* timers */
        double t = now_ms();
        time_t wall = time(NULL);
        double clock_due = t + (60 - wall % 60) * 1000.0 + 50;
        double due = status_due < clock_due ? status_due : clock_due;
        if (refresh_due && refresh_due < due) due = refresh_due;
        if (press_long_due && press_long_due < due) due = press_long_due;
        if (barl.act >= 0 && barl.until && barl.until < due) due = barl.until;
        if (st.opening >= 0 && st.opening_t + 1000 < due) due = st.opening_t + 1000;
        if (ws_hold_due && ws_hold_due < due) due = ws_hold_due;
        if (vk.until && vk.until < due) due = vk.until;
        if (bar_up && st.view == V_IDLE && bar_up_due < due) due = bar_up_due;     /* (a popup open: until it closes) */
        if (sd.on) due = sd.phase ? sd.due : t + 60000;    /* the shutdown screen: only its own steps */
        if (sp.mode) due = sleep_picture_due(t);           /* the sleep picture: the same */
        struct pollfd pf[11 + NGFD] = { { be_fd(), POLLIN, 0 }, { sfd, POLLIN, 0 }, { size_ino, POLLIN, 0 } };
        int np = 3, jix[8];
        for (int i = 0; i < 8; i++) if (jobs[i].pid) { pf[np] = (struct pollfd){ jobs[i].fd, POLLIN, 0 }; jix[np - 3] = i; np++; }
        int to = (int)(due - t);
        /* GLib's default context (GDBus: the notification server) in the same poll */
        GPollFD gfd[NGFD];
        gint gprio, gto;
        g_main_context_prepare(gctx, &gprio);
        int ng = g_main_context_query(gctx, gprio, &gto, gfd, NGFD);
        if (ng > NGFD) ng = NGFD;
        for (int i = 0; i < ng; i++) pf[np + i] = (struct pollfd){ gfd[i].fd, gfd[i].events, 0 };
        if (gto >= 0 && (to < 0 || gto < to)) to = gto;
        if (poll(pf, np + ng, to < 0 ? 0 : to) < 0 && errno != EINTR) break;
        for (int i = 0; i < ng; i++) gfd[i].revents = pf[np + i].revents;
        if (g_main_context_check(gctx, gprio, gfd, ng)) g_main_context_dispatch(gctx);
        t = now_ms();
        if (pf[1].revents & POLLIN) {
            char m[4500];
            int l;
            while ((l = recv(sfd, m, sizeof m - 1, 0)) > 0) request(m, l);
        }
        if ((pf[2].revents & POLLIN) && size_event() && !sd.on) render_all();
        for (int i = 3; i < np; i++) {
            if (!pf[i].revents) continue;
            struct job *j = &jobs[jix[i - 3]];
            int l = read(j->fd, j->buf + j->len, sizeof j->buf - 1 - j->len);
            if (l > 0) { j->len += l; if (j->len < (int)sizeof j->buf - 1) continue; }
            j->buf[j->len] = 0;
            close(j->fd);
            waitpid(j->pid, NULL, 0);
            JobDone d = j->done;
            char out[1024];
            memcpy(out, j->buf, j->len + 1);
            j->pid = 0;
            d(out);
        }
        while (waitpid(-1, NULL, WNOHANG) > 0) ;
        if (sd.on) { shutdown_step(t); continue; }
        if (sp.mode) { sleep_picture_step(t); continue; }
        if (refresh_due && t >= refresh_due) { refresh_due = 0; epdd("full\n"); }
        if (barl.act >= 0 && barl.until && t >= barl.until) { barl.act = -1; render_bar(); }     /* (nothing came of the tap) */
        if (press_long_due && t >= press_long_due && press.s == &pop &&
            (press.act == A_QS_TOGGLE || press.act == A_QS_SLABEL)) {
            press_long_due = 0;
            press.consumed = 1;
            held(press.act, press.arg);
        }
        if (st.opening >= 0 && t >= st.opening_t + 1000) set_view(V_IDLE);
        if (ws_hold_due && t >= ws_hold_due) ws_hold_check();
        if (vk.until && t >= vk.until) { vk.until = 0; surf_hide(&osd); }
        if (bar_up && st.view == V_IDLE && t >= bar_up_due) { bar_lower(); render_bar(); }
        if (t >= status_due || wall % 60 == 0 || strcmp(st.clock, "") == 0) {
            char old[sizeof st.clock];
            int ob = st.batt, oc = st.charging, ow = st.wifi_lvl, od = st.devmode;
            memcpy(old, st.clock, sizeof old);
            read_status();
            if (t >= status_due) status_due = t + 30000;
            if (strcmp(old, st.clock) || ob != st.batt || oc != st.charging || ow != st.wifi_lvl || od != st.devmode) render_bar();
        }
    }
    unlink(sa.sun_path);
    return 0;
}
