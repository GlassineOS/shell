/* glassine-swayd — the window model of the sway session. Runs as the user, started by the sway config.
 *
 * tiling a workspace's tiled app windows (floating ones -- dialogs --
 * and a fullscreen workspace aside), in their order (the newest
 * first; "swap" changes it):
 * 1: the whole workspace
 * 2: top half / bottom half
 * 3: one half whole, the other split across (the whole one
 * first or last: "split"; a new third window comes first)
 * 4: quarters: the first two on top, the other two below
 * Two levels: the first | the rest (4: the first two |
 * the other two); each level stacked or side by side ("orient",
 * remembered per workspace; default stacked, then side by side).
 * With 3-4 the inner splits are always across the outer one.
 * Each line has its own position (spec 001 FR-021): r between
 * the halves, ri[0] and ri[1] inside half 0 and half 1 (Keep.frac;
 * a 2x2 screen's inner lines line up only when equal). Rebuilt whenever a workspace's
 * windows change, in one sway command list (one transaction:
 * one panel update).
 * workspaces at most APPS_PER_WS tiled app windows each: one beyond that
 * moves to the first workspace with room, or a new one, and the
 * view follows it. Sway drops an empty workspace it is not on;
 * the ones behind are renumbered down (numbered ones only): no
 * gaps.
 * dialogs an app's floating windows (the same pid; the app_id may differ) stay
 * on the screen of its tiled ones: when swayd moves a tiled window to
 * another workspace, the app's floating windows there go along; one
 * left on a workspace without its app's tiled windows goes to the
 * one swayd moved last, else the focused one, else the newest. On
 * its map one reaching out of the work area (under the bar) is
 * placed inside it, centred (spec 001 FR-055/FR-056).
 * glassine-epdd-desktop window hints on its FIFO: "win X Y W H" for each area where a window on the
 * visible workspace appeared, went or moved, in portrait px
 * (turned back by glassine-rotd's /run/glassine-rotation);
 * "win new ..." (settle as after a MapNotify) for a new window
 * when GLASSINE_SWAYD_SETTLE=1 (sway maps a window with its first
 * frame and applies a retile atomically, so the settle wait is
 * off by default). Also the app list for its app profiles
 * ("apps"/"app"/"active", see app_list), and "moment start|close|switch"
 * when an app's window appeared or went or another workspace is
 * shown: the panel may take its full refresh there (moments()).
 * launch a placeholder (app_id glassine-placeholder, from glassine-shell at the
 * tap; title "glassine-ph PID ID...") holds a tile for an app that
 * is starting: tiled and counted like any window, so the layout
 * is final at the tap. The first new tiled window on its
 * workspace that matches (its pid has PID as an ancestor, or
 * its app id / class is one of the IDs) takes the placeholder's
 * place in the order; the placeholder is closed and left out
 * from then on (it closes asynchronously), so the app's map
 * moves nothing else.
 * handles a drag handle in each gap between the visible workspace's
 * tiles (swayd-handles.c; needs `gaps inner 20` + `gaps outer
 * -20` in the sway config), level 0 the main line, 1/2 the inner
 * line of half 0/1: drag = that line moves there (kept per
 * workspace across rebuilds; an inner line of a 2x2 screen snaps
 * to the other), tap = glassine-shell's divider buttons. The shell
 * gets "dividers N,ORIENT0 x,y,w,h,vert,level,a,b,pos ...".
 * Home an app (app_id: home_app) kept in the scratchpad, shown
 * floating over the work area under the bar. Empty screen (spec
 * 001 FR-040): the focused screen has no apps (the session starts
 * on one, its last window closes) -> the screen stays under Home; Home hidden any other way than by an app
 * opening there -> that screen goes (not the only one). The shell
 * gets "home VISIBLE HOLE" on every change.
 * size every output's scale is its interface factor (spec 012: its
 * density times the design pixel's length at its interface size),
 * published in $XDG_RUNTIME_DIR/glassine/output-scale; see size_apply
 * commands datagrams on $XDG_RUNTIME_DIR/glassine-swayd (glassine-shell's divider
 * buttons, the overview, Home):
 * swap HEXID HEXID the two windows trade places
 * swapin HEXID the two windows of its split half trade, ri mirrors
 * cross HEXID a 2x2 screen: the other axis runs through, every
 * window keeps its quarter (FR-023)
 * direction HEXID a 2-window screen: rows <-> side by side
 * full [HEXID] immersive (spec 001 FR-019) on or off: sway's own
 * fullscreen (the bar covered), the others tiled underneath; an
 * app that went fullscreen itself is immersive the same way. No
 * id: the focused one. A window still marked _glassine_full (the
 * old floating `full` of an earlier session) is made immersive.
 * Home shown on the screen ends it (FR-030), and so does an app's
 * dialog sway would hide under it (FR-064: popup_during_fullscreen
 * smart shows only the transient ones). An app whose desktop id
 * has a line "ID immersive" in ~/.config/glassine/app-modes opens
 * its new tiled windows immersive (FR-063; see app_modes)
 * scrmove N -1|1 screen N trades places with the one before/after
 * scrclose N every app on screen N closes, the screen goes (not the last)
 * home show|hide|toggle
 * next new|here|hole the next new window goes to a new screen after the
 * current one / beside the apps on the current one / into the
 * empty screen; used once, forgotten after 10 s. A sway with
 * glassine_next opens the window there itself (spec 030)
 * orient LEVEL 0|1 level 0 (the first | the rest) or 1
 * (the rest) stacked (0) / side by side (1)
 * swaphalves HEXID that window's screen: the halves trade places
 * place HEXID HEXID up|down|left|right the first window to that
 * side of the second, on the second's screen (its own too: worked
 * out without it; a move that changes nothing is refused)
 * turn HEXID the workspace of that window: both levels
 * the other way (the overview's Turn)
 * swapdir left|right|up|down the focused window trades places
 * with the tile next to it that way (the
 * keyboard's Super+Shift+arrows, keys.conf)
 * keyboard the on-screen keyboard comes up on a text field's focus
 * (hd_text_focus) unless a physical keyboard is attached (see
 * kbd_physical; re-checked on sway's input events).
 * osk im the keyboard is the input method (wvkbd --im): swayd gives its
 * own up and takes the focus from the keyboard:
 * osk focus 1 PURPOSE | osk focus 0 | osk changed
 * osk field 1|0 an app's own drawn text field (glassine-osk field show|hide):
 * the same rules as a focus (no keyboard with a physical one attached)
 * (a pen tap just before a focus: "glassine-osk show pen", the
 * keyboard's writing paper in an empty field; see pen_tapped)
 *
 * glassine-swayd [-v]
 * glassine-swayd COMMAND ARGS... send a command (above) to the running one
 * glassine-swayd --kbd-test INPUTS DEVICES (host test) the physical keyboards
 * of a get_inputs reply + /proc/bus/input/devices
 * glassine-swayd --size-test NAME KEY W_PX H_PX W_MM H_MM (host test) an output's
 * "DENSITY SOURCE PERCENT FACTOR" from the person's files (the size section)
 * glassine-swayd --dpi-scale [FACTOR] the text scale (GDK_DPI_SCALE) of whole-scale-only
 * apps on an output of FACTOR (none: the main output's in
 * ~/.cache/glassine/sway-output-scale.conf); prints nothing when it is 1
 */
#define _GNU_SOURCE
#include <ctype.h>
#include <dirent.h>
#include <linux/input.h>
#include <sys/ioctl.h>
#include <errno.h>
#include <fcntl.h>
#include <math.h>
#include <poll.h>
#include <signal.h>
#include <stdarg.h>
#include <spawn.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/un.h>
#include <time.h>
#include <unistd.h>
#include <sys/inotify.h>
#include <sys/stat.h>
#include <strings.h>
#include "glassine-popupd.h"
#include "wayland/sway-ipc.h"
#include "wayland/swayd-handles.h"
#include "wayland/swayd-size.h"
#include <glassine-ui.h>

#define APPS_PER_WS 4
/* The layout counts in units of half a logical px (U per logical px): sway's rects are
 * whole logical px whatever the output's scale, and so are the sizes it is given back.
 * (At scale 2 a unit is a device px.) Device px are worked out only for what leaves in
 * them: the panel daemon's hints (dev_rect) and the handles' buffers. */
#define U 2
#define GAP 40                          /* between tiles, units: sway `gaps inner 20` */
#define MIN_TILE 120                    /* a drag leaves each tile at least this, units */
#define MAXV 64
#define MAXWS 32
#define EPDD_CTL "/run/glassine-epdd-desktop.ctl"
#define SIPC_GET_INPUTS 100             /* (not in sway-ipc.h: only glassine-swayd asks) */
#define SIPC_EV_INPUT 0x80000015u

static int verbose, settle;
#define LOG(...) do { if (verbose) { fprintf(stderr, "glassine-swayd: " __VA_ARGS__); fputc('\n', stderr); } } while (0)
/* always (sway.log): what makes a handle do nothing, and the handles' use */
#define WARN(...) do { fprintf(stderr, "glassine-swayd: " __VA_ARGS__); fputc('\n', stderr); } while (0)

static int cmd_fd = -1, ev_fd = -1;
static long mono_ms(void);

/* ---- the tree ------------------------------------------------------------------ */
typedef struct {
    long id; int r[4]; int floating, fullscreen, focused, visible; char cls[128];
    long pid; long ph_pid; char ph_ids[192];    /* ph_pid: a launch placeholder for that pid */
    long took;                          /* the placeholder whose place sway gave it (its mark) */
} View;
#define PH_APP_ID "glassine-placeholder"
#define FULL_MARK "_glassine_full"      /* the old `full W` (W floated over the work area): made immersive (full_migrate) */
static long old_full[8];                /* views still carrying it (walk) */
static int nold_full;

/* Home: an app kept in the scratchpad, shown floating over the work area (under the bar,
 * never sway's fullscreen: that covers the bar). Its app_id: $GLASSINE_HOME_APP_ID, else
 * /etc/glassine/home-app, else glassine-home (any app can be the home) */
static char home_app[128] = "glassine-home";
static long home_id;                    /* its con_id, 0: not running */
static char home_on[64];                /* the workspace it is shown on, "": hidden */
static int home_r[4];                   /* where it is (device px) */
static int home_tiled;                  /* it mapped tiled (no rule moved it yet) */

static int has_mark(json_object *n, const char *m)
{
    json_object *a;
    if (!json_object_object_get_ex(n, "marks", &a)) return 0;
    for (size_t i = 0; i < json_object_array_length(a); i++)
        if (!strcmp(json_object_get_string(json_object_array_get_idx(a, i)), m)) return 1;
    return 0;
}

/* the number in the mark sway puts on a window that took its placeholder's place at its map
 * (GlassineOS/sway, glassine-first-picture), 0: none */
static long mark_for(json_object *n)
{
    json_object *a;
    long id = 0;
    if (!json_object_object_get_ex(n, "marks", &a)) return 0;
    for (size_t i = 0; i < json_object_array_length(a) && !id; i++)
        if (sscanf(json_object_get_string(json_object_array_get_idx(a, i)), "_glassine_for_%ld", &id) != 1) id = 0;
    return id;
}

static int is_home(json_object *n)
{
    const char *id = sj_str(n, "app_id");
    return id && !strcmp(id, home_app);
}
typedef struct {
    char name[64]; long num; int focused, visible;
    int r[4];                           /* the area windows get (without the bar) */
    View v[MAXV]; int nv;               /* tiled views, tree order */
    View f[MAXV]; int nf;               /* floating ones (dialogs) */
    int fullscreen;                     /* a view is in sway's fullscreen (immersive): no tiling */
    int out;                            /* its output: an index into outs, -1: unknown */
    long unwrap[16]; int nun;           /* the only child of a single-child container (build) */
} Ws;
static Ws ws[MAXWS];
static int nws;
static View vis[MAXV];                  /* all views on visible workspaces (hints) */
static int nvis;
static int area[4];                     /* the visible workspace's area */
static int rot_cw, out_w, out_h;        /* glassine-rotd's turn (clockwise, as sway's `transform`) and the
                                         * main output's size as it lies, device px: hints go out in portrait px */
/* the active outputs with their sizes (swayd-size.h); the main one's views get the hints */
static SzOut outs[SZ_MAXOUT];
static int nouts, main_out = -1;
static int out_named(const char *name)
{
    for (int i = 0; name && i < nouts; i++) if (!strcmp(outs[i].name, name)) return i;
    return -1;
}

/* the name glassine-epdd-desktop matches its app profiles against (eink.conf), lower case:
 * the app_id; XWayland windows: "class instance"; a Flatpak's ID is
 * appended (view_flatpak_id) */
static void view_class(json_object *n, char *c, size_t len)
{
    const char *id = sj_str(n, "app_id");
    json_object *wp;
    c[0] = 0;
    if (id && *id) snprintf(c, len, "%s", id);
    else if (json_object_object_get_ex(n, "window_properties", &wp)) {
        const char *cl = sj_str(wp, "class"), *in = sj_str(wp, "instance");
        snprintf(c, len, "%s %s", cl ? cl : "", in ? in : "");
    }
    for (char *p = c; *p; p++) {
        *p = tolower((unsigned char)*p);
        if (*p == '\n' || *p == '\r') *p = ' ';
    }
}

/* a Flatpak's ID as one more word of the class (lower case): its window's app_id
 * is often its own short name ("animatch"), while eink.conf lines from glassine-settings
 * name the desktop id (com.holypangolin.animatch). From the sandbox's
 * /.flatpak-info, cached by pid (the tree is read on every event). */
static void view_flatpak_id(long pid, char *c, size_t len)
{
    static struct { long pid; char id[96]; } cache[32];
    static int next;
    if (pid <= 0) return;
    int k = -1;
    for (int i = 0; i < 32; i++) if (cache[i].pid == pid) k = i;
    if (k < 0) {
        k = next; next = (next + 1) % 32;
        cache[k].pid = pid;
        cache[k].id[0] = 0;
        char path[64], line[160];
        snprintf(path, sizeof path, "/proc/%ld/root/.flatpak-info", pid);
        FILE *f = fopen(path, "r");
        if (f) {
            while (fgets(line, sizeof line, f))
                if (!strncmp(line, "name=", 5)) {
                    line[strcspn(line, "\r\n")] = 0;
                    snprintf(cache[k].id, sizeof cache[k].id, "%s", line + 5);
                    for (char *q = cache[k].id; *q; q++) *q = *q == ' ' ? '_' : tolower((unsigned char)*q);
                    break;
                }
            fclose(f);
        }
    }
    const char *id = cache[k].id;
    if (!*id || !strcmp(c, id)) return;
    size_t l = strlen(c);
    if (l + 1 + strlen(id) < len) snprintf(c + l, len - l, "%s%s", l ? " " : "", id);
}

/* a placeholder's title "glassine-ph PID ID..." */
static void ph_title(json_object *n, View *v)
{
    const char *t = sj_str(n, "name");
    int off = 0;
    if (t && sscanf(t, "glassine-ph %ld %n", &v->ph_pid, &off) >= 1 && off > 0) {
        snprintf(v->ph_ids, sizeof v->ph_ids, " %s ", t + off);
        for (char *q = v->ph_ids; *q; q++) *q = tolower((unsigned char)*q);
    }
    if (v->ph_pid <= 0) v->ph_pid = -1;     /* no pid: it matches by id only */
}

/* placeholders in the scratchpad: their app has just mapped (ph_arm's rule) */
static View scr_ph[8];
static int nscr_ph;

static void scratch_walk(json_object *n)
{
    json_object *a;
    if (!json_object_object_get_ex(n, "floating_nodes", &a)) return;
    for (size_t i = 0; i < json_object_array_length(a); i++) {
        json_object *e = json_object_array_get_idx(a, i);
        if (sj_str(e, "shell") && is_home(e)) { home_id = sj_int(e, "id", 0); continue; }
        if (!sj_str(e, "shell") || nscr_ph >= 8) continue;
        View v = { .id = sj_int(e, "id", 0), .pid = sj_int(e, "pid", 0) };
        view_class(e, v.cls, sizeof v.cls);
        if (strcmp(v.cls, PH_APP_ID)) continue;
        ph_title(e, &v);
        scr_ph[nscr_ph++] = v;
    }
}

static void walk(json_object *n, Ws *w, int floating)
{
    const char *type = sj_str(n, "type");
    if (type && !strcmp(type, "workspace")) {
        const char *nm = sj_str(n, "name");
        if (nm && !strcmp(nm, "__i3_scratch")) { scratch_walk(n); return; }
        if (!nm || !strncmp(nm, "__", 2) || nws >= MAXWS) return;
        w = &ws[nws++];
        memset(w, 0, sizeof *w);
        snprintf(w->name, sizeof w->name, "%s", nm);
        w->num = sj_int(n, "num", -1);
        w->out = out_named(sj_str(n, "output"));
        sj_rect(n, "rect", U, w->r);
    }
    if (w && sj_str(n, "shell") && is_home(n)) {    /* Home: none of the layout's */
        home_id = sj_int(n, "id", 0);
        if (!floating) { home_tiled = 1; return; }
        snprintf(home_on, sizeof home_on, "%s", w->name);
        sj_rect(n, "rect", U, home_r);
        View v = { .id = home_id, .floating = 1 };
        sj_rect(n, "rect", U, v.r);
        v.focused = sj_bool(n, "focused");
        view_class(n, v.cls, sizeof v.cls);
        if (w->nf < MAXV) w->f[w->nf++] = v;        /* (the hints and the app list see it) */
        return;
    }
    if (w && sj_str(n, "shell")) {      /* a view */
        View v = { .id = sj_int(n, "id", 0), .floating = floating, .fullscreen = sj_int(n, "fullscreen_mode", 0) != 0,
                   .visible = sj_bool(n, "visible") };
        if (has_mark(n, FULL_MARK) && nold_full < 8) old_full[nold_full++] = v.id;
        sj_rect(n, "rect", U, v.r);
        v.focused = sj_bool(n, "focused");
        view_class(n, v.cls, sizeof v.cls);
        v.pid = sj_int(n, "pid", 0);
        view_flatpak_id(v.pid, v.cls, sizeof v.cls);
        if (!strcmp(v.cls, PH_APP_ID)) ph_title(n, &v);
        v.took = mark_for(n);
        if (v.fullscreen) w->fullscreen = 1;
        if (!floating && w->nv < MAXV) w->v[w->nv++] = v;
        if (floating && w->nf < MAXV) w->f[w->nf++] = v;
        return;
    }
    json_object *a;
    if (json_object_object_get_ex(n, "nodes", &a)) {
        if (w && !floating && type && !strcmp(type, "con") && json_object_array_length(a) == 1 && w->nun < 16)
            w->unwrap[w->nun++] = sj_int(json_object_array_get_idx(a, 0), "id", 0);
        for (size_t i = 0; i < json_object_array_length(a); i++) walk(json_object_array_get_idx(a, i), w, floating);
    }
    if (json_object_object_get_ex(n, "floating_nodes", &a))
        for (size_t i = 0; i < json_object_array_length(a); i++) walk(json_object_array_get_idx(a, i), w, 1);
}

