TARGET = gebench_cube_probe
OBJS = psp-cube-probe.o
VPATH = ../../tools
CFLAGS = -O2 -G0 -Wall -Werror -DGE_BENCH_SCENE_SOURCE='"$(abspath ../../../ge-bench/device/scene/main.c)"'
LIBS = -lpspgum_vfpu -lpspgu -lpspvfpu -lpsppower -lm
EXTRA_TARGETS = EBOOT.PBP
PSP_EBOOT_TITLE = ge-bench cube probe
PSPSDK = $(shell psp-config --pspsdk-path)
include $(PSPSDK)/lib/build.mak
