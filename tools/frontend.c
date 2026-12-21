/* SPDX-License-Identifier: GPL-3.0-or-later */
/* Linux/WSL microbenchmark for ge-gxm's frontend, with no GXM backend. */
#define _POSIX_C_SOURCE 200809L
#include "ge.h"
#include <stdio.h>
#include <stdlib.h>
#include <time.h>

enum { RAM = 1 << 20, VRAM = 2 << 20, WARMUP = 5, SAMPLES = 101 };
static uint8_t ram[RAM], vram[VRAM];
typedef struct { unsigned draws, vertices; } Counts;

static const uint8_t *read_guest(void *unused, uint32_t addr, uint32_t n) {
    (void)unused;
    uint32_t r = addr - 0x08000000u, v = addr - 0x04000000u;
    if (r < RAM && n <= RAM - r) return ram + r;
    if (v < VRAM && n <= VRAM - v) return vram + v;
    return NULL;
}

static int draw(void *user, const GeVertex *v, uint32_t n, const GeRaster *r) {
    (void)v;
    (void)r;
    Counts *c = user;
    ++c->draws;
    c->vertices += n;
    return 0;
}

static uint64_t now(void) {
    struct timespec t;
    if (clock_gettime(CLOCK_MONOTONIC, &t)) { perror("clock_gettime"); exit(1); }
    return (uint64_t)t.tv_sec * 1000000000 + t.tv_nsec;
}

static int compare(const void *p, const void *q) {
    uint64_t a = *(const uint64_t *)p, b = *(const uint64_t *)q;
    return (a > b) - (a < b);
}

int main(int argc, char **argv) {
    if (argc != 2) { fprintf(stderr, "usage: frontend GUEST_RAM\n"); return 2; }
    FILE *f = fopen(argv[1], "rb");
    if (!f) { perror(argv[1]); return 1; }
    int valid = fread(ram, 1, RAM, f) == RAM && fgetc(f) == EOF && !ferror(f);
    fclose(f);
    if (!valid) { fprintf(stderr, "expected exactly %d guest RAM bytes\n", RAM); return 1; }
    Ge *ge = ge_create();
    if (!ge) return 1;
    uint64_t times[SAMPLES];
    Counts counts = {0}, expected = {0};
    int rc = 0;
    for (unsigned i = 0; i < WARMUP + SAMPLES; ++i) {
        ge_reset(ge);
        counts = (Counts){0};
        uint64_t t = now();
        rc = ge_start(ge, 0x08000000u);
        if (!rc) rc = ge_run(ge, 0, 65536, read_guest, draw, &counts);
        uint64_t dt = now() - t;
        if (rc || !counts.draws || (i && (counts.draws != expected.draws || counts.vertices != expected.vertices))) {
            fprintf(stderr, "invalid replay: rc=%d fault=%08x callbacks=%u\n", rc, ge_fault(ge), counts.draws);
            ge_destroy(ge);
            return 1;
        }
        expected = counts;
        if (i >= WARMUP) times[i-WARMUP] = dt;
    }
    ge_destroy(ge);
    qsort(times, SAMPLES, sizeof(*times), compare);
    printf("samples=%u callbacks=%u vertices=%u p50_us=%.2f p95_us=%.2f p99_us=%.2f\n",
        SAMPLES, counts.draws, counts.vertices,
        times[50] / 1000.0, times[95] / 1000.0, times[99] / 1000.0);
    return 0;
}