/* which workspaces are visible / focused: GET_WORKSPACES (the tree has no
 * "visible" on workspaces) */
static struct { char name[64]; int visible, focused; } wsflags[MAXWS];
static int nwsflags;

/* placeholders already replaced: closed but maybe still in the tree */
static long ph_dead[16];
static int nph_dead;

static void ph_filter(void)
{
    int k = 0;
    for (int d = 0; d < nph_dead; d++) {
        int found = 0;
        for (int i = 0; i < nws; i++) {
            Ws *w = &ws[i];
            for (int a = 0; a < w->nv; a++)
                if (w->v[a].id == ph_dead[d]) { memmove(&w->v[a], &w->v[a + 1], (w->nv - a - 1) * sizeof *w->v); w->nv--; a--; found = 1; }
            for (int a = 0; a < w->nf; a++)
                if (w->f[a].id == ph_dead[d]) { memmove(&w->f[a], &w->f[a + 1], (w->nf - a - 1) * sizeof *w->f); w->nf--; a--; found = 1; }
        }
        for (int a = 0; a < nscr_ph; a++)
            if (scr_ph[a].id == ph_dead[d]) { memmove(&scr_ph[a], &scr_ph[a + 1], (nscr_ph - a - 1) * sizeof *scr_ph); nscr_ph--; a--; found = 1; }
        if (found) ph_dead[k++] = ph_dead[d];   /* gone from the tree: forgotten */
    }
    nph_dead = k;
}

/* sway's active outputs into outs. plan: each one's size worked out anew (sz_plan: the
 * files are read); else an output keeps what was worked out for it before */
static void read_outputs(int plan)
{
    static SzOut was[SZ_MAXOUT];
    int nwas = nouts;
    memcpy(was, outs, sizeof was);
    json_object *o = sipc_call(cmd_fd, SIPC_GET_OUTPUTS, NULL);
    nouts = 0;
    for (size_t i = 0; o && i < json_object_array_length(o) && nouts < SZ_MAXOUT; i++) {
        json_object *e = json_object_array_get_idx(o, i), *v;
        if (!sj_bool(e, "active") || !sj_str(e, "name")) continue;
        SzOut *z = &outs[nouts++];
        memset(z, 0, sizeof *z);
        snprintf(z->name, sizeof z->name, "%s", sj_str(e, "name"));
        ui_output_key(sj_str(e, "make"), sj_str(e, "model"), sj_str(e, "serial"), z->name, z->key, sizeof z->key);
        z->scale = json_object_object_get_ex(e, "scale", &v) ? json_object_get_double(v) : 1;
        if (!(z->scale > 0)) z->scale = 1;
        if (json_object_object_get_ex(e, "current_mode", &v)) { z->w_px = sj_int(v, "width", 0); z->h_px = sj_int(v, "height", 0); }
        const char *tr = sj_str(e, "transform");
        z->turned = tr && (strstr(tr, "90") || strstr(tr, "270"));
        if (json_object_object_get_ex(e, "rect", &v)) {
            z->lx = sj_int(v, "x", 0); z->ly = sj_int(v, "y", 0);
            z->lw = sj_int(v, "width", 0); z->lh = sj_int(v, "height", 0);
        }
        int mw = 0, mh = 0, known = 0;
        if (hd_output_mm(z->name, &mw, &mh)) { z->w_mm = mw; z->h_mm = mh; }
        for (int k = 0; k < nwas && !plan && !known; k++)
            if (!strcmp(was[k].name, z->name) && was[k].w_px == z->w_px && was[k].h_px == z->h_px && was[k].want > 0) {
                z->density = was[k].density; z->source = was[k].source; z->percent = was[k].percent; z->want = was[k].want;
                known = 1;
            }
        if (!known) sz_plan(z, NULL, NULL, NULL);
    }
    json_object_put(o);
    main_out = sz_main(outs, nouts);
    out_w = out_h = 0;
    if (main_out >= 0) {
        const SzOut *z = &outs[main_out];
        out_w = z->turned ? z->h_px : z->w_px;
        out_h = z->turned ? z->w_px : z->h_px;
    }
}

static int read_tree(void)
{
    read_outputs(0);
    rot_cw = 0;
    FILE *rf = fopen("/run/glassine-rotation", "r");
    if (rf) { if (fscanf(rf, "%d", &rot_cw) != 1) rot_cw = 0; fclose(rf); }
    json_object *wj = sipc_call(cmd_fd, SIPC_GET_WORKSPACES, NULL);
    if (!wj) return 0;
    nwsflags = 0;
    for (size_t i = 0; i < json_object_array_length(wj) && nwsflags < MAXWS; i++) {
        json_object *e = json_object_array_get_idx(wj, i);
        snprintf(wsflags[nwsflags].name, sizeof wsflags[0].name, "%s", sj_str(e, "name") ? sj_str(e, "name") : "");
        wsflags[nwsflags].visible = sj_bool(e, "visible");
        wsflags[nwsflags].focused = sj_bool(e, "focused");
        nwsflags++;
    }
    json_object_put(wj);
    json_object *t = sipc_call(cmd_fd, SIPC_GET_TREE, NULL);
    static int tree_bad;
    if (!t) {
        if (!tree_bad++) WARN("sway's tree unreadable (lost, or not JSON): handles and tiling stall");
        return 0;
    }
    if (tree_bad) WARN("sway's tree readable again (after %d failed reads)", tree_bad);
    tree_bad = 0;
    nws = 0;
    nscr_ph = 0;
    home_id = 0; home_on[0] = 0; home_tiled = 0;
    nold_full = 0;
    walk(t, NULL, 0);
    for (int i = 0; i < nws; i++)
        for (int k = 0; k < nwsflags; k++)
            if (!strcmp(ws[i].name, wsflags[k].name)) { ws[i].visible = wsflags[k].visible; ws[i].focused = wsflags[k].focused; }
    ph_filter();
    nvis = 0;                           /* stacking order: tiled, floating, fullscreen */
    for (int i = 0; i < nws; i++) {
        if (!ws[i].visible || (main_out >= 0 && ws[i].out != main_out)) continue;
        memcpy(area, ws[i].r, sizeof area);
        for (int k = 0; k < ws[i].nv && nvis < MAXV; k++) if (!ws[i].v[k].fullscreen) vis[nvis++] = ws[i].v[k];
        for (int k = 0; k < ws[i].nf && nvis < MAXV; k++) if (!ws[i].f[k].fullscreen) vis[nvis++] = ws[i].f[k];
        for (int k = 0; k < ws[i].nv && nvis < MAXV; k++) if (ws[i].v[k].fullscreen) vis[nvis++] = ws[i].v[k];
        for (int k = 0; k < ws[i].nf && nvis < MAXV; k++) if (ws[i].f[k].fullscreen) vis[nvis++] = ws[i].f[k];
    }
    json_object_put(t);
    return 1;
}

static Ws *ws_of_view(long id, int *idx)
{
    for (int i = 0; i < nws; i++)
        for (int k = 0; k < ws[i].nv; k++)
            if (ws[i].v[k].id == id) { if (idx) *idx = k; return &ws[i]; }
    return NULL;
}

/* ---- commands ---------------------------------------------------------------------- */
static char cbuf[8192];
static size_t clen;

static void cadd(const char *fmt, ...)
{
    va_list ap;
    va_start(ap, fmt);
    if (clen) clen += snprintf(cbuf + clen, sizeof cbuf - clen, "; ");
    if (clen < sizeof cbuf) clen += vsnprintf(cbuf + clen, sizeof cbuf - clen, fmt, ap);
    va_end(ap);
}

static void crun(void)
{
    if (!clen) return;
    if (clen >= sizeof cbuf) { LOG("command list too long, dropped"); clen = 0; return; }
    LOG("sway: %s", cbuf);
    json_object *j = sipc_call(cmd_fd, SIPC_COMMAND, cbuf);
    for (size_t i = 0; j && i < json_object_array_length(j); i++) {
        json_object *e = json_object_array_get_idx(j, i), *err;
        if (!sj_bool(e, "success") && json_object_object_get_ex(e, "error", &err)) LOG("sway: %s", json_object_get_string(err));
    }
    json_object_put(j);
    clen = 0;
}

/* ---- what we keep per workspace ----------------------------------------------------- */
typedef struct {
    char name[64]; long order[MAXV]; int n; int orient[2]; int built;
    double frac[3];                     /* the lines' positions, as dragged (0: the middle): [0] r, between
                                         * the halves (half 0's share); [1] ri[0], inside half 0; [2] ri[1],
                                         * inside half 1 (the first window's share of its half) */
    int split;                          /* 3 windows: 1 = v0 | v1 v2, 0 = v0 v1 | v2 */
} Keep;
static Keep keep[MAXWS];
static int nkeep;

static Keep *keep_of(const char *name)
{
    for (int i = 0; i < nkeep; i++) if (!strcmp(keep[i].name, name)) return &keep[i];
    if (nkeep >= MAXWS) return NULL;
    Keep *k = &keep[nkeep++];
    memset(k, 0, sizeof *k);
    snprintf(k->name, sizeof k->name, "%s", name);
    k->orient[1] = 1;                   /* the rest side by side */
    k->split = 1;
    return k;
}

/* what we keep of workspaces sway dropped goes: a later rename to the same name
 * would otherwise find the old one first (and its layout) */
static void keep_prune(void)
{
    int o = 0;
    for (int j = 0; j < nkeep; j++) {
        int live = 0;
        for (int i = 0; i < nws; i++) if (!strcmp(ws[i].name, keep[j].name)) live = 1;
        if (live) keep[o++] = keep[j];
    }
    nkeep = o;
}

/* the empty screen under Home (spec 001 FR-040), "": none; and where the next new
 * window goes (`next`): mode n(ew)/h(ere)/o (hole), 0: nowhere special, from the
 * screen next_ws, armed at next_ms */
static char hole[64];
static char next_mode, next_ws[64];
static long next_ms;
#define NEXT_MS 10000
/* a screen sway was told to open the next window on (glassine_next) that is not there yet */
static long held_num, held_ms;

/* a workspace's name changes (sway's rename in the same command list): what we keep follows it */
static void ws_renamed(const char *from, const char *to)
{
    for (int j = 0; j < nkeep; j++) if (!strcmp(keep[j].name, from)) snprintf(keep[j].name, sizeof keep[j].name, "%s", to);
    if (!strcmp(hole, from)) snprintf(hole, sizeof hole, "%s", to);
    if (!strcmp(next_ws, from)) snprintf(next_ws, sizeof next_ws, "%s", to);
}

/* the halves (design shell.divider): g[half][i], gn[half] windows; returns the halves */
static int keep_groups(const Keep *k, long g[2][2], int gn[2])
{
    const long *v = k->order;
    gn[0] = gn[1] = 0;
    if (k->n <= 0) return 0;
    if (k->n == 1) { g[0][0] = v[0]; gn[0] = 1; return 1; }
    int first = k->n == 4 || (k->n == 3 && !k->split) ? 2 : 1;
    for (int i = 0; i < k->n && i < 4; i++) {
        int h = i >= first;
        g[h][gn[h]++] = v[i];
    }
    return 2;
}

static void keep_from_groups(Keep *k, long g[2][2], const int gn[2])
{
    int n = 0;
    for (int h = 0; h < 2; h++) for (int i = 0; i < gn[h]; i++) k->order[n++] = g[h][i];
    k->n = n;
    k->split = n == 3 ? gn[0] != 2 : 1;
}

/* window id leaves: the gap closes (a split half that loses a window is whole
 * again; a screen left with one half of two takes that half's direction) */
static void keep_remove(Keep *k, long id)
{
    if (k->n > 4) {                     /* (more than a layout holds: overflow's) */
        int o = 0;
        for (int j = 0; j < k->n; j++) if (k->order[j] != id) k->order[o++] = k->order[j];
        k->n = o;
        return;
    }
    long g[2][2];
    int gn[2];
    keep_groups(k, g, gn);
    for (int h = 0; h < 2; h++) {
        int o = 0;
        for (int i = 0; i < gn[h]; i++) if (g[h][i] != id) g[h][o++] = g[h][i];
        if (o < gn[h]) k->frac[1 + h] = 0;  /* a split half lost one: whole, no inner line */
        gn[h] = o;
    }
    if (!gn[0] && gn[1]) {              /* half 0 went: half 1 (and its line) is half 0 now */
        g[0][0] = g[1][0]; g[0][1] = g[1][1]; gn[0] = gn[1]; gn[1] = 0;
        k->frac[1] = k->frac[2];
        k->frac[2] = 0;
    }
    if (gn[0] == 2 && !gn[1]) {         /* one half left: its split is the screen's now */
        g[1][0] = g[0][1]; gn[0] = gn[1] = 1;
        k->orient[0] = k->orient[1];
        k->frac[0] = k->frac[1];
        k->frac[1] = k->frac[2] = 0;
        k->orient[1] = !k->orient[0];
    } else if (gn[0] + gn[1] <= 2) k->frac[1] = k->frac[2] = 0;
    keep_from_groups(k, g, gn);
}

/* the workspace's windows in our order: kept ones in place, new ones first
 * (the newest on top); 1 if the set changed */
static int order_update(Keep *k, const Ws *w)
{
    long o[MAXV];
    int n = 0, changed = 0;
    for (int j = k->n - 1; j >= 0; j--) {   /* the ones gone first: their gaps close by the halves */
        int present = 0;
        for (int i = 0; i < w->nv; i++) if (w->v[i].id == k->order[j]) present = 1;
        if (!present) { keep_remove(k, k->order[j]); changed = 1; }
    }
    for (int i = w->nv - 1; i >= 0; i--) {  /* new ones, newest (highest id) first */
        int known = 0;
        for (int j = 0; j < k->n; j++) if (k->order[j] == w->v[i].id) known = 1;
        if (!known) changed = 1;
    }
    /* new ones: by id descending */
    long nw[MAXV]; int nn = 0;
    for (int i = 0; i < w->nv; i++) {
        int known = 0;
        for (int j = 0; j < k->n; j++) if (k->order[j] == w->v[i].id) known = 1;
        if (!known) nw[nn++] = w->v[i].id;
    }
    for (int a = 0; a < nn; a++)
        for (int b = a + 1; b < nn; b++)
            if (nw[b] > nw[a]) { long t = nw[a]; nw[a] = nw[b]; nw[b] = t; }
    for (int a = 0; a < nn && n < MAXV; a++) o[n++] = nw[a];
    for (int j = 0; j < k->n && n < MAXV; j++) {
        int present = 0;
        for (int i = 0; i < w->nv; i++) if (w->v[i].id == k->order[j]) present = 1;
        if (present) o[n++] = k->order[j];
        else changed = 1;
    }
    int was = k->n, was_split = k->split;
    memcpy(k->order, o, n * sizeof *o);
    k->n = n;
    if (n == 3 && nn) k->split = 1;     /* a new one comes first: whole, the others split */
    if (nn && n >= 3 && !(was == 3 && was_split && n == 4 && nn == 1)) k->frac[2] = 0;
    if (nn && n >= 3) k->frac[1] = 0;   /* the halves are new (but half 1 of 3 -> 4 is the same pair) */
    if (n == 2 && was < 2 && nn) {      /* a new pair: rows in portrait, side by side in landscape */
        k->orient[0] = w->r[2] > w->r[3];
        k->orient[1] = !k->orient[0];
        k->frac[0] = k->frac[1] = k->frac[2] = 0;
    }
    return changed;
}

static const char *lay(int side) { return side ? "splith" : "splitv"; }

static Ws *ws_named(const char *name)
{
    for (int i = 0; i < nws; i++) if (!strcmp(ws[i].name, name)) return &ws[i];
    return NULL;
}

/* the dragged lines again (after a rebuild): the first window of each split to
 * its fraction of the split's range, as the drag left it. r: half 0's first
 * window along the outer direction; ri[h]: half h's first window across it
 * (the halves span the whole workspace that way) */
static double fr(double f) { return f > 0 ? f : 0.5; }

static void splits(Keep *k)
{
    Ws *w = ws_named(k->name);
    if (!w || k->n < 2 || k->n > 4) return;
    long g[2][2];
    int gn[2];
    keep_groups(k, g, gn);
    int A = k->orient[0] ? w->r[2] : w->r[3];
    if (k->frac[0] > 0)
        cadd("[con_id=%ld] resize set %s %d px", g[0][0], k->orient[0] ? "width" : "height", ((int)(k->frac[0] * A) - GAP / 2) / U);
    int A1 = k->orient[1] ? w->r[2] : w->r[3];
    for (int h = 0; h < 2; h++)
        if (gn[h] == 2 && k->frac[1 + h] > 0)
            cadd("[con_id=%ld] resize set %s %d px", g[h][0], k->orient[1] ? "width" : "height", ((int)(k->frac[1 + h] * A1) - GAP / 2) / U);
}

/* the layout of one workspace, as commands (see the top). No focus changes
 * (the workspace may be a hidden one): marks and "move container to mark",
 * which puts a container right after the marked one, in its parent. Nesting
 * left behind (single-child containers) takes no room. */
