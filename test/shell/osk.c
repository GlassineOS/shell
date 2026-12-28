/* osk — a stand-in for the on-screen keyboard (test/shell/sleep.sh): a grey surface 160
 * logical px high at the bottom, on the overlay layer with that much exclusive zone, the
 * pointer's presses on it as lines "press" on stdout.
 *
 * SPDX-License-Identifier: GPL-2.0-or-later */
#define _GNU_SOURCE
#include <stdio.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>
#include <wayland-client.h>
#include "wlr-layer-shell-unstable-v1-client-protocol.h"

#define H 160

static struct wl_compositor *comp;
static struct wl_shm *shm;
static struct wl_seat *seat;
static struct zwlr_layer_shell_v1 *lsh;
static struct wl_surface *surf;

static void global(void *d, struct wl_registry *r, uint32_t name, const char *i, uint32_t v)
{
    if (!strcmp(i, "wl_compositor")) comp = wl_registry_bind(r, name, &wl_compositor_interface, 4);
    else if (!strcmp(i, "wl_shm")) shm = wl_registry_bind(r, name, &wl_shm_interface, 1);
    else if (!strcmp(i, "wl_seat")) seat = wl_registry_bind(r, name, &wl_seat_interface, 1);
    else if (!strcmp(i, "zwlr_layer_shell_v1")) lsh = wl_registry_bind(r, name, &zwlr_layer_shell_v1_interface, 1);
}
static void global_gone(void *d, struct wl_registry *r, uint32_t name) {}
static const struct wl_registry_listener reg = { global, global_gone };

static void configure(void *d, struct zwlr_layer_surface_v1 *ls, uint32_t serial, uint32_t w, uint32_t h)
{
    zwlr_layer_surface_v1_ack_configure(ls, serial);
    size_t size = (size_t)w * h * 4;
    int fd = memfd_create("osk", 0);
    if (fd < 0 || ftruncate(fd, size)) return;
    uint32_t *px = mmap(NULL, size, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0);
    if (px == MAP_FAILED) return;
    for (size_t i = 0; i < (size_t)w * h; i++) px[i] = 0xff909090;
    struct wl_shm_pool *p = wl_shm_create_pool(shm, fd, size);
    wl_surface_attach(surf, wl_shm_pool_create_buffer(p, 0, w, h, w * 4, WL_SHM_FORMAT_ARGB8888), 0, 0);
    wl_surface_damage_buffer(surf, 0, 0, w, h);
    wl_surface_commit(surf);
    wl_shm_pool_destroy(p);
    close(fd);
}
static void closed(void *d, struct zwlr_layer_surface_v1 *ls) {}
static const struct zwlr_layer_surface_v1_listener ls_lis = { configure, closed };

static void enter(void *d, struct wl_pointer *p, uint32_t s, struct wl_surface *f, wl_fixed_t x, wl_fixed_t y) {}
static void leave(void *d, struct wl_pointer *p, uint32_t s, struct wl_surface *f) {}
static void motion(void *d, struct wl_pointer *p, uint32_t t, wl_fixed_t x, wl_fixed_t y) {}
static void button(void *d, struct wl_pointer *p, uint32_t s, uint32_t t, uint32_t b, uint32_t state)
{
    if (state) { puts("press"); fflush(stdout); }
}
static void axis(void *d, struct wl_pointer *p, uint32_t t, uint32_t a, wl_fixed_t v) {}
static const struct wl_pointer_listener ptr_lis = { .enter = enter, .leave = leave, .motion = motion, .button = button, .axis = axis };

int main(void)
{
    struct wl_display *d = wl_display_connect(NULL);
    if (!d) return 1;
    wl_registry_add_listener(wl_display_get_registry(d), &reg, NULL);
    wl_display_roundtrip(d);
    if (!comp || !shm || !seat || !lsh) return 1;
    wl_pointer_add_listener(wl_seat_get_pointer(seat), &ptr_lis, NULL);
    surf = wl_compositor_create_surface(comp);
    struct zwlr_layer_surface_v1 *ls = zwlr_layer_shell_v1_get_layer_surface(lsh, surf, NULL, ZWLR_LAYER_SHELL_V1_LAYER_OVERLAY, "osk");
    zwlr_layer_surface_v1_add_listener(ls, &ls_lis, NULL);
    zwlr_layer_surface_v1_set_size(ls, 0, H);
    zwlr_layer_surface_v1_set_anchor(ls, ZWLR_LAYER_SURFACE_V1_ANCHOR_BOTTOM | ZWLR_LAYER_SURFACE_V1_ANCHOR_LEFT |
                                         ZWLR_LAYER_SURFACE_V1_ANCHOR_RIGHT);
    zwlr_layer_surface_v1_set_exclusive_zone(ls, H);
    wl_surface_commit(surf);
    while (wl_display_dispatch(d) >= 0) ;
    return 0;
}
