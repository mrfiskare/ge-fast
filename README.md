<p align="center"><img src="docs/assets/banner.svg" alt="ge-fast banner: three forward chevrons in increasing brightness" width="760"></p>

# ge-fast

A workbench of small, measured, independently reviewable optimizations to ge-gxm's command decoding, vertex processing, state handling and GXM submission, without a competing renderer.

**Status: paused since 29 December 2026.** What was found here went into ge-gxm; the handed-over patches are kept on
`claude/project-thread-ywm5f2`. The host workbench replays generated workloads against a selected `ge-gxm`
revision. Production renderer changes live upstream in `ge-gxm`.

## Purpose

Once ge-gxm is integrated and measured, the remaining cost of drawing each frame natively
must be found and cut without changing the picture. ge-fast holds the benchmarks, isolated experiments,
attribution and regression tests. Production optimizations land in ge-gxm (or the fork) as small patches
tied to an exact base revision; this repository never carries a permanent copy of the renderer.

## Scope and non-goals

- **In scope:** profiling command decode, vertex decoding and transform, shader and pipeline
  selection, state changes, render-target switches and synchronization; patches with before/after data;
  scalar/SIMD equivalence tests.
- **Non-goals:** a second renderer, a fork of ge-gxm's tree, a parallel texture cache (use ge-cache), a
  rewrite of transport (use ge-capture), and quality, resolution, precision or frameskip trade-offs
  counted as wins.

## Ecosystem position

The ecosystem draws PSP games at the Vita's native 960×544 with GXM, alongside Sony's untouched PSP GE
(dual rendering), in an optimized fork of [NativeRes](https://github.com/Divi-0/adrenaline-native-res).

| Repository | Role | Status |
|---|---|---|
| [ge-gxm](https://github.com/mrfiskare/ge-gxm) | PSP GE → Vita GXM translation core | Paused since 29 December 2026: accurate, but too slow in heavy games |
| [ge-bench](https://github.com/mrfiskare/ge-bench) | Baselines, profiling and regression measurements | In use, on a real Vita with real games too |
| [adrenaline-native-res](https://github.com/mrfiskare/adrenaline-native-res) | Integration fork of NativeRes; holds the current renderer, KZODG | Feature work paused for a review, 31 December 2026 |
| [ge-capture](https://github.com/mrfiskare/ge-capture) | Low-overhead, faithful live GE capture and transport | Implemented in the fork for ge-gxm; documentation only; paused |
| [ge-cache](https://github.com/mrfiskare/ge-cache) | Graphics resource reuse and invalidation | First work merged into ge-gxm; documentation only; paused |
| **ge-fast** (this repository) | Measured performance patches for ge-gxm | Patches taken into ge-gxm; paused |
| [ge-present](https://github.com/mrfiskare/ge-present) | Nonblocking frame delivery and pacing | Implemented for the ge-gxm build; paused |
| [ge-vita-companion](https://github.com/mrfiskare/ge-vita-companion) | Optional access to a physical Vita for hardware checks | In use |

Current direction: since 29 December 2026 the renderer under development is KZODG, in
[adrenaline-native-res](https://github.com/mrfiskare/adrenaline-native-res/tree/main/kzodg). It doesn't use ge-gxm, so the
repositories that served the ge-gxm build are paused, not abandoned.

## Build and test

Run `cargo test --workspace` for the synthetic workload checks. To time the actual GE frontend on
Linux/WSL, build the selected sibling revision with its pinned nightly and link the runner:

```sh
(cd ../ge-gxm && CARGO_TARGET_DIR=build/rust cargo +nightly-2026-10-01 build --locked --release)
cargo run --release --bin ge-fast-workload -- heavy target/heavy.ram
cc -O2 -Wall -Wextra -Werror -I../ge-gxm/include tools/frontend.c \
  ../ge-gxm/build/rust/release/libgefront.a -lm -o target/frontend
target/frontend target/heavy.ram
```

The sibling's `.deps/nativeres` must first be provisioned by `sh tools/build.sh host` in that
repository. Repeat with `fps60` or `grid16`, and with an independent checkout of the baseline
`ge-gxm` revision. Each run resets GE state outside the timed interval, discards five warmup
iterations, and reports p50/p95/p99 over 101 samples. The callback counts are **not** GXM draw
counts. The cube scenes match the size class of the live benchmarks, not their rendered workload.

For visual triage, `python tools/check_cubes.py FRAMES.rgb --cubes 16` flags
blank GE frames and background at cube centres in packed RGB24 readbacks.
Exclude the CPU-gradient phase before using it. To probe the original PSP
framebuffer instead, build the separate diagnostic EBOOT with the PSP SDK:

```sh
mkdir -p target/psp-cube-probe
make -C target/psp-cube-probe -f ../../tools/psp-cube-probe.mk
```

Run the diagnostic EBOOT with the `fps60` scene through the authorized bench
transport. It writes `cube-mask.dat` in the scene directory: 360 little-endian
32-bit records in animation-phase order, with low 16 bits marking empty centres
and bit 16 marking a black corner. This samples PSP VRAM at submission, not
Vita presentation. Do not use this EBOOT for timing measurements.

## Acceptance criteria

- Small, production-ready optimizations come with before/after data and no correctness regressions.
- The 52 CI and full available corpus pass with the original tolerances, never loosened.
- Each change has a documented source revision, license and application instructions.
- If no measurable win is found, the reason is documented and existing code is kept.

The full implementation brief, including the shared engineering rules, is in
[initial-one-shot.md](initial-one-shot.md). The verified upstream sources are listed in
[docs/references.md](docs/references.md).

## License and attribution

GPL-3.0-or-later; see [LICENSE](LICENSE). No third-party code is included at the scaffold stage. Code
later adapted from NativeRes (GPL-3.0-or-later) or PPSSPP (GPL-2.0-or-later) will keep its notices and
record its source revision. Game data, firmware and third-party frame dumps are never committed. This is
an independent community project, not affiliated with Sony or with the upstream projects it builds on.

## Contributing

Issues and pull requests are welcome. Keep changes small and measured. Include the commands you ran and
their real output, report host, Vita3K and hardware results separately, and never commit game content or
private dumps.

## AI disclosure

AI assistance is used for project planning, documentation and development. AI-generated changes are subject to testing and review; no claim of hardware validation is made without measured evidence. Contributions and issue reports are welcome.