static void build(Keep *k)
{
    long *v = k->order;
    if (k->n < 2) return;
    Ws *fw = ws_named(k->name);
    if (fw && fw->fullscreen) { k->built = 0; return; }     /* immersive: laid out again when it ends */
    /* the single-child containers earlier builds left go first ("split none" on
     * the only child flattens its parent): "layout" on a workspace's child wraps
     * the workspace's children in a new container, so each rebuild nested the
     * tree 2 JSON levels deeper (34 after 12; json-c's default parse stops at
     * 32 and the handles then did nothing) */
    Ws *w = ws_named(k->name);
    for (int i = 0; w && i < w->nun; i++) cadd("[con_id=%ld] split none", w->unwrap[i]);
    if (k->n == 4) k->orient[1] = !k->orient[0];  /* across the outer split */
    if (k->n >= 3) k->orient[1] = !k->orient[0];  /* one split each way */
    cadd("[con_id=%ld] mark --add _glassinet", v[0]);
    if (k->n == 3 && !k->split) {       /* v0 v2, then [v0 v1] v2 */
        cadd("[con_id=%ld] move container to mark _glassinet", v[2]);
        cadd("unmark _glassinet");
        cadd("[con_id=%ld] layout %s", v[0], lay(k->orient[0]));
        cadd("[con_id=%ld] split %s", v[0], k->orient[1] ? "h" : "v");
        cadd("[con_id=%ld] mark --add _glassinet", v[0]);
        cadd("[con_id=%ld] move container to mark _glassinet", v[1]);
        cadd("unmark _glassinet");
        splits(k);
        k->built = 1;
        return;
    }
    if (k->n == 4) {                    /* v0 v2, then [v0 v1] [v2 v3] */
        cadd("[con_id=%ld] move container to mark _glassinet", v[2]);
        cadd("unmark _glassinet");
        cadd("[con_id=%ld] layout %s", v[0], lay(k->orient[0]));
        for (int j = 0; j <= 2; j += 2) {
            cadd("[con_id=%ld] split %s", v[j], k->orient[1] ? "h" : "v");
            cadd("[con_id=%ld] mark --add _glassinet", v[j]);
            cadd("[con_id=%ld] move container to mark _glassinet", v[j + 1]);
            cadd("unmark _glassinet");
        }
        splits(k);
        k->built = 1;
        return;
    }
    if (k->n == 3) cadd("[con_id=%ld] move container to mark _glassinet", v[2]);
    cadd("[con_id=%ld] move container to mark _glassinet", v[1]);       /* v0 v1 (v2) */
    cadd("unmark _glassinet");
    cadd("[con_id=%ld] layout %s", v[0], lay(k->orient[0]));
    if (k->n == 3) {                    /* v0 [v1 v2] */
        cadd("[con_id=%ld] split %s", v[1], k->orient[1] ? "h" : "v");
        cadd("[con_id=%ld] mark --add _glassinet", v[1]);
        cadd("[con_id=%ld] move container to mark _glassinet", v[2]);
        cadd("unmark _glassinet");
    }
    splits(k);
    k->built = 1;
}

/* ---- rules --------------------------------------------------------------------------- */
static long max_num(void)
{
    long m = 0;
    for (int i = 0; i < nws; i++) if (ws[i].num > m) m = ws[i].num;
    return m;
}

/* q is p or a descendant of p (/proc ppid chain) */
static int descends(long q, long p)
{
    for (int depth = 0; q > 1 && depth < 32; depth++) {
        if (q == p) return 1;
        char path[64], buf[512];
        snprintf(path, sizeof path, "/proc/%ld/stat", q);
        FILE *f = fopen(path, "r");
        if (!f) return 0;
        size_t n = fread(buf, 1, sizeof buf - 1, f);
        fclose(f);
        buf[n] = 0;
        char *e = strrchr(buf, ')');            /* comm may hold spaces */
        long pp;
        if (!e || sscanf(e + 2, "%*c %ld", &pp) != 1) return 0;
        q = pp;
    }
    return 0;
}

/* one of the placeholder's IDs is the view's app id, or a word of "class instance" */
static int ph_id_match(const View *ph, const View *v)
{
    char c[sizeof v->cls + 2], tok[130];
    snprintf(c, sizeof c, "%s", v->cls);
    for (char *save, *t = strtok_r(c, " ", &save); t; t = strtok_r(NULL, " ", &save)) {
        snprintf(tok, sizeof tok, " %s ", t);
        if (strstr(ph->ph_ids, tok)) return 1;
    }
    return 0;
}

static int ph_matches(const View *ph, const View *v)
{
    return (ph->ph_pid > 0 && v->pid > 0 && descends(v->pid, ph->ph_pid)) || ph_id_match(ph, v);
}

static long launch_view, launch_ms;     /* the window that last took a placeholder's place */

/* the windows that took a placeholder's place, with its desktop id (its first ID,
 * lower case): the app whose preferred mode they open in (app_modes) */
static struct { long id; char did[64]; } subst[16];
static int nsubst;

static void launch_note(long id, const View *ph)
{
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    launch_view = id;
    launch_ms = ts.tv_sec * 1000L + ts.tv_nsec / 1000000;
    char first[64] = "";
    if (ph && sscanf(ph->ph_ids, " %63s", first) == 1) {
        subst[nsubst % 16].id = id;
        snprintf(subst[nsubst % 16].did, sizeof subst[0].did, "%s", first);
        nsubst++;
    }
}

static View armed_ph[16];               /* the last placeholders seen, for the windows that take their place in sway */

/* one command to sway: 1 = done */
static int sway_says(const char *c)
{
    json_object *j = sipc_call(cmd_fd, SIPC_COMMAND, c);
    int ok = j && json_object_array_length(j) > 0 && sj_bool(json_object_array_get_idx(j, 0), "success");
    json_object_put(j);
    return ok;
}

/* sway gives an app its placeholder's place itself and opens a window on the screen it was
 * told (GlassineOS/sway, glassine-first-picture; spec 030). Without it, rules and moves do */
static int sway_places(void)
{
    static int can = -1;
    if (can < 0) can = sway_says("glassine_next -");
    return can;
}

/* Sway tells a new window its size when the map's transaction commits, after the
 * for_window rules ran. So a rule that moves the placeholder out of the tiles in
 * that step means the app never gets the half tile beside it (one resize less).
 * One rule per app (they stay until sway restarts, and do nothing without the
 * mark); the mark goes to the newest placeholder for that app. An app whose
 * app id isn't among the IDs takes the slower way below, by pid. */
static void ph_arm(void)
{
    static long armed[16];
    static int narmed;
    static char rules[32][64];
    static int nrules;
    for (int i = 0; i < nws; i++)
        for (int a = 0; a < ws[i].nv; a++) {
            const View *ph = &ws[i].v[a];
            if (!ph->ph_pid) continue;
            int seen = 0;
            for (int d = 0; d < 16; d++) if (armed[d] == ph->id) seen = 1;
            if (seen) continue;
            armed_ph[narmed % 16] = *ph;
            armed[narmed++ % 16] = ph->id;
            if (sway_places()) continue;            /* no rule: the app maps in its place */
            /* the IDs as a regex; "." for anything sway's parser or a regex could mind */
            char ids[sizeof ph->ph_ids], re[sizeof ph->ph_ids] = "", first[64] = "";
            snprintf(ids, sizeof ids, "%s", ph->ph_ids);
            size_t rl = 0;
            for (char *save, *t = strtok_r(ids, " ", &save); t; t = strtok_r(NULL, " ", &save)) {
                for (char *q = t; *q; q++) if (!isalnum((unsigned char)*q) && *q != '_' && *q != '-') *q = '.';
                if (!first[0]) snprintf(first, sizeof first, "%s", t);
                rl += snprintf(re + rl, sizeof re - rl, "%s%s", rl ? "|" : "", t);
                if (rl >= sizeof re) break;
            }
            if (!first[0] || rl >= sizeof re) continue;
            int known = 0;
            for (int r = 0; r < nrules; r++) if (!strcmp(rules[r], first)) known = 1;
            if (!known) {
                if (nrules >= 32) continue;
                snprintf(rules[nrules++], sizeof rules[0], "%s", first);
                cadd("for_window [app_id=\"(?i)^(%s)$\"] [con_mark=\"^_glassine_ph_%s$\"] move scratchpad", re, first);
            }
            cadd("[con_id=%ld] mark --add _glassine_ph_%s", ph->id, first);
            crun();
        }
}

/* see "launch" at the top: a new window takes its placeholder's place */
static void ph_substitute(void)
{
    for (int i = 0; i < nws; i++) {         /* sway did it at the map: only the order is ours */
        Keep *k = keep_of(ws[i].name);
        for (int b = 0; k && b < ws[i].nv; b++) {
            const View *v = &ws[i].v[b];
            for (int j = 0; v->took && j < k->n; j++) {
                if (k->order[j] != v->took) continue;
                LOG("workspace %s: %s (%ld) took the placeholder %ld's place", ws[i].name, v->cls, v->id, v->took);
                k->order[j] = v->id;
                const View *ph = NULL;
                for (int d = 0; d < 16; d++) if (armed_ph[d].id == v->took) ph = &armed_ph[d];
                launch_note(v->id, ph);
                if (nph_dead < 16) ph_dead[nph_dead++] = v->took;
            }
        }
    }
    for (int s = 0; s < nscr_ph; s++) {     /* the rule moved it: its app is on a workspace */
        const View *ph = &scr_ph[s];
        for (int i = 0; i < nws; i++) {
            Keep *k = keep_of(ws[i].name);
            int slot = -1;
            for (int j = 0; k && j < k->n; j++) if (k->order[j] == ph->id) slot = j;
            if (slot < 0) continue;
            for (int b = 0; b < ws[i].nv; b++) {
                const View *v = &ws[i].v[b];
                int known = 0;
                for (int j = 0; j < k->n; j++) if (k->order[j] == v->id) known = 1;
                if (known || v->ph_pid || !ph_matches(ph, v)) continue;
                LOG("workspace %s: %s (%ld) takes the placeholder %ld's place", ws[i].name, v->cls, v->id, ph->id);
                k->order[slot] = v->id;
                launch_note(v->id, ph);
                break;
            }
        }
        if (nph_dead < 16) ph_dead[nph_dead++] = ph->id;
        cadd("[con_id=%ld] kill", ph->id);
        crun();
    }
    nscr_ph = 0;
    for (int i = 0; i < nws; i++) {
        Ws *w = &ws[i];
        Keep *k = keep_of(w->name);
        if (!k) continue;
        for (int a = 0; a < w->nv; a++) {
            View *ph = &w->v[a];
            if (!ph->ph_pid) continue;
            int slot = -1;
            for (int j = 0; j < k->n; j++) if (k->order[j] == ph->id) slot = j;
            if (slot < 0) continue;                 /* not placed yet */
            for (int b = 0; b < w->nv; b++) {
                View *v = &w->v[b];
                if (v->ph_pid || v->id == ph->id) continue;
                int known = 0;
                for (int j = 0; j < k->n; j++) if (k->order[j] == v->id) known = 1;
                if (known) continue;
                if (!ph_matches(ph, v)) continue;
                LOG("workspace %s: %s (%ld) takes the placeholder %ld's place", w->name, v->cls, v->id, ph->id);
                k->order[slot] = v->id;
                launch_note(v->id, ph);
                if (nph_dead < 16) ph_dead[nph_dead++] = ph->id;
                cadd("[con_id=%ld] kill", ph->id);
                crun();
                memmove(&w->v[a], &w->v[a + 1], (w->nv - a - 1) * sizeof *w->v);
                w->nv--;
                a--;
                break;
            }
        }
    }
}

/* ---- dialogs (spec 001 FR-055): an app's floating windows stay with its tiled ones ---------- */
static long moved_view;                 /* the tiled window swayd last moved to another workspace */

/* tiled window id, on workspace from, to workspace `to` (a `move container to workspace`
 * argument: a quoted name or "number N"): its app's floating windows on from (dialogs: the
 * same pid; the app_id may differ) go along, in the same command list. Every move of a
 * tiled window to another workspace goes through here */
static void move_to_ws(long id, const Ws *from, const char *to)
{
    cadd("[con_id=%ld] move container to workspace %s", id, to);
    moved_view = id;
    long pid = 0;
    for (int a = 0; from && a < from->nv; a++) if (from->v[a].id == id) pid = from->v[a].pid;
    for (int a = 0; pid > 0 && a < from->nf; a++)
        if (from->f[a].pid == pid && from->f[a].id != home_id) {
            LOG("window %ld leaves %s: its dialog %ld goes along", id, from->name, from->f[a].id);
            cadd("[con_id=%ld] move container to workspace %s", from->f[a].id, to);
        }
}

static int seen_all_init;
static long seen_all;                   /* the highest view id (tiled or floating) handled */

/* 0: r lies inside the work area a (units); 1: o = where it goes, centred in a, no larger */
static int fit_area(const int r[4], const int a[4], int o[4])
{
    if (r[0] >= a[0] && r[1] >= a[1] && r[0] + r[2] <= a[0] + a[2] && r[1] + r[3] <= a[1] + a[3]) return 0;
    o[2] = r[2] < a[2] ? r[2] : a[2];
    o[3] = r[3] < a[3] ? r[3] : a[3];
    o[0] = a[0] + (a[2] - o[2]) / 2;
    o[1] = a[1] + (a[3] - o[3]) / 2;
    return 1;
}

/* the rank of a candidate main window for a dialog: the one swayd moved last, the focused one */
static int main_rank(const View *v) { return v->id == moved_view ? 2 : v->focused ? 1 : 0; }

/* every pass: a floating window (not Home) whose app (pid) has tiled windows,
 * none of them on its workspace, goes to the workspace of the one swayd moved last, else
 * the focused one, else the newest (it mapped after its app's window moved, or sway moved
 * that window). A floating window just mapped that reaches out of its workspace's work
 * area (under the bar or the keyboard) is placed inside it, centred, no larger than it;
 * only on its map, so one the user moves stays where it is. No view change. 1: changed */
static int dialogs(void)
{
    long top = seen_all, redo = 0;      /* redo: a new one not laid out yet (look again) */
    int did = 0;
    for (int i = 0; i < nws; i++) {
        for (int a = 0; a < ws[i].nv; a++) if (ws[i].v[a].id > top) top = ws[i].v[a].id;
        for (int a = 0; a < ws[i].nf; a++) {
            const View *f = &ws[i].f[a];
            if (f->id > top) top = f->id;
            if (f->id == home_id) continue;
            const Ws *to = &ws[i];
            const View *best = NULL;
            int here = 0;
            for (int j = 0; f->pid > 0 && j < nws && !here; j++)
                for (int b = 0; b < ws[j].nv; b++) {
                    const View *v = &ws[j].v[b];
                    if (v->pid != f->pid || v->ph_pid) continue;
                    if (j == i) { here = 1; break; }
                    if (!best || main_rank(v) > main_rank(best) || (main_rank(v) == main_rank(best) && v->id > best->id)) {
                        best = v;
                        to = &ws[j];
                    }
                }
            if (here) to = &ws[i];
            else if (best) {
                LOG("dialog %ld (%s) on %s: to its app's window %ld on %s", f->id, f->cls, ws[i].name, best->id, to->name);
                cadd("[con_id=%ld] move container to workspace \"%s\"", f->id, to->name);
                did = 1;
            }
            if (!seen_all_init || f->id <= seen_all) continue;
            if (f->r[2] <= 0 || f->r[3] <= 0 || to->r[2] <= 0 || to->r[3] <= 0) {
                if (!redo || f->id < redo) redo = f->id;
                continue;
            }
            int o[4];
            if (fit_area(f->r, to->r, o)) {
                LOG("dialog %ld (%s) mapped out of %s's work area: placed inside", f->id, f->cls, to->name);
                if (o[2] != f->r[2] || o[3] != f->r[3])
                    cadd("[con_id=%ld] resize set width %d px height %d px", f->id, o[2] / U, o[3] / U);
                cadd("[con_id=%ld] move absolute position %d px %d px", f->id, o[0] / U, o[1] / U);
                did = 1;
            }
        }
    }
    if (redo && redo - 1 < top) top = redo - 1 > seen_all ? redo - 1 : seen_all;
    seen_all = top;
    seen_all_init = 1;
    if (did) crun();
    return did;
}

/* a workspace with more than APPS_PER_WS: its newest (not yet kept) windows go on */
static int overflow(void)
{
    for (int i = 0; i < nws; i++) {
        Ws *w = &ws[i];
        if (w->nv <= APPS_PER_WS || w->fullscreen) continue;
        Keep *k = keep_of(w->name);
        /* the windows it doesn't know yet, newest first; else the newest */
        long mv = 0;
        for (int a = 0; a < w->nv; a++) {
            int known = 0;
            for (int j = 0; k && j < k->n; j++) if (k->order[j] == w->v[a].id) known = 1;
            if (!known && w->v[a].id > mv) mv = w->v[a].id;
        }
        if (!mv) for (int a = 0; a < w->nv; a++) if (w->v[a].id > mv) mv = w->v[a].id;
        char target[80] = "";
        for (int j = 0; j < nws && !target[0]; j++)
            if (j != i && ws[j].num >= 1 && ws[j].nv < APPS_PER_WS && !ws[j].fullscreen) snprintf(target, sizeof target, "\"%s\"", ws[j].name);
        if (!target[0]) snprintf(target, sizeof target, "number %ld", max_num() + 1);
        LOG("workspace %s full: window %ld to %s", w->name, mv, target);
        move_to_ws(mv, w, target);
        cadd("workspace %s", target);
        cadd("[con_id=%ld] focus", mv);
        crun();
        return 1;
    }
    return 0;
}

