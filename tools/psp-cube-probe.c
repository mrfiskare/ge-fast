/* SPDX-License-Identifier: GPL-3.0-or-later */
/* Diagnostic-only wrapper about the pinned ge-bench PSP scene. */
#include <pspdisplay.h>
#include <pspkernel.h>
#include <stdio.h>

static int observed_setbuf(void *, int, int, int);
#define sceDisplaySetFrameBuf observed_setbuf
#include GE_BENCH_SCENE_SOURCE
#undef sceDisplaySetFrameBuf

static unsigned masks[360];
static unsigned flips;

static int observed_setbuf(void *addr, int stride, int format, int sync) {
    int rc = sceDisplaySetFrameBuf(addr, stride, format, sync);
    if (rc < 0 || flips >= 360 || !addr || stride != 512 || format != PSP_DISPLAY_PIXEL_FORMAT_8888) return rc;
    /* Only the 16-cube GE phase. The scene syncs the GE before this call.
       Test the first 360 actual submissions, not elapsed time. */
    const volatile unsigned *p = addr;
    unsigned mask = 0;
    for (unsigned row = 0; row < 2; ++row) for (unsigned col = 0; col < 8; ++col) {
        int x = 240 + ((int)col * 4 - 14) * 235 / 18;
        int y = row ? 162 : 110;
        unsigned empty = 1;
        for (int dy = -1; dy <= 1; ++dy) for (int dx = -1; dx <= 1; ++dx)
            if ((p[(y+dy)*stride+x+dx] & 0x00ffffff) != 0x00302010) empty = 0;
        mask |= empty << (row*8+col);
    }
    /* A black frame is independently identifiable by its background sample. */
    masks[flips++] = mask | ((p[0] & 0x00ffffff) == 0 ? 0x10000 : 0);
    if (flips == 360) {
        int fd = sceIoOpen(DIR "cube-mask.dat", PSP_O_WRONLY | PSP_O_CREAT | PSP_O_TRUNC, 0777);
        if (fd >= 0) { sceIoWrite(fd, masks, sizeof(masks)); sceIoClose(fd); }
    }
    return rc;
}
