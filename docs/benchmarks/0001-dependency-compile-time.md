# B-0001: Clean compile time of candidate graphics/windowing/math dependencies

**Question:** what does each candidate third-party crate cost in clean build time and dependency
count? (Input to the graphics-API and dependency-policy ADRs; "fast compilation" is a project goal.)

**Date:** 2026-12-15 · **Machine:** cloud VM, 4 vCPU Intel Xeon @ 2.30 GHz (AVX-512), 15 GB RAM ·
**Toolchain:** rustc 1.97.0 · **Linker:** system default (`cc`), not lld · **Git commit:** n/a
(scratch crates outside the repo).

## Method

One binary crate per candidate with a single dependency at its default features and a trivial
`main`. For each: `cargo fetch` (network excluded from timing), `rm -rf target`, then time
`cargo build` (debug) and, again from clean, `cargo build --release`. Dependency count is
`cargo tree -e normal --prefix none | sort -u | wc -l`. One sample per configuration.

**Caveat (noise):** 7 research agents were active on the same 4 cores during the run, so these are
**upper bounds** with unknown variance from a single sample. Use them for order-of-magnitude
comparison only; re-measure with the benchmark harness before any fine-grained decision.

## Results (raw file: `results/0001-dep-compile-time.raw.txt`)

| Crate (default features) | Unique crates in tree | Clean debug build | Clean release build |
|---|---:|---:|---:|
| glam 0.30   | 2  | 5.0 s  | 5.4 s  |
| ash 0.38    | 4  | 10.9 s | 11.5 s |
| winit 0.30  | 83 | 26.0 s | 41.4 s |
| wgpu 31     | 86 | 29.7 s | 60.3 s |

## Interpretation

- `ash` (raw Vulkan bindings) is ~3x cheaper to compile than `wgpu` in debug and ~5x in release,
  with 4 vs 86 crates in the tree. wgpu's default features enable several backends and the naga
  shader translator; a feature-trimmed wgpu was **not measured** here.
- `winit` alone pulls 83 crates; a hand-written platform layer (X11/Wayland/Win32) would avoid them
  at the cost of engineering effort.
- These costs are paid once per clean build; incremental builds of engine crates that depend on them
  are not affected by their size. Incremental build cost is not measured here.