/* numbered workspaces 1..n without gaps (the names are the numbers) */
static int renumber(void)
{
    long nums[MAXWS + 1];
    int n = 0, there = 0;
    for (int i = 0; i < nws; i++) {
        char b[32];
        snprintf(b, sizeof b, "%ld", ws[i].num);
        if (ws[i].num < 1 || strcmp(b, ws[i].name)) return 0;      /* a named one: leave them all */
        nums[n++] = ws[i].num;
        there |= ws[i].num == held_num;
    }
    if (there || mono_ms() - held_ms > NEXT_MS) held_num = 0;
    if (held_num) nums[n++] = held_num;     /* the screen the next window is about to make */
    for (int a = 0; a < n; a++)
        for (int b = a + 1; b < n; b++)
            if (nums[b] < nums[a]) { long t = nums[a]; nums[a] = nums[b]; nums[b] = t; }
    int did = 0;
    for (int a = 0; a < n; a++)
        if (nums[a] != a + 1) {
            cadd("rename workspace \"%ld\" to \"%d\"", nums[a], a + 1);
            char o[32], t[32];
            snprintf(o, sizeof o, "%ld", nums[a]);
            snprintf(t, sizeof t, "%d", a + 1);
            ws_renamed(o, t);           /* what we keep follows the name */
            did = 1;
        }
    if (did) { LOG("renumbering"); crun(); }
    return did;
}

static void layout_all(void)
{
    for (int i = 0; i < nws; i++) {
        Ws *w = &ws[i];
        Keep *k = keep_of(w->name);
        if (!k) continue;
        int changed = order_update(k, w);
        if ((changed || !k->built) && !w->fullscreen && k->n >= 2 && k->n <= APPS_PER_WS) {
            LOG("workspace %s: layout of %d", w->name, k->n);
            build(k);
            crun();
        } else if (changed) k->built = 0;
    }
}

/* ---- hints to glassine-epdd-desktop ---------------------------------------------------------------- */
static View shown[MAXV];
static int nshown;
static long seen_max;                   /* the highest view id seen: a higher one is new */

/* a rect of the layout (units) -> the main output's device px, as the compositor puts a
 * box of logical px on the output's pixels: each edge rounded */
static void dev_rect(const int u[4], int o[4])
{
    if (main_out < 0) { memcpy(o, u, 4 * sizeof *o); return; }
    const SzOut *z = &outs[main_out];
    int f = sz_f120(z->scale);
    int x0 = u[0] - z->lx * U, y0 = u[1] - z->ly * U;
    o[0] = sz_px(x0 / U, f); o[1] = sz_px(y0 / U, f);
    o[2] = sz_px((x0 + u[2]) / U, f) - o[0]; o[3] = sz_px((y0 + u[3]) / U, f) - o[1];
}

/* a rect in the turned layout (units) -> portrait device px, what glassine-epdd-desktop's
 * frame is in (sway 0004 composes the turn with the grey output's own). 270 = the device
 * turned clockwise (glassine-rotd): its left edge is now the top */
static void portrait(const int u[4], int o[4])
{
    int b[4];
    dev_rect(u, b);
    switch (rot_cw) {
    case 270: o[0] = b[1]; o[1] = out_w - b[0] - b[2]; o[2] = b[3]; o[3] = b[2]; break;
    case 90:  o[0] = out_h - b[1] - b[3]; o[1] = b[0]; o[2] = b[3]; o[3] = b[2]; break;
    case 180: o[0] = out_w - b[0] - b[2]; o[1] = out_h - b[1] - b[3]; o[2] = b[2]; o[3] = b[3]; break;
    default:  memcpy(o, b, 4 * sizeof *o);
    }
}

static void hint(const char *what, const int rl[4])
{
    char c[96];
    int r[4];
    portrait(rl, r);
    int n = snprintf(c, sizeof c, "%s %d %d %d %d\n", what, r[0], r[1], r[2], r[3]);
    int fd = open(EPDD_CTL, O_WRONLY | O_NONBLOCK | O_CLOEXEC);
    if (fd < 0) { LOG("hint %s: %s", what, strerror(errno)); return; }
    if (write(fd, c, n) != n) LOG("hint: FIFO write failed");
    close(fd);
    LOG("hint %s %dx%d+%d+%d", what, r[2], r[3], r[0], r[1]);
}

/* the visible windows with their names, for glassine-epdd-desktop's app profiles: one write
 * (atomic, < PIPE_BUF), sent when it changes:
 * apps X Y W H the workspace area; starts a new list
 * app X Y W H NAME bottom to top
 * active NAME the focused window ("active" alone: none) */
static char app_list_sent[4096];
static void app_list(void)
{
    char *last = app_list_sent;
    char c[4096];
    int pa[4], pr[4];
    portrait(area, pa);
    int n = snprintf(c, sizeof c, "apps %d %d %d %d\n", pa[0], pa[1], pa[2], pa[3]);
    const char *act = "";
    for (int k = 0; k < nvis && n < (int)sizeof c - 200; k++) {
        portrait(vis[k].r, pr);
        n += snprintf(c + n, sizeof c - n, "app %d %d %d %d %s\n", pr[0], pr[1], pr[2], pr[3], vis[k].cls);
        if (vis[k].focused) act = vis[k].cls;
    }
    n += snprintf(c + n, sizeof c - n, *act ? "active %s\n" : "active\n", act);
    if (!strcmp(c, last)) return;
    int fd = open(EPDD_CTL, O_WRONLY | O_NONBLOCK | O_CLOEXEC);
    if (fd < 0) { LOG("apps: %s", strerror(errno)); return; }
    if (write(fd, c, n) != n) LOG("apps: FIFO write failed");
    else snprintf(last, sizeof app_list_sent, "%s", c);
    close(fd);
    LOG("apps: %d, active %s", nvis, *act ? act : "-");
}

void hd_dragging(int on)
{
    char c[32];
    int l = snprintf(c, sizeof c, "debounce_drag=%d\n", on);
    int fd = open(EPDD_CTL, O_WRONLY | O_NONBLOCK | O_CLOEXEC);
    if (fd < 0) return;
    if (write(fd, c, l) != l) LOG("hint: FIFO write failed");
    close(fd);
}

static Ws *ws_focused(void);
/* the moments the person interrupts their own work: an app starts, goes, another screen comes. The panel's full refresh
 * hides in them (glassine-epdd-desktop). Tiled app windows only: no placeholder (its app's window is the start, not the
 * tap), no dialog, no Home. First, before the window hints of the same change */
static void moments(void)
{
    static char ws[64];
    static long had[MAXV];
    static int nhad, init;
    const Ws *f = ws_focused();
    if (!f) return;
    long now[MAXV];
    int n = 0, nph = 0, came = 0, went = 0;
    for (int a = 0; a < f->nv && n < MAXV; a++) {
        if (f->v[a].ph_pid) nph++;
        else now[n++] = f->v[a].id;
    }
    for (int i = 0; i < n; i++) { int k = 0; while (k < nhad && had[k] != now[i]) k++; came += k == nhad; }
    for (int i = 0; i < nhad; i++) { int k = 0; while (k < n && now[k] != had[i]) k++; went += k == n; }
    const char *what = NULL;
    if (init && strcmp(ws, f->name)) {      /* (the same windows under another name: renumbered; only a placeholder: its app's start follows) */
        if ((came || went) && (n || !nph)) what = "switch";
    } else if (init) what = came ? "start" : went ? "close" : NULL;
    snprintf(ws, sizeof ws, "%s", f->name);
    memcpy(had, now, (size_t)n * sizeof *now);
    nhad = n; init = 1;
    if (!what) return;
    char c[32];
    int l = snprintf(c, sizeof c, "moment %s\n", what), fd = open(EPDD_CTL, O_WRONLY | O_NONBLOCK | O_CLOEXEC);
    if (fd < 0) return;
    if (write(fd, c, (size_t)l) != l) LOG("moment: FIFO write failed");
    close(fd);
    LOG("moment %s", what);
}

static void hints(void)
{
    moments();
    app_list();
    for (int i = 0; i < nshown; i++) {          /* gone or moved: the old area */
        int still = 0;
        for (int k = 0; k < nvis; k++)
            if (vis[k].id == shown[i].id && !memcmp(vis[k].r, shown[i].r, sizeof shown[i].r)) still = 1;
        if (!still) hint("win", shown[i].r);
    }
    for (int k = 0; k < nvis; k++) {            /* new or moved: the new area */
        int same = 0;
        for (int i = 0; i < nshown; i++)
            if (vis[k].id == shown[i].id && !memcmp(vis[k].r, shown[i].r, sizeof shown[i].r)) same = 1;
        if (same) continue;
        hint(settle && vis[k].id > seen_max ? "win new" : "win", vis[k].r);
    }
    memcpy(shown, vis, nvis * sizeof *vis);
    nshown = nvis;
    for (int k = 0; k < nvis; k++) if (vis[k].id > seen_max) seen_max = vis[k].id;
}

/* ---- drag handles (swayd-handles.c) ------------------------------------------------------ */
static int hd_fd = -1;

static const View *view_by_id(const Ws *w, long id)
{
    for (int i = 0; i < w->nv; i++) if (w->v[i].id == id) return &w->v[i];
    return NULL;
}

/* o = the smallest rect holding a and b */
static void rect_union(const int a[4], const int b[4], int o[4])
{
    int x0 = a[0] < b[0] ? a[0] : b[0], y0 = a[1] < b[1] ? a[1] : b[1];
    int x1 = a[0] + a[2] > b[0] + b[2] ? a[0] + a[2] : b[0] + b[2];
    int y1 = a[1] + a[3] > b[1] + b[3] ? a[1] + a[3] : b[1] + b[3];
    o[0] = x0; o[1] = y0; o[2] = x1 - x0; o[3] = y1 - y0;
}

/* the gap between tile a and the region b (x y w h), in the range lo0..len */
static int gap_def(HandleDef *d, const int a[4], const int b[4], const int range[4])
{
    int vert = b[0] >= a[0] + a[2];
    d->vert = vert;
    if (vert) {
        d->x = a[0] + a[2]; d->w = b[0] - d->x; d->y = range[1]; d->h = range[3];
        d->a0 = range[0]; d->alen = range[2];
    } else {
        d->y = a[1] + a[3]; d->h = b[1] - d->y; d->x = range[0]; d->w = range[2];
        d->a0 = range[1]; d->alen = range[3];
    }
    d->lo = d->a0 + MIN_TILE;
    d->hi = d->a0 + d->alen - MIN_TILE - GAP;
    if (d->hi < d->lo) d->hi = d->lo;
    return (vert ? d->w : d->h) >= GAP / 2;       /* sway's gaps are there */
}

/* the visible screen's dividers to glassine-shell: "<verb> N,ORIENT0 x,y,w,h,vert,level,a,b,pos ..."
 * (level 0 main, 1/2 the inner line of half 0/1; pos: r or ri, 3 decimals) */
static HandleDef div_now[3];
static int div_n, div_wins, div_orient;
static void dividers_send(const char *verb)
{
    char a[4][96];
    const char *av[5] = { verb, a[0], a[1], a[2], a[3] };
    snprintf(a[0], sizeof a[0], "%d,%d", div_wins, div_orient);
    for (int j = 0; j < div_n && j < 3; j++) {
        const HandleDef *h = &div_now[j];
        snprintf(a[j + 1], sizeof a[j + 1], "%d,%d,%d,%d,%d,%d,%lx,%lx,%.3f", h->x, h->y, h->w, h->h, h->vert, h->level, h->a, h->b, h->pos);
    }
    glassine_shell(av, 2 + div_n);
}

static void handles_update(int force)
{
    HandleDef d[3] = { 0 };
    int n = 0, on = -1;                 /* on: the focused workspace's output */
    char why[96] = "";                  /* why the focused workspace has none (logged on change) */
    for (int i = 0; i < nws && hd_handles(); i++) {
        Ws *w = &ws[i];
        if (!w->focused) continue;
        on = w->out;
        if (home_on[0] && !strcmp(home_on, w->name)) { snprintf(why, sizeof why, "Home shown"); continue; }
        if (w->fullscreen || w->nv < 2 || w->nv > APPS_PER_WS) {
            if (w->fullscreen || w->nv > APPS_PER_WS)    /* (one window: no gap, nothing to say) */
                snprintf(why, sizeof why, "%s, %d tiled", w->fullscreen ? "fullscreen" : "more than 4 tiles", w->nv);
            continue;
        }
        Keep *k = keep_of(w->name);
        if (!k || k->n != w->nv) {
            snprintf(why, sizeof why, "the order knows %d windows, sway has %d", k ? k->n : -1, w->nv);
            continue;
        }
        long g[2][2];
        int gn[2];
        keep_groups(k, g, gn);
        const View *v[2][2] = { { 0 } };
        int half[2][4];                 /* each half's rect: its windows' union */
        for (int h = 0; h < 2; h++)
            for (int j = 0; j < gn[h]; j++) {
                if (!(v[h][j] = view_by_id(w, g[h][j]))) {
                    WARN("workspace %s: window %ld of the order not in sway's tree: handles left as they were", w->name, g[h][j]);
                    return;
                }
                if (j) rect_union(half[h], v[h][j]->r, half[h]);
                else memcpy(half[h], v[h][j]->r, sizeof half[h]);
            }
        memset(d, 0, sizeof d);
        if (gap_def(&d[n], half[0], half[1], w->r)) {
            d[n].level = 0; d[n].a = g[0][0]; d[n].b = g[1][0]; d[n].pos = fr(k->frac[0]); d[n].snap = -1; n++;
        }
        int inner[2] = { -1, -1 };      /* one line per split half, each on its own */
        for (int h = 0; h < 2; h++)
            if (gn[h] == 2 && gap_def(&d[n], v[h][0]->r, v[h][1]->r, half[h])) {
                d[n].level = 1 + h; d[n].a = g[h][0]; d[n].b = g[h][1]; d[n].pos = fr(k->frac[1 + h]); d[n].snap = -1;
                inner[h] = n++;
            }
        if (inner[0] >= 0 && inner[1] >= 0)     /* 2x2: each inner line snaps to the other */
            for (int h = 0; h < 2; h++) {
                const HandleDef *o = &d[inner[!h]];
                d[inner[h]].snap = o->vert ? o->x : o->y;
            }
        if (!n) LOG("workspace %s: no gaps between the tiles (sway config: gaps inner): no handles", w->name);
    }
    static HandleDef last[3];
    static int nlast = -1, lastf;
    static char lastwhy[96], lastout[64];
    HdOut ho = { .name = "", .f120 = 2 * 120 };
    if (on >= 0) {
        snprintf(ho.name, sizeof ho.name, "%s", outs[on].name);
        ho.f120 = sz_f120(outs[on].scale);
        ho.ox = outs[on].lx * U; ho.oy = outs[on].ly * U;
    }
    if (ho.f120 != lastf || strcmp(ho.name, lastout)) force = 1;    /* the handles are drawn for one output's scale */
    lastf = ho.f120;
    snprintf(lastout, sizeof lastout, "%s", ho.name);
    if (strcmp(why, lastwhy)) {
        if (*why) WARN("no handles: %s", why);
        snprintf(lastwhy, sizeof lastwhy, "%s", why);
    }
    if (!force && n == nlast && !memcmp(last, d, n * sizeof *d)) return;   /* (pos included: a drag that
                                         * only snapped to where the line was changes nothing) */
    memcpy(last, d, sizeof last);
    nlast = n;
    memcpy(div_now, d, sizeof div_now);
    div_n = n; div_wins = 0; div_orient = 0;
    for (int i = 0; i < nws; i++)
        if (ws[i].focused) { Keep *k = keep_of(ws[i].name); if (k) { div_wins = k->n; div_orient = k->orient[0]; } }
    for (int j = 0; j < n; j++)
        LOG("handle %d: level %d %s %dx%d+%d+%d", j, d[j].level, d[j].vert ? "vertical" : "horizontal", d[j].w, d[j].h, d[j].x, d[j].y);
    hd_set(d, n, &ho);
    dividers_send("dividers");          /* a swap or Direction moved them under the shell's buttons */
}

static Keep *keep_focused(void)
{
    for (int i = 0; i < nws; i++) if (ws[i].focused) return keep_of(ws[i].name);
    return NULL;
}

void hd_dragged(const HandleDef *h, int pos)
{
    if (!read_tree()) { WARN("handle level %d dragged: sway's tree unreadable, nothing done", h->level); return; }
    Keep *k = keep_focused();
    int l = h->level;
    long g[2][2];
    int gn[2] = { 0, 0 };
    if (k && k->n >= 2 && k->n <= APPS_PER_WS) keep_groups(k, g, gn);
    if (!k || k->n < 2 || l < 0 || l > 2 || (l && gn[l - 1] != 2) || h->alen <= 0) {
        WARN("handle level %d dragged: the focused workspace's layout (%d windows) has no such line, nothing done",
             l, k ? k->n : -1);
        return;
    }
    int size = pos - h->a0;
    k->frac[l] = (size + GAP / 2.0) / h->alen;
    WARN("handle level %d dragged: %d px (%.2f)", l, size, k->frac[l]);
    /* the line's first window: half 0's for the main line, the half's own for an inner one */
    cadd("[con_id=%ld] resize set %s %d px", l ? g[l - 1][0] : g[0][0], h->vert ? "width" : "height", size / U);
    crun();
    /* a resize sends no window event: move the handles into the new gaps now
     * (they are BOTTOM-layer, under the tiles: left in the old gap they'd be
     * hidden until the next event, P13 device run) */
    if (read_tree()) { hints(); handles_update(0); }
}

void hd_tapped(const HandleDef *h)
{
    if (!read_tree()) { WARN("handle level %d tapped: sway's tree unreadable, no divider sheet", h->level); return; }
    Keep *k = keep_focused();
    if (!k) { WARN("handle level %d tapped: no focused workspace, no divider sheet", h->level); return; }
    handles_update(0);                  /* the list as it is now */
    WARN("handle level %d tapped: the dividers' buttons", h->level);
    dividers_send("divider-tap");
}

/* the keyboard follows the text-input focus; it
 * hides again only if it came up this way (the bar's button shows it for good).
 * ~/.config/glassine/osk-no-auto (glassine-settings → Keyboard) turns the auto-show off. */
static int osk_auto(void)
{
    const char *h = getenv("HOME");
    char p[512];
    if (!h) return 1;
    snprintf(p, sizeof p, "%s/.config/glassine/osk-no-auto", h);
    return access(p, F_OK) != 0;
}

