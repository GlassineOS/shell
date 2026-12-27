// SPDX-License-Identifier: GPL-2.0-or-later
// im FIFO LOG: an input method for the tests. Lines from FIFO: "text TEXT", "pre TEXT", "del BYTES".
// LOG gets what the field says about itself: on PURPOSE HINT, off, and around TEXT.
#include <fcntl.h>
#include <poll.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <wayland-client.h>
#include "input-method-unstable-v2-client-protocol.h"

static struct wl_seat *seat;
static struct zwp_input_method_manager_v2 *manager;
static struct zwp_input_method_v2 *im;
static uint32_t serial, purpose, hint, told;
static int on, was;
static char around[4096], said[4096];
static FILE *lg;

static void activate(void *d, struct zwp_input_method_v2 *i) { on = 1; was = 0; purpose = hint = 0; around[0] = said[0] = 0; }
static void deactivate(void *d, struct zwp_input_method_v2 *i) { on = 0; }
static void surrounding(void *d, struct zwp_input_method_v2 *i, const char *t, uint32_t c, uint32_t a) { snprintf(around, sizeof around, "%s", t); }
static void cause(void *d, struct zwp_input_method_v2 *i, uint32_t c) {}
static void content(void *d, struct zwp_input_method_v2 *i, uint32_t h, uint32_t p) { hint = h; purpose = p; }
static void done(void *d, struct zwp_input_method_v2 *i) {
    serial++;
    // (from one field to the next it stays on)
    if (on != was || (on && told != purpose * 65536 + hint)) on ? fprintf(lg, "on %u %u\n", purpose, hint) : fprintf(lg, "off\n");
    told = purpose * 65536 + hint;
    if (on && *around && strcmp(around, said)) fprintf(lg, "around %s\n", around);
    strcpy(said, around);
    was = on;
    fflush(lg);
}
static void unavailable(void *d, struct zwp_input_method_v2 *i) { exit(3); }
static const struct zwp_input_method_v2_listener listener = { activate, deactivate, surrounding, cause, content, done, unavailable };

static void global(void *d, struct wl_registry *r, uint32_t name, const char *face, uint32_t v) {
    if (!strcmp(face, wl_seat_interface.name)) seat = wl_registry_bind(r, name, &wl_seat_interface, 1);
    if (!strcmp(face, zwp_input_method_manager_v2_interface.name)) manager = wl_registry_bind(r, name, &zwp_input_method_manager_v2_interface, 1);
}
static void gone(void *d, struct wl_registry *r, uint32_t name) {}
static const struct wl_registry_listener registry = { global, gone };

int main(int n, char **a) {
    struct wl_display *dp = wl_display_connect(NULL);
    if (n < 3 || !dp || !(lg = fopen(a[2], "w"))) return 1;
    wl_registry_add_listener(wl_display_get_registry(dp), &registry, NULL);
    wl_display_roundtrip(dp);
    if (!seat || !manager) return 2;
    im = zwp_input_method_manager_v2_get_input_method(manager, seat);
    zwp_input_method_v2_add_listener(im, &listener, NULL);
    struct pollfd p[2] = { { wl_display_get_fd(dp), POLLIN, 0 }, { open(a[1], O_RDWR), POLLIN, 0 } };
    FILE *in = fdopen(p[1].fd, "r");
    setvbuf(in, NULL, _IONBF, 0);
    char l[512];
    for (;;) {
        wl_display_flush(dp);
        poll(p, 2, -1);
        if (p[0].revents && wl_display_dispatch(dp) < 0) return 0;
        if (!(p[1].revents & POLLIN) || !fgets(l, sizeof l, in)) continue;
        l[strcspn(l, "\n")] = 0;
        if (!strncmp(l, "text ", 5)) zwp_input_method_v2_commit_string(im, l + 5);
        if (!strncmp(l, "pre ", 4)) zwp_input_method_v2_set_preedit_string(im, l + 4, strlen(l + 4), strlen(l + 4));
        if (!strncmp(l, "del ", 4)) zwp_input_method_v2_delete_surrounding_text(im, atoi(l + 4), 0);
        zwp_input_method_v2_commit(im, serial);
    }
}