/* ---- a physical keyboard (a Bluetooth keyboard paired) ---------------------
 * With one attached, a text field's focus brings no on-screen keyboard (the bar's
 * button still does). A physical keyboard: an input sway lists as a keyboard
 * - that libinput drives (sway's get_inputs has its "libinput" object only
 * then: wvkbd's and wtype's virtual keyboards have none; their names:
 * "virtual-keyboard", on the device "wlr_virtual_keyboard_v1"),
 * - whose name is not one of the device's own keys (KBD_OWN: power key, the
 * cover's hall sensor, the headset jack's buttons, touch, pen; the
 * patterns in KBD_OWN, and wvkbd's wlr_virtual_keyboard_v1),
 * - and that has the letter keys: its /proc/bus/input/devices entry (same
 * name, vendor, product) has KEY_A..KEY_Z set. A Bluetooth mouse or a
 * keyboard's media-key node is also a "keyboard" to sway, without letters.
 * No /proc entry found: not counted (the auto-show stays: the safe side). */
static const char *const KBD_OWN[] = { "pwrkey", "resin", "qpnp_pon", "gpio-keys", "gpio_keys", "hall", "sf-keys",
                                       "hbtp", "headset", "jack", "cyttsp", "touch", "wacom", "stylus", "digitizer", "virtual", "wvkbd", NULL };

/* /proc/bus/input/devices names this device (Name, and Vendor/Product when sway
 * knows them; -1: any) with all 26 letter keys */
static int kbd_letters(const char *devices, const char *name, long vendor, long product)
{
    int match = 0, ok = 0;
    for (const char *l = devices; l && *l && !ok;) {
        const char *e = strchr(l, '\n');
        size_t n = e ? (size_t)(e - l) : strlen(l);
        unsigned vd = 0, pd = 0;
        if (n == 0) match = 0;                          /* a blank line ends an entry */
        else if (!strncmp(l, "I: ", 3) && sscanf(l, "I: Bus=%*x Vendor=%x Product=%x", &vd, &pd) == 2)
            match = (vendor < 0 || (long)vd == vendor) && (product < 0 || (long)pd == product) ? 1 : -1;
        else if (!strncmp(l, "N: Name=\"", 9) && match >= 0)
            match = n - 10 == strlen(name) && !strncmp(l + 9, name, n - 10) && l[n - 1] == '"';
        else if (!strncmp(l, "B: KEY=", 7) && match == 1) {
            /* hex words, the highest first; the last one holds keys 0..63 (a
             * long: 64 bits on the device's arm64 kernel and on the host) */
            const char *w = l + n;
            while (w > l + 7 && w[-1] != ' ' && w[-1] != '=') w--;
            unsigned long long bits = strtoull(w, NULL, 16);
            const unsigned long long letters = 0x3FFull << 16 | 0x1FFull << 30 | 0x7Full << 44;  /* Q..P, A..L, Z..M */
            ok = (bits & letters) == letters;
        }
        l = e ? e + 1 : l + n;
    }
    return ok;
}

/* one input of get_inputs: a physical keyboard (see above) */
static int kbd_physical(json_object *in, const char *devices)
{
    const char *type = sj_str(in, "type"), *name = sj_str(in, "name");
    json_object *li;
    if (!type || strcmp(type, "keyboard") || !name || !*name) return 0;
    if (!json_object_object_get_ex(in, "libinput", &li)) return 0;
    char low[256];
    snprintf(low, sizeof low, "%s", name);
    for (char *q = low; *q; q++) *q = tolower((unsigned char)*q);
    for (int i = 0; KBD_OWN[i]; i++) if (strstr(low, KBD_OWN[i])) return 0;
    return kbd_letters(devices, name, sj_int(in, "vendor", -1), sj_int(in, "product", -1));
}

static char *read_file(const char *path)
{
    FILE *f = fopen(path, "r");
    if (!f) return NULL;
    size_t cap = 16384, n = 0;
    char *b = malloc(cap);
    for (size_t r; b && (r = fread(b + n, 1, cap - n - 1, f)) > 0;) {
        n += r;
        if (n + 1 >= cap) { char *nb = realloc(b, cap *= 2); if (!nb) { free(b); b = NULL; } else b = nb; }
    }
    fclose(f);
    if (b) b[n] = 0;
    return b;
}

/* the physical keyboards of a get_inputs reply, names into out ("" none); count */
static int kbd_scan(json_object *inputs, const char *devices, char *out, size_t len)
{
    int n = 0;
    size_t o = 0;
    out[0] = 0;
    for (size_t i = 0; inputs && i < json_object_array_length(inputs); i++) {
        json_object *in = json_object_array_get_idx(inputs, i);
        if (!kbd_physical(in, devices)) continue;
        if (o < len) o += snprintf(out + o, len - o, "%s%s", n ? ", " : "", sj_str(in, "name"));
        n++;
    }
    return n;
}

static int kbd_attached, osk_auto_shown;

/* ---- pen or finger (spec 006 FR-010) ----------------------------------------------------
 * A pen tap into an empty text field opens the keyboard's writing paper instead of the keys:
 * "glassine-osk show pen". The text-input focus doesn't say what tapped the field, so the
 * touch and pen devices stay open (read, never grabbed) with an event mask that lets only
 * their contacts through (BTN_TOUCH; no motion: no wakeup while writing or hovering): the
 * last contact, from a device with BTN_TOOL_PEN or not, decides. No mask (an old kernel):
 * the devices are closed again and every show is a finger's.
 * The pen's BTN_TOOL_PEN comes through too (coming into range and leaving it, nothing
 * while it moves): coming into range while the keyboard is shown is "glassine-osk near",
 * on which the keyboard opens its paper unless the pen hovers over its keys (FR-010b). */
#define CONTACT_DEVS 6
#define PEN_TAP_MS 1500                 /* a pen contact that long before the focus: its tap */
static int contact_fd[CONTACT_DEVS], contact_pen[CONTACT_DEVS], ncontact;
static long pen_at, finger_at;

static long mono_ms(void);

static void contact_close(void)
{
    while (ncontact) close(contact_fd[--ncontact]);
}

/* only EV_KEY BTN_TOUCH (EV_SYN stays: the kernel drops the empty reports) */
static int contact_mask(int fd)
{
    unsigned char keys[KEY_MAX / 8 + 1] = { 0 };
    keys[BTN_TOUCH / 8] |= 1 << (BTN_TOUCH % 8);
    keys[BTN_TOOL_PEN / 8] |= 1 << (BTN_TOOL_PEN % 8);
    struct input_mask m = { EV_KEY, sizeof keys, (uintptr_t)keys };
    if (ioctl(fd, EVIOCSMASK, &m) < 0) return 0;
    static const unsigned types[] = { EV_ABS, EV_REL, EV_MSC, EV_SW };
    for (unsigned i = 0; i < sizeof types / sizeof *types; i++) {
        struct input_mask z = { types[i], 0, 0 };
        if (ioctl(fd, EVIOCSMASK, &z) < 0) return 0;
    }
    return 1;
}

static void contact_open(void)
{
    contact_close();
    DIR *d = opendir("/dev/input");
    struct dirent *e;
    while (d && (e = readdir(d)) && ncontact < CONTACT_DEVS) {
        if (strncmp(e->d_name, "event", 5)) continue;
        char path[300];
        snprintf(path, sizeof path, "/dev/input/%s", e->d_name);
        int fd = open(path, O_RDONLY | O_NONBLOCK | O_CLOEXEC);
        if (fd < 0) continue;
        unsigned long keys[KEY_MAX / (8 * sizeof(long)) + 1] = { 0 };
#define HAS(k) ((keys[(k) / (8 * sizeof(long))] >> ((k) % (8 * sizeof(long)))) & 1)
        if (ioctl(fd, EVIOCGBIT(EV_KEY, sizeof keys), keys) < 0 || !HAS(BTN_TOUCH)) { close(fd); continue; }
        if (!contact_mask(fd)) {
            close(fd);
            LOG("pen or finger: %s takes no event mask: every show is a finger's", path);
            break;
        }
        contact_pen[ncontact] = HAS(BTN_TOOL_PEN);
#undef HAS
        contact_fd[ncontact++] = fd;
    }
    if (d) closedir(d);
    int pens = 0;
    for (int i = 0; i < ncontact; i++) pens += contact_pen[i];
    LOG("pen or finger: %d pen and %d touch device%s", pens, ncontact - pens, ncontact - pens == 1 ? "" : "s");
    if (!pens) contact_close();        /* no pen: nothing to tell apart */
}

static void osk_run(const char *what, const char *how);

/* the pen came into range: with the keyboard shown, it may open its paper */
static void pen_near(void)
{
    const char *rt = getenv("XDG_RUNTIME_DIR");
    char path[300];
    snprintf(path, sizeof path, "%s/glassine-osk.shown", rt && *rt ? rt : "/tmp");
    if (access(path, F_OK)) return;
    LOG("pen near: the keyboard is told");
    osk_run("near", NULL);
}

static void contact_read(int i)
{
    struct input_event ev[16];
    ssize_t l;
    while ((l = read(contact_fd[i], ev, sizeof ev)) > 0)
        for (size_t k = 0; k < (size_t)l / sizeof *ev; k++) {
            if (ev[k].type != EV_KEY || ev[k].value != 1) continue;
            if (ev[k].code == BTN_TOUCH) *(contact_pen[i] ? &pen_at : &finger_at) = mono_ms();
            else if (ev[k].code == BTN_TOOL_PEN && contact_pen[i]) pen_near();
        }
}

/* the last contact was a pen's, just now (taken: once per tap) */
static int pen_tapped(void)
{
    int r = pen_at && pen_at >= finger_at && mono_ms() - pen_at < PEN_TAP_MS;
    pen_at = 0;
    return r;
}

static void osk_run(const char *what, const char *how)
{
    char *av[] = { "/usr/bin/glassine-osk", (char *)what, (char *)how, NULL };
    pid_t pid;
    if (posix_spawn(&pid, av[0], NULL, NULL, av, environ)) LOG("glassine-osk: can't run");
}

static void osk_set(int on)
{
    osk_auto_shown = on;
    int pen = on && pen_tapped();
    LOG("text field %s: keyboard %s%s", on ? "focused" : "left", on ? "shown" : "hidden", pen ? " (a pen tap)" : "");
    osk_run(on ? "show" : "hide", pen ? "pen" : NULL);
}

/* another field focused while the keyboard stays: a pen tap shows it again (the paper
 * if that field is empty) */
static void osk_refocus(int purpose)
{
    if (purpose == 13 || kbd_attached || !pen_tapped()) return;   /* 13: a terminal */
    LOG("text field focused by a pen tap: keyboard shown (a pen tap)");
    osk_run("show", "pen");
}

static void kbd_update(void)
{
    json_object *in = sipc_call(cmd_fd, SIPC_GET_INPUTS, NULL);
    if (!in) return;
    const char *dp = getenv("GLASSINE_SWAYD_INPUT_DEVICES");     /* (tests) */
    char *dev = read_file(dp && *dp ? dp : "/proc/bus/input/devices");
    char names[512];
    int n = kbd_scan(in, dev, names, sizeof names);
    free(dev);
    json_object_put(in);
    LOG("inputs: %d physical keyboard%s%s%s", n, n == 1 ? "" : "s", n ? ": " : "", names);
    if (n != kbd_attached) WARN("physical keyboard%s: %s", n == 1 ? "" : "s", n ? names : "none (text fields show the on-screen one)");
    if (n && !kbd_attached && osk_auto_shown) osk_set(0);   /* it came up by itself: it goes */
    kbd_attached = n;
}

/* An app that focuses a text field as it opens (Chromium's address bar) doesn't
 * raise the keyboard: it would resize the new window again, for a field nobody
 * tapped. Only for a launch from the shell (a dialog that asks for text still
 * raises it). The tap that should raise it can't be seen from here: an app
 * reports nothing for a tap on a field it already has focused (Chromium's address
 * bar). So while held, the touch and pen devices are read (not grabbed): a short
 * tap with the field still focused OSK_TAP_SETTLE_MS later raises it; a tap
 * elsewhere in the app takes the focus away first. A tap on something that leaves
 * the focus alone (a toolbar button, the bar) raises it too. No device: no hold. */
#define OSK_LAUNCH_QUIET_MS 1000
#define OSK_HOLD_SETTLE_MS 300
#define OSK_TAP_MS 500
#define OSK_TAP_SETTLE_MS 250
#define OSK_TAP_DEVS 4
static int osk_held;
static long osk_held_ms;
static int tap_fd[OSK_TAP_DEVS], ntap;
static long tap_down[OSK_TAP_DEVS], tap_deadline;

static long mono_ms(void)
{
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return ts.tv_sec * 1000L + ts.tv_nsec / 1000000;
}

static int tap_open(void)
{
    DIR *d = opendir("/dev/input");
    struct dirent *e;
    ntap = 0;
    while (d && (e = readdir(d)) && ntap < OSK_TAP_DEVS) {
        if (strncmp(e->d_name, "event", 5)) continue;
        char path[300];
        snprintf(path, sizeof path, "/dev/input/%s", e->d_name);
        int fd = open(path, O_RDONLY | O_NONBLOCK | O_CLOEXEC);
        if (fd < 0) continue;
        unsigned long keys[KEY_MAX / (8 * sizeof(long)) + 1] = { 0 };
        if (ioctl(fd, EVIOCGBIT(EV_KEY, sizeof keys), keys) >= 0 &&
            (keys[BTN_TOUCH / (8 * sizeof(long))] >> (BTN_TOUCH % (8 * sizeof(long)))) & 1) {
            tap_down[ntap] = 0;
            tap_fd[ntap++] = fd;
        } else close(fd);
    }
    if (d) closedir(d);
    return ntap;
}

static void osk_release(void)
{
    osk_held = 0;
    tap_deadline = 0;
    while (ntap) close(tap_fd[--ntap]);
}

static void tap_read(int i)
{
    struct input_event ev[32];
    ssize_t l;
    while ((l = read(tap_fd[i], ev, sizeof ev)) > 0)
        for (size_t k = 0; k < (size_t)l / sizeof *ev; k++) {
            if (ev[k].type != EV_KEY || ev[k].code != BTN_TOUCH) continue;
            if (ev[k].value) tap_down[i] = mono_ms();
            else if (tap_down[i] && mono_ms() - tap_down[i] < OSK_TAP_MS) tap_deadline = mono_ms() + OSK_TAP_SETTLE_MS;
        }
}

/* ms until a tap is due (-1: none); a due one raises the keyboard */
static int tap_wait(void)
{
    if (!tap_deadline) return -1;
    long left = tap_deadline - mono_ms();
    if (left > 0) return (int)left;
    osk_release();
    if (osk_auto() && !kbd_attached) osk_set(1);
    return -1;
}

/* The on-screen keyboard's exclusive zone changes the work area with no sway event
 * (layer surfaces have none), so Home covered while it was up would
 * keep the smaller area once it goes, the part below it bare. Its state file
 * ($XDG_RUNTIME_DIR/glassine-osk.shown, glassine-osk) comes or goes a little before
 * wvkbd's surface does, and after an output change (a turn) the bar and the keyboard
 * lay themselves out again after sway's event: the rules run again a few times after
 * either (covers() then fits them to the area as it is). */
static const int area_after_ms[] = { 150, 400, 1000, 2000 };
#define AREA_CHECKS ((int)(sizeof area_after_ms / sizeof *area_after_ms))
static long area_t0;
static int area_next = AREA_CHECKS;     /* the next check (AREA_CHECKS: none due) */

static void area_arm(void)
{
    area_t0 = mono_ms();
    area_next = 0;
}

/* ms until the next check (-1: none); *due: one is due now */
static int area_wait(int *due)
{
    *due = 0;
    if (area_next >= AREA_CHECKS) return -1;
    long left = area_t0 + area_after_ms[area_next] - mono_ms();
    if (left > 0) return (int)left;
    *due = 1;
    while (area_next < AREA_CHECKS && area_t0 + area_after_ms[area_next] <= mono_ms()) area_next++;
    return 0;
}

void hd_text_focus(int on)
{
    if (on && (!osk_auto() || kbd_attached)) return;
    if (on && read_tree()) {
        ph_substitute();                /* it may have mapped just now */
        long fv = 0;
        for (int i = 0; i < nws; i++) {
            for (int a = 0; a < ws[i].nv; a++) if (ws[i].v[a].focused) fv = ws[i].v[a].id;
            for (int a = 0; a < ws[i].nf; a++) if (ws[i].f[a].focused) fv = ws[i].f[a].id;
        }
        if (fv && fv == launch_view && mono_ms() - launch_ms < OSK_LAUNCH_QUIET_MS && tap_open()) {
            LOG("text field focused by the app opening: keyboard held back (%d input devices)", ntap);
            osk_held = 1;
            osk_held_ms = mono_ms();
            return;
        }
    }
    osk_release();
    if (!on && !osk_auto_shown) return;
    osk_set(on);
}

/* an app's own (drawn) text field, no text-input behind it: "osk field 1|0" (glassine-osk
 * field show|hide). The same rules as a text-input focus: no keyboard while a physical
 * one is attached or the person turned the automatic one off; shown this way it counts as
 * "came up by itself" (attaching a keyboard hides it). Hiding is always done. */
static void osk_field(int on)
{
    if (on && (!osk_auto() || kbd_attached)) {
        LOG("text field of an app: no keyboard (%s)", kbd_attached ? "a physical keyboard is attached" : "turned off");
        return;
    }
    osk_set(on);
}

void hd_text_changed(void)
{
    if (!osk_held || mono_ms() - osk_held_ms < OSK_HOLD_SETTLE_MS) return;
    osk_release();
    if (osk_auto() && !kbd_attached) osk_set(1);
}

/* ---- the shell's commands --------------------------------------------------------------- */
/* windows a and b (same workspace) trade places in the order */
static void swap_ids(long a, long b)
{
    int ia, ib;
    Ws *wa = ws_of_view(a, &ia), *wb = ws_of_view(b, &ib);
    if (!wa || wa != wb) return;
    Keep *k = keep_of(wa->name);
    int ka = -1, kb = -1;
    for (int j = 0; k && j < k->n; j++) { if (k->order[j] == a) ka = j; if (k->order[j] == b) kb = j; }
    if (ka < 0 || kb < 0) return;
    long t = k->order[ka]; k->order[ka] = k->order[kb]; k->order[kb] = t;
    build(k); crun();
}

/* the tile next to the focused one on its workspace, that way (dx, dy: -1/0/1):
 * the nearest whose rect lies beyond that edge and overlaps it across; 0: none */
static long neighbour(int dx, int dy)
{
    for (int i = 0; i < nws; i++) {
        Ws *w = &ws[i];
        if (!w->focused || w->fullscreen) continue;
        const View *f = NULL;
        for (int k = 0; k < w->nv; k++) if (w->v[k].focused) f = &w->v[k];
        if (!f) return 0;
        long best = 0;
        int bd = 1 << 30;
        for (int k = 0; k < w->nv; k++) {
            const View *c = &w->v[k];
            if (c == f) continue;
            const int *a = f->r, *b = c->r;
            int d, over;
            if (dx) {
                d = dx < 0 ? a[0] - (b[0] + b[2]) : b[0] - (a[0] + a[2]);
                over = (a[1] + a[3] < b[1] + b[3] ? a[1] + a[3] : b[1] + b[3]) - (a[1] > b[1] ? a[1] : b[1]);
            } else {
                d = dy < 0 ? a[1] - (b[1] + b[3]) : b[1] - (a[1] + a[3]);
                over = (a[0] + a[2] < b[0] + b[2] ? a[0] + a[2] : b[0] + b[2]) - (a[0] > b[0] ? a[0] : b[0]);
            }
            if (d < 0 || over <= 0 || d >= bd) continue;
            bd = d; best = c->id;
        }
        return best;
    }
    return 0;
}

/* the halves change places: 2 windows swap, 3 the whole one and the pair, 4 the
 * pairs; the main line mirrors, the inner lines go with their halves */
static void swap_halves(long a)
{
    int ia;
    Ws *w = ws_of_view(a, &ia);
    Keep *k = w ? keep_of(w->name) : NULL;
    if (!k || k->n < 2 || k->n > 4) return;
    long g[2][2], t[2][2];
    int gn[2], tn[2];
    keep_groups(k, g, gn);
    memcpy(t[0], g[1], sizeof t[0]); memcpy(t[1], g[0], sizeof t[1]);
    tn[0] = gn[1]; tn[1] = gn[0];
    keep_from_groups(k, t, tn);
    if (k->frac[0] > 0) k->frac[0] = 1 - k->frac[0];
    double f = k->frac[1]; k->frac[1] = k->frac[2]; k->frac[2] = f;
    build(k); crun();
}

/* the workspace of window a with its kept layout (2..4 windows); NULL: none */
static Keep *keep_of_view(long a, Ws **wp, const char *verb)
{
    int ia;
    Ws *w = ws_of_view(a, &ia);
    Keep *k = w ? keep_of(w->name) : NULL;
    if (!k || k->n != w->nv || k->n < 2 || k->n > APPS_PER_WS) {
        WARN("%s: window %lx has no layout of 2-4 windows", verb, (unsigned long)a);
        return NULL;
    }
    if (wp) *wp = w;
    return k;
}

/* swapin: the two windows of w's split half trade places; the half's line mirrors */
static void swap_in(long a)
{
    Keep *k = keep_of_view(a, NULL, "swapin");
    if (!k) return;
    long g[2][2];
    int gn[2];
    keep_groups(k, g, gn);
    for (int h = 0; h < 2; h++) {
        if (gn[h] != 2 || (g[h][0] != a && g[h][1] != a)) continue;
        long t = g[h][0]; g[h][0] = g[h][1]; g[h][1] = t;
        keep_from_groups(k, g, gn);
        if (k->frac[1 + h] > 0) k->frac[1 + h] = 1 - k->frac[1 + h];
        build(k); crun();
        return;
    }
    WARN("swapin: window %lx is not in a split half", (unsigned long)a);
}

/* cross (spec 001 FR-023): a 2x2 screen's other axis runs through; every window
 * keeps its quarter. The two inner lines meet at their mean, the old through-line
 * splits in two at its own position */
static void cross(long a)
{
    Keep *k = keep_of_view(a, NULL, "cross");
    if (!k) return;
    if (k->n != 4) { WARN("cross: %d windows, not 2x2", k->n); return; }
    long g[2][2];
    int gn[2];
    keep_groups(k, g, gn);
    double r = fr(k->frac[0]), ri0 = fr(k->frac[1]), ri1 = fr(k->frac[2]);
    long o[4] = { g[0][0], g[1][0], g[0][1], g[1][1] };
    memcpy(k->order, o, sizeof o);
    k->orient[0] = !k->orient[0];
    k->orient[1] = !k->orient[0];
    k->frac[0] = (ri0 + ri1) / 2;
    k->frac[1] = k->frac[2] = r;
    build(k); crun();
}

/* direction: a two-window screen, rows <-> side by side */
static void direction(long a)
{
    Keep *k = keep_of_view(a, NULL, "direction");
    if (!k) return;
    if (k->n != 2) { WARN("direction: %d windows, not 2", k->n); return; }
    k->orient[0] = !k->orient[0];
    k->orient[1] = !k->orient[0];
    build(k); crun();
}

/* immersive ends for window id (it leaves, is placed, Home or a new window comes):
 * back in its tile (the workspace is laid out again) */
static void unfull(long id)
{
    for (int i = 0; i < nws; i++) {
        int was = 0;
        for (int a = 0; a < ws[i].nv; a++)
            if (ws[i].v[a].id == id && ws[i].v[a].fullscreen) { ws[i].v[a].fullscreen = 0; was = 1; }
        for (int a = 0; a < ws[i].nf; a++)
            if (ws[i].f[a].id == id && ws[i].f[a].fullscreen) { ws[i].f[a].fullscreen = 0; was = 1; }
        if (!was) continue;
        Keep *k = keep_of(ws[i].name);
        if (k) k->built = 0;
        cadd("[con_id=%ld] fullscreen disable", id);
        ws[i].fullscreen = 0;
        for (int a = 0; a < ws[i].nv; a++) if (ws[i].v[a].fullscreen) ws[i].fullscreen = 1;
        for (int a = 0; a < ws[i].nf; a++) if (ws[i].f[a].fullscreen) ws[i].fullscreen = 1;
    }
}

/* every immersive window on workspace w ends (Home comes over it, a window opens there) */
static void unfull_ws(Ws *w)
{
    long ids[MAXV];
    int n = 0;
    for (int a = 0; a < w->nv; a++) if (w->v[a].fullscreen) ids[n++] = w->v[a].id;
    for (int a = 0; a < w->nf && n < MAXV; a++) if (w->f[a].fullscreen) ids[n++] = w->f[a].id;
    for (int i = 0; i < n; i++) unfull(ids[i]);
}

/* a floating window over workspace w's area (device px; under the bar) */
static void cover(long id, const Ws *w)
{
    cadd("[con_id=%ld] border none", id);
    cadd("[con_id=%ld] resize set width %d px height %d px", id, w->r[2] / U, w->r[3] / U);
    cadd("[con_id=%ld] move absolute position %d px %d px", id, w->r[0] / U, w->r[1] / U);
}

/* full = immersive (spec 001 FR-019): window a in sway's own fullscreen, over the
 * whole panel and the bar; the others stay tiled underneath, hidden. A toggle: off
 * brings the bar and the others back (an app that asked for fullscreen itself is
 * immersive the same way and leaves it the same way) */
static void full(long a)
{
    int ia;
    Ws *w = ws_of_view(a, &ia);
    Keep *k = w ? keep_of(w->name) : NULL;
    if (!k) { WARN("full: no window %lx", (unsigned long)a); return; }
    if (w->v[ia].fullscreen) {          /* off: back to its tile */
        unfull(a);
        crun();
        if (read_tree() && (w = ws_named(k->name)) && !w->fullscreen) { build(k); crun(); }
        return;
    }
    unfull_ws(w);                       /* (sway allows one per workspace) */
    LOG("window %ld: immersive", a);
    cadd("[con_id=%ld] fullscreen enable", a);
    cadd("[con_id=%ld] focus", a);
    crun();
}

/* views still marked by the old floating `full` (an earlier session): unmarked,
 * back in the tiling, immersive. 1: changed */
static int full_migrate(void)
{
    if (!nold_full) return 0;
    for (int i = 0; i < nold_full; i++) {
        LOG("window %ld: the old full mark: immersive now", old_full[i]);
        cadd("[con_id=%ld] unmark " FULL_MARK, old_full[i]);
        cadd("[con_id=%ld] floating disable", old_full[i]);
        cadd("[con_id=%ld] border none", old_full[i]);
        cadd("[con_id=%ld] fullscreen enable", old_full[i]);
    }
    nold_full = 0;
    crun();
    return 1;
}

/* FR-064: a dialog that opens on an immersive app's screen and that sway does not
 * show (popup_during_fullscreen smart shows only those transient for the fullscreen
 * window; "visible" in the tree) ends immersive, so the dialog is seen: the app's own,
 * and those of other processes (a portal's file chooser, an auth prompt), which are
 * seldom transient for it. Only new ones: a window already floating there when the
 * app went immersive stays under it (else `full` could never start on that screen).
 * 1: changed */
static int full_dialogs(void)
{
    static long seen[64];
    static int nseen = -1;              /* -1: the first pass (all known) */
    long now[64];
    int nnow = 0, hit = 0;
    for (int i = 0; i < nws; i++)
        for (int b = 0; b < ws[i].nf && nnow < 64; b++) now[nnow++] = ws[i].f[b].id;
    for (int i = 0; nseen >= 0 && !hit && i < nws; i++) {
        Ws *w = &ws[i];
        if (!w->fullscreen || !w->visible) continue;
        for (int a = 0; !hit && a < w->nv; a++) {
            const View *v = &w->v[a];
            if (!v->fullscreen) continue;
            for (int b = 0; b < w->nf; b++) {
                const View *f = &w->f[b];
                if (f->id == home_id || f->visible || f->fullscreen) continue;
                int old = 0;
                for (int k = 0; k < nseen; k++) if (seen[k] == f->id) old = 1;
                if (old) continue;
                LOG("workspace %s: dialog %ld opened under immersive window %ld, hidden under it: immersive ends",
                    w->name, f->id, v->id);
                unfull(v->id);
                crun();
                hit = 1;
                break;
            }
        }
    }
    memcpy(seen, now, nnow * sizeof *now);
    nseen = nnow;
    return hit;
}

/* the overview's arrows: window m to that side of window t (design
 * shell.overview.move). t alone: any side, the side sets the split; t a whole
 * half: the two sides that split it; else refused. On m's own screen the same,
 * on the screen as it is without m; a move that changes nothing is refused */
static void place(long m, long t, const char *dir)
{
    int im, it;
    Ws *wm = ws_of_view(m, &im), *wt = ws_of_view(t, &it);
    if (!wm || !wt || m == t) { WARN("place: no such target"); return; }
    Keep *kt = keep_of(wt->name), *km = keep_of(wm->name);
    int same = wm == wt;
    if (!kt || !km || kt->n != wt->nv) { WARN("place: workspace %s can't take it", wt->name); return; }
    Keep b = *kt;                       /* the target screen, as it would be */
    if (same) keep_remove(&b, m);
    if (b.n < 1 || b.n >= APPS_PER_WS) { WARN("place: workspace %s can't take it", wt->name); return; }
    int up = !strcmp(dir, "up"), down = !strcmp(dir, "down"), left = !strcmp(dir, "left"), right = !strcmp(dir, "right");
    if (!up && !down && !left && !right) return;
    int before = up || left, across_v = up || down;
    long g[2][2];
    int gn[2];
    if (b.n == 1) {
        g[0][0] = before ? m : t; g[1][0] = before ? t : m;
        gn[0] = gn[1] = 1;
        b.orient[0] = !across_v;
        b.orient[1] = across_v;
        b.frac[0] = b.frac[1] = b.frac[2] = 0;
    } else {
        keep_groups(&b, g, gn);
        int h = g[0][0] == t && gn[0] == 1 ? 0 : g[1][0] == t && gn[1] == 1 ? 1 : -1;
        /* stacked halves split left/right, side-by-side halves up/down */
        if (h < 0 || b.orient[0] != across_v) { WARN("place: side %s not offered on %s", dir, wt->name); return; }
        g[h][0] = before ? m : t; g[h][1] = before ? t : m;
        gn[h] = 2;
        b.orient[1] = !b.orient[0];
        b.frac[1 + h] = 0;
    }
    keep_from_groups(&b, g, gn);
    if (same && b.n == kt->n && !memcmp(b.order, kt->order, b.n * sizeof *b.order) &&
        b.orient[0] == kt->orient[0] && (b.n < 3 || b.split == kt->split)) {
        WARN("place: %s of the same window changes nothing", dir);
        return;
    }
    int gone = !same && km->n == 1, follow = gone && wm->focused;
    if (!same) keep_remove(km, m);
    *kt = b;
    for (int i = 0; i < wt->nv; i++) {  /* it shares now: a maximized one comes back to its tile */
        if (wt->v[i].fullscreen) cadd("[con_id=%ld] fullscreen disable", wt->v[i].id);
    }
    if (!same) {
        unfull(m);
        char to[80];
        snprintf(to, sizeof to, "\"%s\"", wt->name);
        move_to_ws(m, wm, to);
    }
    if (follow) cadd("workspace \"%s\"", wt->name);
    crun();
    if (!read_tree()) return;
    if ((kt = keep_of(b.name))) build(kt);
    if (!same && !gone && (km = keep_of(wm->name))) build(km);
    crun();
}

/* a numbered workspace after at: the later ones move up one (renames, top
 * down; what we keep follows). Returns its number */
static long insert_after(long at)
{
    long top = max_num();
    if (at < 1) at = top;               /* a named one: after the numbered ones */
    for (long n = top; n > at; n--)
        for (int i = 0; i < nws; i++) {
            char b[32], t[32];
            snprintf(b, sizeof b, "%ld", n);
            snprintf(t, sizeof t, "%ld", n + 1);
            if (ws[i].num == n && !strcmp(ws[i].name, b)) { cadd("rename workspace \"%s\" to \"%s\"", b, t); ws_renamed(b, t); }
        }
    return at + 1;
}

/* Full and the overview's New screen: window m on a new screen right after its
 * own (design shell.overview.move: splice(i + 1)); the later ones move up one.
 * follow: go there and focus it. */
static void new_screen(long m, int follow)
{
    int im;
    Ws *wm = ws_of_view(m, &im);
    if (!wm || wm->nv < 2) { WARN("newscreen: window %ld has no screen to leave", m); return; }
    char name[64];
    snprintf(name, sizeof name, "%s", wm->name);
    long at = insert_after(wm->num);
    Keep *km = keep_of(name);
    if (km) keep_remove(km, m);
    unfull(m);
    char to[32];
    snprintf(to, sizeof to, "\"%ld\"", at);
    move_to_ws(m, wm, to);
    if (follow) { cadd("workspace \"%ld\"", at); cadd("[con_id=%ld] focus", m); }
    crun();
    if (km && read_tree()) { build(km); crun(); }
}

/* the numbered workspaces: count, and the one numbered n */
static int ws_count(void)
{
    int c = 0;
    for (int i = 0; i < nws; i++) if (ws[i].num >= 1) c++;
    return c;
}

static Ws *ws_num(long n)
{
    for (int i = 0; i < nws; i++) if (ws[i].num == n) return &ws[i];
    return NULL;
}

static Ws *ws_focused(void)
{
    for (int i = 0; i < nws; i++) if (ws[i].focused) return &ws[i];
    return NULL;
}

/* scrmove: screen n trades places with the one before (d -1) or after (d 1) */
static void scr_move(long n, int d)
{
    Ws *a = ws_num(n), *b = ws_num(n + d);
    if ((d != 1 && d != -1) || !a || !b) { WARN("scrmove %ld %d: no screen there", n, d); return; }
    char an[64], bn[64];
    snprintf(an, sizeof an, "%s", a->name);
    snprintf(bn, sizeof bn, "%s", b->name);
    const char *tmp = "glassine-scrmove";
    cadd("rename workspace \"%s\" to \"%s\"", an, tmp); ws_renamed(an, tmp);
    cadd("rename workspace \"%s\" to \"%s\"", bn, an); ws_renamed(bn, an);
    cadd("rename workspace \"%s\" to \"%s\"", tmp, bn); ws_renamed(tmp, bn);
    crun();
}

/* ---- Home and the empty screen ------------------------------------------------------------ */
static void home_send(int force)
{
    static int lv = -1, lh = -1;
    Ws *h = hole[0] ? ws_named(hole) : NULL;
    int v = home_on[0] != 0, hn = h && h->num > 0 ? (int)h->num : 0;
    if (!force && v == lv && hn == lh) return;
    lv = v; lh = hn;
    char a[16], b[16];
    snprintf(a, sizeof a, "%d", v);
    snprintf(b, sizeof b, "%d", hn);
    const char *av[3] = { "home", a, b };
    LOG("home %d %d", v, hn);
    glassine_shell(av, 3);
}

static void home_show(void)
{
    Ws *f = ws_focused();
    if (!home_id) { WARN("home: no Home window (app_id %s) runs", home_app); return; }
    if (!f || !strcmp(home_on, f->name)) return;
    if (f->fullscreen) LOG("home over %s: immersive ends first (FR-030)", f->name);
    unfull_ws(f);                       /* (sway's fullscreen would cover Home: it floats) */
    if (home_on[0]) cadd("[con_id=%ld] move scratchpad", home_id);
    cadd("[con_id=%ld] scratchpad show", home_id);
    cover(home_id, f);
    crun();
    snprintf(home_on, sizeof home_on, "%s", f->name);
}

/* Home goes back to the scratchpad. by_app: an app opened (it fills the hole);
 * else the hole goes too: Home hides while on it, then the view goes to `go`
 * (NULL: the screen before the hole, or after it for the first), and sway drops
 * the empty workspace it leaves. The only screen keeps Home: refused */
static void home_hide(int by_app, const char *go)
{
    if (!home_on[0]) return;
    Ws *hw = hole[0] ? ws_named(hole) : NULL;
    if (hw && !by_app) {
        char to[80] = "";
        if (go) snprintf(to, sizeof to, "%s", go);
        else {
            Ws *t = ws_num(hw->num - 1);
            if (!t) t = ws_num(hw->num + 1);
            if (!t) for (int i = 0; i < nws && !t; i++) if (&ws[i] != hw) t = &ws[i];
            if (!t) { WARN("home: the only screen is empty: Home stays until an app opens"); return; }
            snprintf(to, sizeof to, "%s", t->name);
        }
        if (!hw->focused) cadd("workspace \"%s\"", hw->name);
        cadd("[con_id=%ld] move scratchpad", home_id);
        cadd("workspace \"%s\"", to);
    } else cadd("[con_id=%ld] move scratchpad", home_id);
    hole[0] = 0;
    home_on[0] = 0;
    crun();
}

/* `next`: where the next new window goes */
static void next_set(const char *m)
{
    Ws *f = ws_focused();
    next_mode = 0;
    if (!f) return;
    if (!strcmp(m, "new")) next_mode = 'n';
    else if (!strcmp(m, "here")) {
        if (f->nv >= APPS_PER_WS) { WARN("next here: screen %s is full", f->name); return; }
        next_mode = 'h';
    } else if (!strcmp(m, "hole")) {
        if (!hole[0]) { WARN("next hole: no empty screen"); return; }
        next_mode = 'o';
    } else { WARN("next %s: new, here or hole", m); return; }
    snprintf(next_ws, sizeof next_ws, "%s", f->name);
    next_ms = mono_ms();
    /* a sway that can open the window there itself: no other window is resized on the way, and
     * the window knows its size before it draws (spec 030). Else fresh() moves it */
    if (!sway_places()) return;
    char to[80], c[120];
    if (next_mode == 'n') {
        long at = insert_after(f->num);
        crun();
        snprintf(to, sizeof to, "%ld", at);
        held_num = at;
        held_ms = next_ms;
    } else snprintf(to, sizeof to, "%s", next_mode == 'o' ? hole : next_ws);
    snprintf(c, sizeof c, "glassine_next \"%s\"", to);
    if (sway_says(c)) next_mode = 0;
    LOG("next %s: sway opens it on %s", m, to);
}

/* the highest tiled view id of the last pass (a higher one is new) */
static int seen_init;
static long seen_view;

/* new tiled windows: `next` sends the first where it was asked to go; any hides
 * Home (filling the hole if it is there) and ends immersive on the screen it lands
 * on (the immersive one covers the screen: the new one would open unseen, and the
 * 4-apps rule waits while a screen is full). 1: something moved (read again) */
static int fresh(void)
{
    long nid = 0, top = seen_view, before = seen_view;
    Ws *nw = NULL;
    for (int i = 0; i < nws; i++)
        for (int a = 0; a < ws[i].nv; a++) {
            long id = ws[i].v[a].id;
            if (id > top) top = id;
            if (seen_init && id > seen_view && (!nid || id < nid)) { nid = id; nw = &ws[i]; }
        }
    seen_view = top;
    if (!seen_init) { seen_init = 1; return 0; }
    if (!nid) return 0;
    char where[64];
    snprintf(where, sizeof where, "%s", nw->name);
    int did = 0;
    if (next_mode && nid != launch_view) {
        char mode = next_mode;
        next_mode = 0;
        if (mono_ms() - next_ms > NEXT_MS) LOG("next: forgotten (over 10 s)");
        else if (mode == 'n') {
            Ws *from = ws_named(next_ws);
            long at = insert_after(from ? from->num : nw->num);
            char to[32];
            snprintf(to, sizeof to, "\"%ld\"", at);
            move_to_ws(nid, nw, to);
            cadd("workspace \"%ld\"", at);
            cadd("[con_id=%ld] focus", nid);
            snprintf(where, sizeof where, "%ld", at);
            LOG("next new: window %ld on a new screen %ld", nid, at);
            did = 1;
        } else {
            const char *to = mode == 'o' ? hole : next_ws;
            Ws *t = to[0] ? ws_named(to) : NULL;
            if (t && t != nw && t->nv < APPS_PER_WS) {
                char tq[80];
                snprintf(tq, sizeof tq, "\"%s\"", t->name);
                move_to_ws(nid, nw, tq);
                cadd("workspace \"%s\"", t->name);
                cadd("[con_id=%ld] focus", nid);
                snprintf(where, sizeof where, "%s", t->name);
                did = 1;
            }
            LOG("next %s: window %ld to %s", mode == 'o' ? "hole" : "here", nid, t ? t->name : "(gone)");
        }
        crun();
        if (did && !read_tree()) return 1;  /* (the focus moved: home_hide must see it) */
    }
    for (int i = 0; i < nws; i++)       /* where the new ones are now: an immersive one there ends */
        for (int a = 0; ws[i].fullscreen && a < ws[i].nv; a++)
            if (ws[i].v[a].id > before && !ws[i].v[a].fullscreen) {
                LOG("workspace %s: window %ld opened: immersive ends", ws[i].name, ws[i].v[a].id);
                unfull_ws(&ws[i]);
                crun();
                did = 1;
                break;
            }
    if (home_on[0]) {                   /* an app opened: Home hides */
        if (hole[0] && strcmp(hole, where)) home_hide(0, where);    /* not into the hole: it goes */
        else home_hide(1, NULL);
        did = 1;
    }
    return did;
}

/* the empty screen (FR-040): the focused screen has no apps (the session starts on
 * one, its last app closed, the view went to an empty one) -> it stays, Home on it.
 * Home left anywhere but on the focused screen hides (an empty screen under it
 * goes). Home mapped tiled goes to the scratchpad. 1: changed. A launch never
 * leaves the focused screen empty on the way (its placeholder is a tiled view
 * there; `next` moves a window and the view in one command list) */
static int empty_screen(void)
{
    if (home_tiled && home_id) {
        cadd("[con_id=%ld] move scratchpad", home_id);
        crun();
        return 1;
    }
    Ws *f = ws_focused();
    if (home_on[0] && f && strcmp(home_on, f->name)) {
        LOG("home: the view left it (%s): hidden", home_on);
        if (hole[0] && !strcmp(hole, home_on)) home_hide(0, f->name);
        else home_hide(1, NULL);
        return 1;
    }
    if (hole[0] && !ws_named(hole)) hole[0] = 0;
    if (hole[0] && f && !strcmp(hole, f->name) && f->nv) hole[0] = 0;   /* (filled) */
    if (!f || !home_id || hole[0] || f->nv) return 0;
    for (int i = 0; i < f->nf; i++) if (f->f[i].id != home_id) return 0;
    LOG("workspace %s: no apps: empty, under Home", f->name);
    snprintf(hole, sizeof hole, "%s", f->name);
    if (!home_on[0]) home_show();
    return 1;
}

/* an app closes. A long-hidden one is frozen (glassine-bgprio) and wouldn't see the
 * request until the person goes to it: thawed first, as glassine-shell's be_close does */
static void app_close(long id)
{
    struct sockaddr_un a = { .sun_family = AF_UNIX };
    snprintf(a.sun_path, sizeof a.sun_path, "/run/glassine-bgprio.sock");
    char m[32];
    int n = snprintf(m, sizeof m, "thaw %ld", id), fd = socket(AF_UNIX, SOCK_DGRAM | SOCK_CLOEXEC, 0);
    if (fd >= 0) {
        if (sendto(fd, m, n, MSG_DONTWAIT, (struct sockaddr *)&a, sizeof a) != n && errno != ENOENT && errno != ECONNREFUSED)
            WARN("thaw %ld: %s", id, strerror(errno));
        close(fd);
    }
    cadd("[con_id=%ld] kill", id);
}

/* scrclose: every app on screen n closes, the screen goes (the view first leaves it) */
static void scr_close(long n)
{
    Ws *w = ws_num(n);
    if (!w) { WARN("scrclose %ld: no such screen", n); return; }
    if (ws_count() < 2) { WARN("scrclose %ld: the last screen stays", n); return; }
    if (hole[0] && !strcmp(hole, w->name)) { home_hide(0, NULL); return; }
    if (w->focused) {
        Ws *t = ws_num(n - 1);
        if (!t) t = ws_num(n + 1);
        if (home_on[0]) { cadd("[con_id=%ld] move scratchpad", home_id); home_on[0] = 0; }
        if (t) cadd("workspace \"%s\"", t->name);
    }
    for (int a = 0; a < w->nv; a++) app_close(w->v[a].id);
    for (int a = 0; a < w->nf; a++) if (w->f[a].id != home_id) app_close(w->f[a].id);
    crun();
}

/* (tests, GLASSINE_SWAYD_TEST=1) the line of that level dragged to fraction f */
static void test_drag(int level, double f)
{
    handles_update(0);
    for (int j = 0; j < div_n; j++)
        if (div_now[j].level == level) {
            HandleDef d = div_now[j];
            hd_dragged(&d, hd_snap(&d, (int)lround(d.a0 + f * d.alen - GAP / 2.0)));
            return;
        }
    WARN("testdrag: no line of level %d", level);
}

static void command(char *m)
{
    LOG("command: %s", m);
    unsigned long a, b;
    int lv, side;
    long n;
    double f;
    char dir[8];
    if (sscanf(m, "place %lx %lx %7s", &a, &b, dir) == 3) { place((long)a, (long)b, dir); return; }
    if (sscanf(m, "newscreen %lx %d", &a, &lv) == 2) { new_screen((long)a, lv); return; }
    if (sscanf(m, "swaphalves %lx", &a) == 1) { swap_halves((long)a); return; }
    if (sscanf(m, "swapin %lx", &a) == 1) { swap_in((long)a); return; }
    if (sscanf(m, "cross %lx", &a) == 1) { cross((long)a); return; }
    if (sscanf(m, "direction %lx", &a) == 1) { direction((long)a); return; }
    if (sscanf(m, "full %lx", &a) == 1) { full((long)a); return; }
    if (!strcmp(m, "full")) {           /* the focused window (keys.conf: Super+F) */
        long fv = 0;
        for (int i = 0; i < nws; i++)
            for (int k = 0; ws[i].focused && k < ws[i].nv; k++) if (ws[i].v[k].focused) fv = ws[i].v[k].id;
        if (fv) full(fv);
        else WARN("full: no focused window of a screen's layout");
        return;
    }
    /* the keyboard as the input method (wvkbd --im --notify): it has the seat's one */
    if (!strcmp(m, "osk im")) { hd_im_release(); return; }
    if (sscanf(m, "testkbd %d", &lv) == 1) {         /* (tests) a physical keyboard, as kbd_update finds one */
        if (!getenv("GLASSINE_SWAYD_TEST")) return;
        if (lv && !kbd_attached && osk_auto_shown) osk_set(0);
        kbd_attached = lv;
        return;
    }
    if (sscanf(m, "osk field %d", &lv) == 1) { osk_field(lv == 1); return; }
    if (sscanf(m, "osk focus %d %ld", &lv, &n) == 2) {
        int shown = osk_auto_shown;
        hd_text_report(lv == 1, (int)n);
        if (lv == 1 && shown && osk_auto_shown) osk_refocus((int)n);   /* the same show, a new field */
        return;
    }
    if (sscanf(m, "testcontact %7s", dir) == 1) {   /* (tests) the last contact */
        if (!getenv("GLASSINE_SWAYD_TEST")) return;
        if (!strcmp(dir, "near")) pen_near();
        else *(!strcmp(dir, "pen") ? &pen_at : &finger_at) = mono_ms();
        return;
    }
    if (!strcmp(m, "osk focus 0")) { hd_text_report(0, 0); return; }
    if (!strcmp(m, "osk changed")) { hd_text_report_changed(); return; }
    if (sscanf(m, "scrmove %ld %d", &n, &lv) == 2) { scr_move(n, lv); return; }
    if (sscanf(m, "scrclose %ld", &n) == 1) { scr_close(n); return; }
    if (sscanf(m, "next %7s", dir) == 1) {
        next_set(dir);
        glassine_shell((const char *[]){ "placed" }, 1);    /* the shell opens the placeholder now */
        return;
    }
    if (sscanf(m, "home %7s", dir) == 1) {
        if (!strcmp(dir, "show") || (!strcmp(dir, "toggle") && !home_on[0])) home_show();
        else if (!strcmp(dir, "hide") || !strcmp(dir, "toggle")) home_hide(0, NULL);
        return;
    }
    if (sscanf(m, "testdrag %d %lf", &lv, &f) == 2) {
        if (getenv("GLASSINE_SWAYD_TEST")) test_drag(lv, f);
        return;
    }
    if (sscanf(m, "swap %lx %lx", &a, &b) == 2) {
        swap_ids((long)a, (long)b);
    } else if (sscanf(m, "swapdir %7s", dir) == 1) {
        int dx = !strcmp(dir, "left") ? -1 : !strcmp(dir, "right"), dy = !strcmp(dir, "up") ? -1 : !strcmp(dir, "down");
        long f = 0, n = (dx || dy) ? neighbour(dx, dy) : 0;
        for (int i = 0; i < nws && n; i++)
            for (int k = 0; ws[i].focused && k < ws[i].nv; k++) if (ws[i].v[k].focused) f = ws[i].v[k].id;
        if (n && f) swap_ids(f, n);
        else LOG("swapdir %s: no tile that way", dir);
    } else if (!strncmp(m, "apps?", 5)) {   /* glassine-epdd-desktop (re)started: the app list again */
        app_list_sent[0] = 0;
    } else if (sscanf(m, "turn %lx", &a) == 1) {       /* the overview's Turn: both levels the other way */
        int ia;
        Ws *wa = ws_of_view((long)a, &ia);
        Keep *k = wa ? keep_of(wa->name) : NULL;
        if (!k || k->n < 2) return;
        k->orient[0] = !k->orient[0];
        k->orient[1] = !k->orient[1];
        build(k); crun();
    } else if (sscanf(m, "orient %d %d", &lv, &side) == 2 && lv >= 0 && lv <= 1) {
        for (int i = 0; i < nws; i++) {
            if (!ws[i].focused) continue;
            Keep *k = keep_of(ws[i].name);
            if (!k) return;
            k->orient[lv] = side != 0;
            if (k->n == 4) k->orient[!lv] = !k->orient[lv];   /* the quarters: one split each way */
            build(k); crun();
        }
    }
}

/* ---- main ---------------------------------------------------------------------------------- */
static volatile sig_atomic_t quit;
static void on_term(int s) { (void)s; quit = 1; }

/* Home when it no longer covers its workspace's area (the output turned, the
 * keyboard came or went): over it again. 1: changed */
static int covers(void)
{
    int did = 0;
    for (int i = 0; i < nws; i++) {
        if (home_on[0] && !strcmp(home_on, ws[i].name) && memcmp(home_r, ws[i].r, sizeof home_r)) { cover(home_id, &ws[i]); did = 1; }
    }
    if (did) crun();
    return did;
}

/* ---- an app's preferred mode (spec 001 FR-063) ------------------------------------------ */
/* ~/.config/glassine/app-modes (glassine-settings writes it): "DESKTOP_ID immersive" per
 * line, '#' comments; read again when it changes. 1: id (lower case, ".desktop" dropped)
 * opens immersive */
static int mode_immersive(const char *id)
{
    static char ids[32][96];
    static int nids;
    static struct timespec mt;
    static int read_once;
    char path[512];
    const char *h = getenv("HOME");     /* (glassine-settings writes it there, as the gestures file) */
    snprintf(path, sizeof path, "%s/.config/glassine/app-modes", h ? h : "");
    struct stat sb;
    int there = stat(path, &sb) == 0;
    if (!there) nids = 0, read_once = 0;
    else if (!read_once || sb.st_mtim.tv_sec != mt.tv_sec || sb.st_mtim.tv_nsec != mt.tv_nsec) {
        mt = sb.st_mtim;
        nids = 0;
        FILE *f = fopen(path, "r");
        char l[256];
        while (f && fgets(l, sizeof l, f) && nids < 32) {
            *strchrnul(l, '#') = 0;
            char a[96], m[32];
            if (sscanf(l, "%95s %31s", a, m) != 2 || strcasecmp(m, "immersive")) continue;
            for (char *q = a; *q; q++) *q = tolower((unsigned char)*q);
            size_t n = strlen(a);
            if (n > 8 && !strcmp(a + n - 8, ".desktop")) a[n - 8] = 0;
            snprintf(ids[nids++], sizeof ids[0], "%s", a);
        }
        if (f) fclose(f);
        LOG("app-modes: %d apps open immersive", nids);
    }
    read_once = there;
    char want[96];
    snprintf(want, sizeof want, "%s", id);
    size_t n = strlen(want);
    if (n > 8 && !strcmp(want + n - 8, ".desktop")) want[n - 8] = 0;
    for (int i = 0; i < nids; i++) if (!strcasecmp(ids[i], want)) return 1;
    return 0;
}

/* new tiled windows: one whose app opens immersive (its placeholder's desktop id, else
 * a word of its app id / class, Flatpak id included) goes immersive once it has its
 * tile (laid out: the app is told its tile first, then the panel). Each window once;
 * the ones there when swayd starts, dialogs (floating) and Home never. 1: changed */
static int app_modes(void)
{
    static int init;
    static long seen, pend[16];
    static int npend;
    long top = seen;
    for (int i = 0; i < nws; i++)
        for (int a = 0; a < ws[i].nv; a++) {
            const View *v = &ws[i].v[a];
            if (v->id > top) top = v->id;
            if (init && v->id > seen && !v->ph_pid && npend < 16) pend[npend++] = v->id;
        }
    seen = top;
    if (!init) { init = 1; return 0; }
    int did = 0, k = 0;
    for (int j = 0; j < npend; j++) {
        int ia;
        Ws *w = ws_of_view(pend[j], &ia);
        if (!w) continue;                   /* gone (or floating now: never) */
        Keep *kp = keep_of(w->name);
        int in = 0;
        for (int q = 0; kp && q < kp->n; q++) if (kp->order[q] == pend[j]) in = 1;
        if (!in || (kp->n >= 2 && !kp->built)) { pend[k++] = pend[j]; continue; }   /* not in its tile yet */
        const View *v = &w->v[ia];
        if (v->fullscreen) continue;
        char why[96] = "";
        for (int s2 = 0; s2 < 16 && s2 < nsubst; s2++)
            if (subst[s2].id == v->id && mode_immersive(subst[s2].did)) snprintf(why, sizeof why, "%s", subst[s2].did);
        if (!why[0]) {
            char c[sizeof v->cls];
            snprintf(c, sizeof c, "%s", v->cls);
            for (char *save, *t = strtok_r(c, " ", &save); t && !why[0]; t = strtok_r(NULL, " ", &save))
                if (mode_immersive(t)) snprintf(why, sizeof why, "%s", t);
        }
        if (!why[0]) continue;
        LOG("window %ld (%s): opens immersive (app-modes: %s)", v->id, v->cls, why);
        unfull_ws(w);
        cadd("[con_id=%ld] fullscreen enable", v->id);
        did = 1;
    }
    npend = k;
    if (did) crun();
    return did;
}

static void settle_state(void)
{
    /* the rules until nothing changes (each may move windows: re-read) */
    for (int round = 0; round < 8 && read_tree(); round++) {
        keep_prune();
        if (full_migrate()) continue;
        ph_arm();
        ph_substitute();
        if (fresh()) continue;
        if (full_dialogs()) continue;
        if (dialogs()) continue;
        if (empty_screen()) continue;
        if (overflow()) continue;
        if (renumber()) continue;
        layout_all();
        if (covers()) continue;
        if (app_modes()) continue;
        break;
    }
    if (read_tree()) { hints(); handles_update(0); home_send(0); }
}

/* ---- the size of the interface (spec 012; swayd-size.c) ---------------------------------
 * Every active output gets its factor as its scale: its density (the size it reports when
 * plausible, else the one kept for it, else the fallback) times the design pixel's length
 * at its interface size (~/.config/glassine/ui-size). What the compositor then has (it
 * keeps 120ths) is published in $XDG_RUNTIME_DIR/glassine/output-scale, the main output's
 * line first, and left as sway commands in ~/.cache/glassine/sway-output-scale.conf, which
 * the session's sway config includes: the next session starts at these scales. At the
 * start, on every output event (a display added again gets its kept size at once) and
 * when ui-size or output-density change. The panel daemon is asked for one full refresh
 * after the main output's factor changed, and after the text size did
 * (~/.config/glassine/text-size: the drawn programs redraw themselves). */
static char scale_pub[SZ_MAXOUT * 320];
static long full_due;                   /* mono_ms: the full refresh to ask for then (0: none) */
#define FULL_AFTER_MS 400               /* the drawn programs redraw first */
static int size_wd = -1;                /* the inotify watch of the config directory */

static void scale_conf_write(void)
{
    const char *x = getenv("XDG_CACHE_HOME"), *h = getenv("HOME");
    char dir[400], p[512], t[520];
    if (x && *x == '/') snprintf(dir, sizeof dir, "%s", x);
    else if (h && *h) snprintf(dir, sizeof dir, "%s/.cache", h);
    else return;
    mkdir(dir, 0700);
    snprintf(p, sizeof p, "%s/glassine", dir);
    mkdir(p, 0700);
    snprintf(p, sizeof p, "%s/glassine/sway-output-scale.conf", dir);
    snprintf(t, sizeof t, "%s.tmp", p);
    FILE *f = fopen(t, "w");
    if (!f) return;
    fprintf(f, "# the scales glassine-swayd applied last (spec 012): the session starts at them\n");
    for (int pass = 0; pass < 2; pass++)        /* the main output first (glassine-swayd --dpi-scale reads it) */
        for (int i = 0; i < nouts; i++)
            if ((i == main_out) == (pass == 0)) fprintf(f, "output %s scale %.6f\n", outs[i].name, sz_quant(outs[i].scale));
    if (fclose(f) || rename(t, p)) unlink(t);
}

/* the text scale of whole-scale-only apps started from now on (GDK_DPI_SCALE, spec 012
 * FR-032): the main output's remainder, into D-Bus activation's environment when it
 * differs from what is in effect. That environment can't lose a variable again: back
 * at a whole factor it gets 1 (no change to an app), never set at all when the
 * session started without one. The shell sets it for what it starts itself
 * (glassine-shell: app_env), the session for sway's own (glassine-session-sway). */
static void dpi_scale_update(void)
{
    static char cur[16];
    static int init;
    if (!init) {
        const char *e = getenv("GDK_DPI_SCALE");
        snprintf(cur, sizeof cur, "%s", e ? e : "");
        init = 1;
    }
    if (main_out < 0) return;
    char want[16];
    if (!sz_text_scale(outs[main_out].scale, want, sizeof want)) {
        if (!*cur || !strcmp(cur, "1")) return;
        snprintf(want, sizeof want, "1");
    }
    if (!strcmp(want, cur)) return;
    char kv[40];
    snprintf(kv, sizeof kv, "GDK_DPI_SCALE=%s", want);
    snprintf(cur, sizeof cur, "%s", want);
    WARN("whole-scale apps started from now on: %s", kv);
    pid_t p = fork();                   /* (SIGCHLD ignored: no zombie) */
    if (p == 0) {
        execlp("dbus-update-activation-environment", "dbus-update-activation-environment", kv, (char *)NULL);
        _exit(127);
    }
}

static void size_apply(void)
{
    double main_was = main_out >= 0 ? outs[main_out].scale : 0;
    char main_name[64] = "";
    if (main_out >= 0) snprintf(main_name, sizeof main_name, "%s", outs[main_out].name);
    hd_sync();                          /* an output just added: its reported size */
    for (int round = 0; round < 3; round++) {
        read_outputs(1);
        int set = 0;
        for (int i = 0; i < nouts; i++) {
            const SzOut *z = &outs[i];
            if (!sz_differs(z->scale, z->want)) continue;
            WARN("output %s (%s): %.3f px/mm (%s), interface size %d %%: scale %.4f (was %.4f)", z->name, z->key,
                 z->density, ui_density_source_name(z->source), z->percent, z->want, z->scale);
            cadd("output %s scale %.6f", z->name, z->want);
            set = 1;
        }
        if (!set) break;
        crun();
    }
    if (sz_publish(NULL, outs, nouts, scale_pub, sizeof scale_pub) > 0) {
        scale_conf_write();
        LOG("output-scale published (%d outputs)", nouts);
    }
    dpi_scale_update();
    if (main_out >= 0 && *main_name && !strcmp(main_name, outs[main_out].name) && main_was > 0 &&
        sz_differs(main_was, outs[main_out].scale))
        full_due = mono_ms() + FULL_AFTER_MS;
}

static void full_send(void)
{
    full_due = 0;
    int fd = open(EPDD_CTL, O_WRONLY | O_NONBLOCK | O_CLOEXEC);
    if (fd < 0) return;                 /* no panel daemon: nothing to refresh */
    if (write(fd, "full\n", 5) != 5) LOG("full: FIFO write failed");
    close(fd);
    LOG("full refresh asked");
}

/* the config directory watched (made when missing: the files are replaced by rename) */
static void size_init(int ino)
{
    char p[512];
    if (!ui_size_file(p, sizeof p)) return;
    char *sl = strrchr(p, '/');
    if (!sl) return;
    *sl = 0;
    char *up = strrchr(p, '/');
    if (up && up != p) { *up = 0; mkdir(p, 0700); *up = '/'; }
    mkdir(p, 0700);
    if (ino >= 0) size_wd = inotify_add_watch(ino, p, IN_MOVED_TO | IN_CLOSE_WRITE | IN_CREATE | IN_DELETE);
    if (size_wd < 0) WARN("%s not watched: a new interface size waits for the next output event", p);
    size_apply();
}

/* Home's app_id (see home_app) and the rule that keeps it in the scratchpad from its map */
static void home_init(void)
{
    const char *e = getenv("GLASSINE_HOME_APP_ID");
    char b[128] = "";
    if (e && *e) snprintf(b, sizeof b, "%s", e);
    else {
        FILE *f = fopen("/etc/glassine/home-app", "r");
        if (f) { if (!fgets(b, sizeof b, f)) b[0] = 0; fclose(f); }
        b[strcspn(b, " \t\r\n")] = 0;
    }
    if (*b) snprintf(home_app, sizeof home_app, "%s", b);
    char re[sizeof home_app];
    snprintf(re, sizeof re, "%s", home_app);
    for (char *q = re; *q; q++) if (!isalnum((unsigned char)*q) && *q != '_' && *q != '-') *q = '.';
    cadd("for_window [app_id=\"^%s$\"] move scratchpad", re);
    crun();
    LOG("home: app_id %s", home_app);
}

int main(int argc, char **argv)
{
    if (argc == 4 && !strcmp(argv[1], "--kbd-test")) {      /* (host test) */
        char *ij = read_file(argv[2]), *dev = read_file(argv[3]), names[512];
        json_object *in = ij ? sj_parse(ij) : NULL;
        int n = kbd_scan(in, dev, names, sizeof names);
        printf("%d%s%s\n", n, n ? " " : "", names);
        return 0;
    }
    if (argc >= 2 && argc <= 3 && !strcmp(argv[1], "--dpi-scale")) {     /* (glassine-session-sway) */
        char b[16];
        if (sz_text_scale(argc == 3 ? atof(argv[2]) : sz_cached_main(NULL), b, sizeof b)) printf("%s\n", b);
        return 0;
    }
    if (argc == 8 && !strcmp(argv[1], "--size-test")) {     /* (host test) */
        SzOut z = { .w_px = atoi(argv[4]), .h_px = atoi(argv[5]), .w_mm = atof(argv[6]), .h_mm = atof(argv[7]) };
        snprintf(z.name, sizeof z.name, "%s", argv[2]);
        snprintf(z.key, sizeof z.key, "%s", argv[3]);
        sz_plan(&z, NULL, NULL, NULL);
        printf("%.4f %s %d %.6f\n", z.density, ui_density_source_name(z.source), z.percent, z.want);
        return 0;
    }
    if (argc > 1 && argv[1][0] != '-') {                    /* a command for the running one */
        char m[256];
        size_t o = 0;
        for (int i = 1; i < argc && o < sizeof m; i++) o += snprintf(m + o, sizeof m - o, "%s%s", i > 1 ? " " : "", argv[i]);
        const char *rt = getenv("XDG_RUNTIME_DIR");
        struct sockaddr_un sa = { .sun_family = AF_UNIX };
        snprintf(sa.sun_path, sizeof sa.sun_path, "%s/glassine-swayd", rt && *rt ? rt : "/tmp");
        int fd = socket(AF_UNIX, SOCK_DGRAM | SOCK_CLOEXEC, 0);
        if (fd < 0 || sendto(fd, m, strlen(m), 0, (struct sockaddr *)&sa, sizeof sa) < 0) {
            fprintf(stderr, "glassine-swayd: not running (%s)\n", sa.sun_path);
            return 1;
        }
        return 0;
    }
    for (int i = 1; i < argc; i++) if (!strcmp(argv[i], "-v")) verbose = 1;
    settle = getenv("GLASSINE_SWAYD_SETTLE") && atoi(getenv("GLASSINE_SWAYD_SETTLE"));
    cmd_fd = sipc_open();
    ev_fd = sipc_open();
    if (cmd_fd < 0 || ev_fd < 0) { fprintf(stderr, "glassine-swayd: no sway IPC ($SWAYSOCK)\n"); return 1; }
    uint32_t t;
    char *ok;
    if (!sipc_send(ev_fd, SIPC_SUBSCRIBE, "[\"window\",\"workspace\",\"output\",\"input\"]") || !(ok = sipc_recv(ev_fd, &t))) {
        fprintf(stderr, "glassine-swayd: subscribe failed\n");
        return 1;
    }
    free(ok);
    const char *rt = getenv("XDG_RUNTIME_DIR");
    struct sockaddr_un sa = { .sun_family = AF_UNIX };
    snprintf(sa.sun_path, sizeof sa.sun_path, "%s/glassine-swayd", rt && *rt ? rt : "/tmp");
    unlink(sa.sun_path);
    int sfd = socket(AF_UNIX, SOCK_DGRAM | SOCK_CLOEXEC | SOCK_NONBLOCK, 0);
    if (bind(sfd, (struct sockaddr *)&sa, sizeof sa)) { perror("glassine-swayd: bind"); return 1; }
    signal(SIGTERM, on_term);
    signal(SIGINT, on_term);
    signal(SIGPIPE, SIG_IGN);
    signal(SIGCHLD, SIG_IGN);           /* glassine-osk runs (hd_text_focus): no zombies */
    hd_fd = hd_init();                  /* (the outputs' reported sizes come from there) */
    int ino = inotify_init1(IN_NONBLOCK | IN_CLOEXEC);
    size_init(ino);                     /* the outputs' scales first */
    read_tree();
    home_init();
    /* the shell's theme, and the on-screen keyboard's state (area_arm) */
    if (ino >= 0 && rt && *rt) inotify_add_watch(ino, rt, IN_MOVED_TO | IN_CLOSE_WRITE | IN_CREATE | IN_DELETE);
    settle_state();
    home_send(1);
    kbd_update();
    contact_open();
    LOG("running%s", hd_handles() ? " (drag handles)" : "");
    while (!quit) {
        hd_flush();
        struct pollfd pf[4 + OSK_TAP_DEVS + CONTACT_DEVS] = { { ev_fd, POLLIN, 0 }, { sfd, POLLIN, 0 }, { hd_fd, POLLIN, 0 }, { ino, POLLIN, 0 } };
        int nt = ntap, nc = ncontact;
        for (int i = 0; i < nt; i++) pf[4 + i] = (struct pollfd){ tap_fd[i], POLLIN, 0 };
        for (int i = 0; i < nc; i++) pf[4 + nt + i] = (struct pollfd){ contact_fd[i], POLLIN, 0 };
        int area_due, tw = tap_wait(), aw = area_wait(&area_due);
        int wait = tw < 0 ? aw : aw < 0 || tw < aw ? tw : aw;
        if (area_due) wait = 0;
        if (full_due) {
            long fw = full_due - mono_ms();
            if (fw < 0) fw = 0;
            if (wait < 0 || fw < wait) wait = (int)fw;
        }
        if (poll(pf, 4 + nt + nc, wait) < 0) { if (errno == EINTR) continue; break; }
        if (full_due && mono_ms() >= full_due) full_send();
        for (int i = 0; i < nc; i++) if (pf[4 + nt + i].revents & POLLIN) contact_read(i);
        for (int i = 0; i < nt; i++) if (pf[4 + i].revents & POLLIN) tap_read(i);
        tap_wait();
        if (pf[2].revents & (POLLIN | POLLHUP | POLLERR)) {
            if (!hd_dispatch()) { fprintf(stderr, "glassine-swayd: Wayland gone\n"); goto out; }
            if (hd_lost()) { WARN("a handle surface was closed: placing the handles again"); if (read_tree()) handles_update(1); }
        }
        int resize = 0;                 /* an interface size, a kept density or the outputs changed */
        if (pf[3].revents & POLLIN) {
            char b[4096];
            ssize_t l;
            int theme = 0;
            while ((l = read(ino, b, sizeof b)) > 0)
                for (char *q = b; q < b + l;) {
                    struct inotify_event *ie = (struct inotify_event *)q;
                    if (ie->wd == size_wd) {
                        if (ie->len && (!strcmp(ie->name, "ui-size") || !strcmp(ie->name, "output-density"))) resize = 1;
                        if (ie->len && (!strcmp(ie->name, "text-size") || !strcmp(ie->name, "font"))) full_due = mono_ms() + FULL_AFTER_MS;
                    } else {
                        if (ie->len && !strcmp(ie->name, "glassine-shell.theme")) theme = 1;
                        if (ie->len && !strcmp(ie->name, "glassine-osk.shown")) area_arm();
                    }
                    q += sizeof *ie + ie->len;
                }
            if (theme) hd_theme_changed();
        }
        int dirty = area_due;
        if (pf[0].revents & (POLLIN | POLLHUP | POLLERR)) {
            /* this event and whatever else is queued: one pass for all */
            do {
                char *m = sipc_recv(ev_fd, &t);
                if (!m) { fprintf(stderr, "glassine-swayd: sway gone\n"); goto out; }
                json_object *j = sj_parse(m);
                free(m);
                const char *ch = j ? sj_str(j, "change") : NULL;
                if (t == SIPC_EV_INPUT) {      /* a device came or went: no layout change */
                    if (ch && (!strcmp(ch, "added") || !strcmp(ch, "removed"))) { kbd_update(); contact_open(); }
                } else if (ch && strcmp(ch, "title") && strcmp(ch, "mark") && strcmp(ch, "urgent")) dirty = 1;
                if (t == SIPC_EV_OUTPUT) { area_arm(); resize = 1; }   /* turned: the layer surfaces lay themselves out after */
                json_object_put(j);
                pf[0].revents = 0;
            } while (poll(pf, 1, 0) > 0 && (pf[0].revents & POLLIN));
        }
        if (resize) { size_apply(); dirty = 1; }
        if (pf[1].revents & POLLIN) {
            char m[256];
            ssize_t l;
            while ((l = recv(sfd, m, sizeof m - 1, 0)) > 0) {
                m[l] = 0;
                if (!strncmp(m, "osk ", 4)) {   /* the keyboard's focus reports: every keystroke
                                                 * sends one; no tree read, no relayout here */
                    command(m);
                    continue;
                }
                if (read_tree()) command(m);
                dirty = 1;
            }
        }
        if (dirty) settle_state();
    }
out:
    unlink(sa.sun_path);
    return 0;
}
