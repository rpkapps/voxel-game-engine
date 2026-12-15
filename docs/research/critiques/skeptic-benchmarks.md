# Critique: performance methodology (reports 01, 02, 03, 05, 06)

Phase-1 cross-critique. Date: 2026-12-15. Repo commit when written: `c4f1070`.

**Lens.** I read these reports as a sceptical performance methodologist. I looked for numbers
without a derivation, budgets that do not close, a missing low-end story, claims that cannot be
tested, and experiments that would not separate the candidates. Reports 01, 02, 03, 05 and 06 are
the targets. Report 07 §4.3–4.4 (budgets) and §2.1 (tiers and scenarios) and report 04's summary
were read for the cross-subsystem budgets. The two earlier critiques, `gpu-performance.md` and
`destruction-physics.md`, were skimmed so that their findings are referenced here rather than
repeated.

**Evidence legend** (the same tags the team uses):

- **[READ]**: I read the source in this session.
- **[SNIPPET]**: I saw only a search result or an abstract.
- **[RECALLED]**: from memory and not verified here. Check it before it drives a decision.
- **[MEASURED]**: produced by this critique's throwaway prototypes (§2), on this machine.
- **[ESTIMATE]**: arithmetic, with the derivation shown.
- **[TEAM-0n]**: a number taken from team report 0n, carrying that report's own tag.

**Machine and load.** Firecracker/KVM VM with 4 vCPUs of an Intel Xeon @ 2.30 GHz (family 6,
model 173). `lscpu` reports 2 MiB of L2 per core and **504 MiB of L3**, plus AVX-512 including
VPOPCNTDQ and VBMI2. It has 15 GB of RAM and Rust 1.97.0. Mesa 25.2.8 provides lavapipe and
RADV. During my runs **the load average was 9.5–11.9 on 4 vCPUs**: other agents were running.
My wall-time numbers are therefore noisier than the team's. I use them only to show
*instability* and *ratios measured inside one process*, never as absolute costs.

---

## 0. Verdict

The five reports are better than most phase-1 research. They label their evidence, measure what a
CPU can measure, report negative results (03's coarse and local stress solves; 05's unmet S3) and
mark GPU timings as unknown. Most byte counts, step counts, hash identities and iteration counts
are deterministic, and they are the strongest evidence in the whole set (§3).

The *timing* evidence behind the budgets is weaker than its presentation suggests. Five
methodological problems recur:

1. **"Core-ms" has no defined unit.** Every CPU budget (03 P6/§4.7, 05 §4.2, 06 §4.4) is in
   cores of *this* VM, and this VM is a 504 MiB-L3, AVX-512 server part. Prototypes were also
   built with inconsistent target flags:
   - 03 used `target-cpu=native` (AVX-512);
   - 01 and 05 used the x86-64 baseline, which has **no POPCNT instruction**.

   Rebuilding 03's own kernel for `x86-64-v3` (AVX2, which LOW and MID consumer CPUs have)
   changes its headline speed-up from **1.57× to 4.89×**, and its absolute cost by +44%
   [MEASURED, §2.3]. Neither the ratios nor the costs transfer to the tiers.
2. **The LOW CPU tick does not close by the reports' own numbers, and it is budgeted as average
   work rather than per-tick critical path.**
   - A LOW sprint needs about 35–39 core-ms of generation against an 8 core-ms target
     [ESTIMATE from TEAM-05].
   - Several rows are unbudgeted, among them fork-join dispatch, which costs up to 2.3–3.2 ms per
     tick at 06's own measured cost and phase cap.
   - Sub-rate solvers (water at 30 Hz, fire at 10–15 Hz) are averaged across ticks. Their
     per-tick spikes reach 2–5× the per-tick allowance.
3. **The structural solver cannot keep up with the destruction rates the goals call for.** One
   event on one building takes about 2.7 s of LOW quota, against the stated "0.3–2 s". A 10
   blasts/s storm needs 27× the L2 budget. Warm starts save only 7% [TEAM-03].
4. **GPU tier timings come from a scaling model whose inputs can partly be measured here but were
   not.** This VM has Mesa RADV, and its null device compiles WGSL to real Polaris, RDNA1 and
   RDNA3 ISA with no GPU attached. I measured register counts, occupancy and per-step
   instruction counts (§2.1). The same probe shows that **02's 8×4 workgroups would leave half
   of every RX 580 wave empty**: GCN only runs wave64 [MEASURED].
5. **Several decisions are made before the experiment that would decide them, and those
   experiments have no pre-registered pass/fail rule.** The main cases are 05's seed + journal
   (B-STR-2) and 03's L2 (B-ST-1). The scenario set has no fluid, fire or granular worst case,
   so 03's field budgets are never stressed.

None of this invalidates the architectures. It means the budget tables are **hypotheses in an
uncalibrated unit**. The cheapest fix is methodological:

- one baseline build target;
- a calibration of this VM against named tier CPUs;
- cache simulation pinned to consumer LLC sizes;
- offline ISA statistics for the AMD tiers;
- work-and-span accounting of the tick graph;
- a decision rule written down before each experiment runs.

---

## 1. Method

- **Read in full:** 01, 02, 03, 05 and 06.
- **Read in part:** 07 §1, §2.1, §4.2–4.5 and 04 §1.
- **Skimmed:** the two existing critiques (headings and verdicts).
- **Re-run:** three team prototypes, copied into my scratch directory. Reports 01, 02 and 03 own
  them. I rebuilt them unchanged except for compiler target flags, and for the output formatting
  of the tracer. The point was to test whether their conclusions survive a change of build target
  and of SIMD width.
- **Built:** one new probe that compiles WGSL through `naga` 31.0.1 into SPIR-V, then through
  Mesa RADV's null device (`RADV_FORCE_FAMILY`) into AMD ISA. It reads
  `VK_KHR_pipeline_executable_properties`.
- **Checked against sources:**
  - Jolt's "≈ 8% for cross-platform determinism" (03, 06): confirmed. "This will make the library
    approximately 8% slower" [READ, `Docs/Architecture.md`].
  - An AVX-512 share for Steam users: no figure found [SNIPPET search, no hit]. I rely instead on
    the CPU families named in §4/M6.

---

## 2. Measurements made for this critique

All prototypes live in `/tmp/claude-0/s/285910156668/scratchpad/proto-benchcritic/`. They are
throwaway code and not in the repo.

| Prototype | sha256 | What it is |
|---|---|---|
| `isa/src/trace.wgsl` | `1af09eedfab55da04336f1b521e456e646e5d288f7a20eb0cf5386d81485f46e` | My minimal two-level voxel DDA (brick table → 512-bit brick mask). No AADF, no cell mask, no LOD, no VB. A *lower bound* on any real `vx_trace` |
| `isa/src/main.rs` | `6503bec2bd1e124f76b2fcdceb85d14b959bfc588c337d0a347fa991fde488da` | naga WGSL→SPIR-V; ash; compute pipeline with `CAPTURE_STATISTICS_KHR`; prints executable statistics |
| `isa/src/bin_caps.rs` | `7f82c051f255e6d13a56f0769b8e95b1845fd7a5abc80845ca8fe38e8612225` | Prints the feature and limit bits that report 02 §8.4 lists as open |
| `physcopy/src/main.rs` | `cda50d97a8bf20b28e3578bad8903c7eb3d758daab4ae4f630aaca1c64fa43bf` | Report 03's `proto-physics`, unchanged, built for three CPU targets |
| `voxcopy/src/main.rs` | `adae961245bd1f760e02433ab42f7f502e096c14e36ed8dc102e62013fee1bdb` (identical to report 01's) | Report 01's `voxrep`, built for three CPU targets |
| `tracecopy/src/main.rs` | `a11235dcd457c2abca38b34472a92cda11733fbcf8e7cc6a1495631f94efcc80` | Report 02's `trace_bench`, with resolution as an argument and an 8×8 (wave64) utilisation added |

### 2.1 Offline AMD ISA statistics [MEASURED]

**Command:**

```
XDG_RUNTIME_DIR=… RADV_FORCE_FAMILY=<fam> VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/radeon_icd.json ./target/debug/isa
```

Add `RADV_DEBUG=shaders` to dump the ISA. `vulkaninfo` segfaults on the null device, but pipeline
creation works.

| Family (card class) | Wave | VGPRs | SGPRs | Waves/SIMD | Static instrs | Inner voxel-step loop: instrs (VALU / SALU / loads) | Brick-step loop incl. inner body |
|---|---|---|---|---|---|---|---|
| polaris10 (RX 480/580, LOW) | 64 | 36 | 48 | 7 | 319 | 58 (33 / 24 / 2) | 198 |
| navi10 (RX 5700) | 32 | 40 | 128 | 20 | 292 | 54 (29 / 24 / 2) | 185 |
| navi33 (RX 7600, MID-class) | 32 | 48 | 128 | 16 | 324 | 61 (27 / 33 / 2) | 204 |

What the dump shows:

- On every family the inner loop issues its occupancy load and immediately waits for it
  (`buffer_load_dword` … `s_waitcnt vmcnt(0)`). Each voxel step therefore exposes a full
  memory latency inside a wave, and only occupancy hides it.
- A scalar descriptor reload (`s_load_dwordx4`) sits inside the loop. That is a codegen artefact
  worth tracking.
- On Polaris the wave count per SIMD is min(10, ⌊256 / VGPRs rounded up to 4⌋). That gives
  ≤ 36 VGPRs → 7 waves; 37–40 → 6; 41–48 → 5; 49–64 → 4; 65–84 → 3; 85–128 → 2 [ESTIMATE from
  GCN's 256-VGPR budget and 4-register granularity, RECALLED; the 36 → 7 point is MEASURED]. A
  real `vx_trace` with AADF, two hierarchy levels, an LOD handoff and VB packing will add
  registers.

**Feature probe (`caps`).**

| Family | Subgroup size | int64 buffer atomics | Non-uniform binding arrays | f16 | `maxStorageBufferRange` | Ray query |
|---|---|---|---|---|---|---|
| polaris10 | **64 only** (min = max = 64) | yes | yes | **no** | 4 GiB | no |
| navi10 | 32–64 | yes | yes | yes | 4 GiB | no |
| navi33 | 32–64 | yes | yes | yes | 4 GiB | yes |

These are Linux RADV values. AMD's Windows driver and every NVIDIA card are not covered: there is
no offline NVIDIA compiler without the driver.

### 2.2 SIMD width and resolution sensitivity of report 02's step counts [MEASURED]

Report 02's `trace_bench`, mode T4 (AADF + 4³ cell mask), same world. Utilisation is
Σsteps / Σ(lanes · tile max). "eff" is mean steps / util, i.e. the lane-steps a SIMD pays.

| View | Resolution | util 32 (8×4) | util 64 (8×8) | eff 32 | eff 64 | Rays that hit |
|---|---|---|---|---|---|---|
| grazing 1.7 m | 960×544 | 0.64 | 0.58 | 38.2 | 42.3 | 0.58 |
| grazing 1.7 m | 1280×720 | 0.67 | 0.61 | 36.7 | 40.5 | 0.58 |
| grazing 1.7 m | 2560×1440 | 0.75 | 0.70 | 32.8 | 35.4 | 0.58 |
| aerial 25 m | 1280×720 | 0.62 | 0.57 | 43.2 | 47.1 | 0.75 |
| aerial 25 m | 2560×1440 | 0.67 | 0.62 | 40.3 | 43.4 | 0.75 |
| rubble 1.7 m | 1280×720 | 0.77 | 0.71 | 23.1 | 25.0 | 0.72 |
| rubble 1.7 m | 2560×1440 | 0.86 | 0.81 | 20.8 | 21.9 | 0.72 |

(The down-45° view behaves like the others: eff 32 41.9 at 720p against 38.0 at 1440p.)

Readings:

- Wave64 costs **5–11% more lane-steps** than wave32.
- LOW's 720p internal resolution costs **7–12% more** effective steps per ray than 1440p.
- In the three views that see sky, 25–42% of rays never hit, because they leave the 102 m test
  world. In a 2.2 km clipmap those horizon rays would keep stepping through coarser levels.

### 2.3 Build-target sensitivity of report 03's bit-plane moments [MEASURED]

Report 03's `moments` mode on 100,000 random bricks: 7 interleaved rounds per target, the first
dropped, medians with [min–max]. Ratios are taken inside one process. Load average was 11.5.

| `-C target-cpu=` | Naive ns/brick | Bit-plane ns/brick | Speed-up |
|---|---|---|---|
| `native` (AVX-512 + VPOPCNTDQ, as report 03 built it) | 225 [224–228] | 144 [142–147] | **1.57×** [1.52–1.58] |
| `x86-64-v3` (AVX2, BMI2, POPCNT: LOW/MID consumer CPUs) | 1,017 [971–1,069] | 208 [175–227] | **4.89×** [4.72–5.56] |
| `x86-64` (baseline: no POPCNT; how reports 01 and 05 built) | 1,250 [1,214–1,422] | 305 [303–360] | 4.03× [3.52–4.67] |

Report 03 cites "≈ 1.4–1.6×". On the target ISA the bit-plane method is about 5× better than
naive, so the conclusion strengthens. Its absolute cost, however, is **+44%** (208 against
144 ns). Every budget derived from it, such as "10⁴-brick fragment ≈ 1.5 ms", is optimistic for
LOW/MID by that factor.

### 2.4 Stability of report 01's edit and query table [MEASURED]

Two runs of report 01's `edits` mode per build target, at load average about 9.5.

| | Point query ns: ref / B8P / DAG | Carve r = 8 Mvox/s: B8P / ref / DAG | Carve r = 80 Mvox/s: B8P / ref / DAG |
|---|---|---|---|
| Report 01 (Table C) | 37–43 / 19–25 / 29–32 | 63–65 / 51 / 43–45 | 628–760 / 282–285 / 174–193 |
| x86-64, runs 1 and 2 | 37.8 / 25.1 / 34.9; 33.0 / 27.9 / 36.8 | 43 / 40 / 34; 63 / 51 / 44 | 754 / 285 / 174; 757 / 279 / 162 |
| x86-64-v3, runs 1 and 2 | 42.8 / 28.4 / 34.2; 46.2 / 25.9 / 55.3 | 68 / 70 / 40; 51 / 54 / 38 | 736 / 261 / 244; 435 / 222 / 182 |
| native, runs 1 and 2 | 72.9 / 51.0 / 84.7; 29.2 / 19.5 / 26.1 | 48 / 64 / 43; 73 / 91 / 64 | 456 / 224 / 257; 774 / 331 / 502 |

Readings:

- **Robust:** B8P beats the reference at r ≥ 40 in every run, by 1.6–3.0×.
- **Not robust:**
  - At r = 8 (20 cm, the bullet and tool scale) B8P is *slower* than the reference in 4 of 6 runs.
  - DAG against reference flips sign. In native run 2 the DAG is 1.5× faster than the reference
    at r = 80, the opposite of Table C.
  - The point-query time for one structure varies 2.6× between runs (19.5–51 ns).

These were heavily loaded runs, so they do not show that B8P is slower. They show that
single-run, same-session comparisons with margins under about 1.5× cannot be ranked on this
VM.

---

## 3. What is well-founded

- **01: the B8P byte counts.** They are deterministic, verified identical across three structures,
  and they rest on 1 M random probes. The 3.9–5.9× size advantage over the reference does not
  depend on VM noise. The B-FAR rule "≥ 2× VRAM at equal ray cost" is a model pre-registered
  decision rule.
- **02: the step counts and the bit-exact CPU reference tracer.** Steps are deterministic, and the
  T1→T4 ordering is large-margin, holding at 960×544, 720p and 1440p (§2.2). The meshing numbers
  (1.25–2.6× merge at cm scale) are a sound argument against static meshes. The `needs-real-gpu`
  labels are honest.
- **03:**
  - BCG connectivity at 65–95×: robust to any noise source here;
  - RBSM checked against Euler–Bernoulli;
  - iteration counts and the negative results for coarse and local stress solves, which are
    deterministic and decision-relevant;
  - exact integer water volume with a state hash.
- **05:**
  - the allocator study, a deterministic trace simulation;
  - codec ratios;
  - generator determinism across threads, key order and seams;
  - its open admission that S3 is not met.
- **06:**
  - the deterministic-reduction result (bit-pattern counts are deterministic evidence);
  - the large-margin compile-time results (crate split 3–4× on leaf edits; `opt-level` 0 against
    1);
  - the replay-first protocol design, which is the right foundation for reproducible benchmarks.

---

## 4. Findings (most severe first)

### H1 (high). "Core-ms" is an undefined unit, measured on an unrepresentative CPU with inconsistent build flags (01, 03, 05, 06)

**Claims affected:**

- 03 P6 (LOW 8 / MID 16 / HIGH 40 core-ms) and §4.7 (450 / 900 / 2,300 active bodies);
- 05 §4.2 ("4.3–4.6 cores");
- 06 §4.4 (the per-tier CPU table);
- 01 Table C (ns per query, Mvox/s).

**Problem.**

1. **Cache hierarchy.** This VM has 504 MiB of L3. Report 01's scenes (B8P ≈ 16 MB; the
   reference layout several times that) and report 03's structural matrix (~8–12 MB, below) fit
   entirely in it. A LOW CPU has 9–16 MB of L3 [RECALLED: i5-8400 9 MB; Ryzen 5 2600 2 × 8 MB].
   "Cache-miss-bound" times here are **L3-hit** times; on the tiers they are DRAM misses. The
   *direction* of a comparison may survive, but the magnitude does not.
2. **ISA.**
   - Report 03 built with `target-cpu=native` (AVX-512). The fingerprint is
     `"rustflags":["-C","target-cpu=native"]` in `proto-physics/target`.
   - Reports 01 and 05 built with no flags (`"rustflags":[]`), i.e. the x86-64 baseline **without
     POPCNT**, although B8P's rank lookups are popcount-bound.
   - LOW-tier CPUs have no AVX-512: Zen 1–3, and Intel client parts from Skylake to Comet Lake and
     from Alder Lake onwards [RECALLED].
   - §2.3 shows a 3× swing in a speed-up ratio and +44% in absolute cost from the target flag
     alone.
3. **Clock and IPC.** A 2.3 GHz server core against a 3.9–4.2 GHz desktop core with a different
   microarchitecture has an unknown ratio. No report gives one.

**Consequence.** The fragment budget (450 bodies), the generation gap (4.3–4.6 cores) and the
06 table are all in "this-VM cores". Their error against a LOW machine is unknown and could be
±2× either way.

**What settles it.**

1. **Here:** make `x86-64-v3` the benchmark baseline, with an explicit AVX-512 variant that is
   also equivalence-tested. Re-run 01 Table C, 03 §4.2/§4.4 and 05 §4.2 for both.
2. **Here:** rerun every memory-bound kernel under cachegrind with `--LL` pinned to 9, 16 and
   32 MiB, as report 07 recommends for CI, and report simulated LL misses per operation next to
   wall time.
3. **Here, then once on hardware:** define a calibration suite of 5–8 kernels: popcount-heavy,
   pointer-chasing, streaming, branchy scalar and f32 SIMD. Run it on this VM and once on a named
   LOW reference CPU and a named MID reference CPU. Publish per-tier conversion factors with
   ranges. Every core-ms budget is then stated in tier units.
4. **Decision rule:** no budget enters `ACCEPTANCE.md` without a tier conversion factor.

### H2 (high). The LOW CPU tick does not close, and it is budgeted as average work rather than per-tick critical path (06, with 03 and 05)

**Claim.** 06 §4.4: "LOW ≈ 24 of ~50 available." 07 adopts the table but uses (cores − 1)
workers, giving 37.5 core-ms.

**Ledger built from the reports' own numbers** (LOW, 60 Hz tick of 16.67 ms) [ESTIMATE]:

| Item | Budget in 06 | Need implied by the team's numbers | Derivation |
|---|---|---|---|
| Streaming and generation, sprint | 8 | **35–39** | 05 §4.1: LOW sprint LOD0 intake 550 m²/s ÷ 318–347 m²/s per core = 1.59–1.73 cores. Coarser levels add ×1.31–1.34 (05 MID split: 3.2–3.5 of 4.3–4.6 cores). Total 2.1–2.3 cores × 16.67 ms |
| Physics, structural, fields | 8 | per-tick peaks above average (next rows) | 03 §6.7 |
| Water step, 64 × 64 m at 10 cm, every second tick | (in 2.0 for fields) | **3.4–4.4 per even tick** | 409,600 columns × 8.3–10.7 ns [TEAM-03 measured rate] |
| Water, 100 × 100 m flood (no DS scenario covers it) | (in 2.0) | **8.3–10.7 per even tick** | 10⁶ columns × the same rate |
| Fire air grid, 131 k cells | (in 2.0) | **6.5 per fire tick** (every 4th tick at 15 Hz) | 03 §4.6: 50 ns/cell, an unmeasured estimate. 03 says 10 Hz in §4.6 and 15 Hz in §6.1 and §6.5 |
| Edit apply, re-encode, LOD parents, upload staging (01 §6.6) | **not budgeted** | carve alone ≈ 1 ms per 2 m blast; the derived work is unmeasured (01 B-EDIT-2) | TEAM-01 |
| N1 materialization on exposure (05) | **not budgeted** | ≈ 6 ms per 1 m blast | TEAM-05 estimate |
| N3 bake of a collapsed building | **not budgeted** | 7–9 core-s per 12.5 M voxels | destruction critique §2.2 [MEASURED there] |
| Fork-join dispatch | **not budgeted** | up to 50 phases × 46–63 µs = **2.3–3.2 per tick** | 06 §3.3 measured per 64-task fork-join on 4 threads; 06 caps phases at ≤ 50 per tick |
| GPU driver submission thread | **not budgeted** | unknown | — |
| Workers available | 06: cores − 2 = **2**; 07: cores − 1 = **3** | — | the two reports disagree |

**Problems.**

1. The streaming row is 4.3–4.8× short at LOW. Report 07 flagged this for MID; it is also true at
   LOW.
2. **Averages hide spikes.** Report 03 schedules fluids on even ticks, granular on odd ticks and
   fire at 15 Hz. Each is budgeted per *frame average*, but the frame-time criterion (07 PF-1:
   p99 ≤ T) is per tick. Unless every sub-rate solver is sliced evenly over its period, the
   per-tick peak is 2–4× the average.
3. **Work is budgeted; span is not.** The tick is a chain of dependent phases: edits → BCG →
   L0/L1 → fracture → rigid → fields. With 2 workers, the critical path, not the sum, sets the
   tick time. A ≤ 2 ms non-preemptible generation job (05 §6.9) holding both workers when the
   tick starts delays the whole chain.

**What settles it.**

1. **Here:** a *work-and-span* report for the tick graph. Record per-job instruction counts and
   dependencies during DS1–DS6 replays (plus the new DS7–DS9 in M4). Compute T₁ (work) and T∞
   (span), and Brent's bound T_p ≤ T₁/p + T∞ for p = 2 and 3. It is deterministic and runs here.
2. **Here, on an idle VM:** run the headless sim pinned to the 4 vCPUs, which is exactly LOW's
   core count. Run the real thread layout (main, audio RT, W workers, I/O). Report p99 tick wall
   time and blocked-wait time, with steal time recorded.
3. **Decision rule:** LOW passes if the p99 tick span is ≤ 12 ms in LOW-calibrated units (H1)
   with W = 2, every sub-rate solver's per-tick peak is ≤ 1.25× its average, and there are no
   blocking waits.

### H3 (high). Structural L2 latency is incompatible with sustained destruction, and the stated latency contradicts the LOW quota (03)

**Claims.**

- 03 §1: "latency, about 0.3–2 s, appears in game as 'creaking before collapse'".
- 03 §4.3: 0.26 core-s per building per damage event, based on "f32 SoA SIMD matvec at ≈ 6 ns
  per edge" and a coarse solve of "≈ 0.1–0.3 ms".
- 03 §6.4: the LOW L2 quota is 1.6 core-ms per tick.

**Problems.**

1. **Arithmetic** [ESTIMATE from TEAM-03]. 0.26 core-s ÷ 1.6 core-ms per tick = 163 ticks =
   **2.7 s on LOW for one event on one building**. That is outside the stated 0.3–2 s.
2. **Storms.**
   - At DS5 (10 blasts/s on one structure) demand is 10 × 0.26 = 2.6 core-s per second, against
     60 × 1.6 ms = 0.096 core-s per second of quota: **27× short**.
   - Warm starting saves only 6.6–7.6% [TEAM-03 measured], so successive events do not amortise.
   - The solver never converges while the storm lasts. No report states what is shown meanwhile
     or how events coalesce.
3. **Both inputs to 0.26 s are unmeasured, and one is optimistic on LOW.**
   - "6 ns/edge" has no derivation; the measured value is 25–40 ns in scalar f64.
   - Memory traffic per matvec, assuming 6×6 f32 blocks (144 B):
     - 57.7 k bonds × 144 B (coupling blocks) plus 27.6 k nodes × 144 B (diagonal blocks)
       ≈ 12.3 MB;
     - plus about 2 MB of vectors.
   - On a LOW CPU with 9–16 MB of L3 shared with everything else, this streams from DRAM. At an
     assumed 15–20 GB/s of single-core bandwidth [RECALLED], that is **0.7–1.0 ms per matvec
     against the 0.35 ms projected**.
   - On this VM the matrix fits in L3, so any measurement here will be optimistic unless
     cache-simulated (H1).
4. **Missed cheaper alternative.** 03 §2 P3 shows that the dominant real failure mode is bending
   of overhangs. Report 03's own exact integer moments (N2) allow a **statically determinate
   section check** (L1.5, §6) to detect it with no global solve.

**What settles it.**

1. **B-ST-1** with a pre-registered rule: report the core-ms to reach a 10⁻² residual on the
   27.6 k-node building, in LOW-calibrated units and with cachegrind at `--LL=9 MiB`.
   - **Pass if ≤ 48 core-ms** (= 0.5 s at 1.6 core-ms per tick).
   - Otherwise L2 is limited to statically indeterminate residual cases after L1.5, and the
     latency class is documented.
2. **New B-ST-6, storm:** DS5 on one building for 60 s. Report:
   - the backlog over time;
   - the time from the last event to converged stresses;
   - bonds whose failure was delayed by more than 1 s compared with an unlimited-budget
     reference run.

   It runs here, deterministically.
3. **B-ST-5:** L1.5 against RBSM on 03's cantilever, scenarios A, B and C, and an overhang suite
   (balcony, half-cut tree, bridge cut at one end). Report false negatives and false positives
   and µs per check.

### H4 (high). GPU tier timings rest on an uncalibrated model, and the cheapest discriminating evidence is runnable here but was not proposed (02)

**Claims.** 02 §4.4:

- GTX 1060 at 720p takes 1.2–3.1 ms, scaled from NAADF's 3090 Ti by FP32 lane throughput;
- "38.4 eff. lane-steps × ~35 instructions per step … real kernels lose 2–4× to latency and
  occupancy".

These numbers feed 07's P3 allocation of 3.0 / 2.0 / 1.0 ms.

**Problems.** `gpu-performance.md` M7 already argues that bandwidth and dependent loads dominate.
I add:

1. **The ALU model is not even wrong in one direction.**
   - Ampere's 10,752 "lanes" include 64 FP32-only lanes per SM. INT32 issues on only 64 lanes per
     SM. Pascal's 128 lanes per SM serve both [RECALLED].
   - For integer-heavy traversal the 3090 Ti : 1060 ALU ratio is 84 × 64 × 1.86 GHz :
     1,280 × 1.71 GHz = 1.0·10¹³ : 2.2·10¹² ≈ **4.6×, not 9.1×** [ESTIMATE].
   - Bandwidth gives 5.25× and L2 size 4× [RECALLED specs]. The 1060 estimate could be too
     pessimistic on ALU and too optimistic on memory at the same time.
2. **"~35 instructions per step" is unmeasured.** My *minimal* kernel already needs 27–33 VALU +
   24–33 SALU per inner step (54–61 instructions), and about 140 more per brick-level step
   [MEASURED §2.1]. Every step waits on its load in-wave, so occupancy decides the latency cost.
   The real kernel adds AADF decoding, a cell level, an LOD handoff and VB packing, so it can only
   be larger.
3. **Resolution and wave width move costs in the LOW direction.**
   - NAADF's throughput was measured at 2160p. At 720p the effective lane-steps per ray are
     7–12% higher than at 1440p [MEASURED §2.2], and more so against 2160p.
   - On wave64 hardware (RX 580) they are 5–11% higher again.
4. **The step counts are a lower bound for open-world views.** In the views that see sky, 25–42%
   of rays leave the 102 m test world. 02's own B2 adds the LOD handoff; until it does, the cross-check in §4.4 should not
   be used for budgets.

**What settles it.**

1. **New B-ISA, runs here.** For every `vx_trace` change, compile for polaris10, navi10 and navi33
   through the RADV null device. Record VGPRs, SGPRs, waves per SIMD, spills and static VALU per
   loop iteration.
   - **Pre-registered gate:** no spills; ≥ 5 waves/SIMD on Polaris (≤ 48 VGPRs); a JSON diff in
     CI.
   - This is a deterministic counter in class (a) of 07's evidence classes.
2. **B2+, runs here.** The CPU reference tracer with a GPU-like cache model: 32 B sectors, 64 B
   (GCN) and 128 B (NVIDIA/RDNA) lines, L1 16–128 KB, L2 1.5–24 MB. It reports bytes and
   dependent loads per ray in a 2.2 km clipmap world, including horizon views.
3. **B1 on real LOW and MID cards,** with the pass rule "p99 primary ≤ 3.0 ms (LOW, 720p)" fixed
   in advance. Then fit a model of ns = a·VALU + b·DRAM bytes + c·dependent loads on hardware
   (07's B-CAL), so that the counters from points 1 and 2 predict the other tiers.

### H5 (high). Seed + journal is adopted before its enabling measurement, and B-STR-2 as specified cannot decide it (05)

**Claim.** The authoritative world is the generator plus the journal. The generation gap is to
be closed by cache, prefetch, N1, N2 and "plausible but unmeasured" 4–8× SIMD gains (05 §4.2).

**Problems.**

1. **The decisive number is missing.**
   - The only measured generator is terrain only and 6.4 m tall.
   - Real content (trees, buildings with interiors, caves, and 06 N8's SDF programs with interval
     culling) costs more per m², by an unknown factor.
   - The SIMD gain is an estimate.
   - There is no LOW CPU to measure on (H1).
2. **B-STR-2 does not discriminate.** It asks whether an optimised generator can sustain ≥ 2×
   intake "on LOW CPUs", but it names no content mix, no LOW reference and no fallback trigger. A
   faster terrain-only generator would "pass" and say nothing about cities.
3. **An unexamined coupling.** The simulation window (05: 96, 128 or 192 m square at LOD0) is as
   large as the render LOD0 disc (MID 16,384 m² against 14,870 m²). Both drive LOD0 generation.
   Nobody measured how much LOD0 physics actually touches.
4. **An overlooked alternative: an integer-exact dual generator** (§6). If the generator is
   integer-only, which 05 N4 already proposes for occupancy, the GPU can produce render-only LOD0
   bit-identical to the CPU's. The CPU then materializes only the chunks that simulation touches.
   This attacks the largest CPU risk directly.

**What settles it.**

1. **B-STR-2 re-specified.** Use a content mix with a stated feature density: 50% terrain, 30%
   forest, 15% built-up and 5% ruins, as in 05 §4.4, with 2× vertical content. Run it in
   LOW-calibrated units.
   - **Pass rule:** sustained LOD0 m²/s ≥ LOW-sprint intake (550 m²/s) on ≤ 1 LOW core.
   - **Fail consequence:** a baked LOD0 for the playable area, or the dual generator.
2. **New B-GEN-X:**
   - port the integer generator to WGSL and check that it is bit-exact against the CPU on lavapipe
     (here);
   - record the chunks touched by physics and edits during the DS and ST replays, to get the CPU
     materialization load (here);
   - measure GPU m²/s on real cards.

### M1 (medium). Many timing comparisons are within the noise of this VM, and the ranking is unstable (01, 03, 05, 06)

**Evidence.** §2.4: at r = 8 B8P loses to the reference in 4 of 6 runs; DAG against reference
flips; point-query times swing 2.6× between runs. Report 07 measured 21–26% CV and up to 1.70×
between-process medians for memory-bound kernels.

**Claims that need re-measurement before an ADR cites them:**

- 01 Table C, r = 8, and point queries against the DAG (margins 1.2–1.7×);
- 03's preconditioner wall times (iteration counts are fine);
- 05's dismissal of a slow rubble decode run (589 MB/s) as "VM noise" without a rerun;
- 06's dispatch costs (58–63 µs; 5.4 ms when spinning).

**Settle, here:**

- use report 07's `vx-bench`, with interleaved A/B in ≥ 10 processes, a bootstrap CI and
  load and steal recorded;
- report a ranking only when the CI of the ratio excludes 1, with effect sizes;
- pin decisions on deterministic counters (Ir and simulated misses at a fixed LL) wherever the
  wall-time CI is wider than the effect.

### M2 (medium). Budgets rest on synthetic content from the same authors, and the same quantity has four estimates (01, 02, 05)

**Evidence.**

- **Mixed-brick density:** 76 per m² in 02's trace world against 226–228 per m² in 01/05 terrain,
  because of strata and pebbles: 3×.
- **Bytes per mixed brick:** about 100 B (B8P) against about 230 B (02's format, see
  `gpu-performance.md` F1).
- **World VRAM:**

  | Source | LOW / MID / HIGH |
  |---|---|
  | 01 | 0.235 / 0.82 / 2.8 GB |
  | 05 | 0.37 / 1.31 / 4.5 GB |
  | 02 | 0.6–3.2 GB (8 levels) |
  | 07 | 0.6 / 1.6 / 5.0 GB |

- **No literature comparison.** All scenes are 6.4–12.8 m tall. None is a literature scene, so
  B8P bytes cannot be checked against published SVDAG, NAADF or Aokana sizes.

**Settle, here (CPU):**

1. Voxelise at least one standard scene at 2.5 cm, for example Sponza from KhronosGroup's glTF
   samples on GitHub, plus San Miguel or Bistro if a licensed copy can be obtained.
2. Report the B8P bytes and the 02-format bytes next to the published numbers.
3. Add a 64 m-tall city block with interiors and a dense forest.
4. **Pre-registered rule:** if bytes per surface voxel on these differ by more than 1.5× from 01
   Table A, every VRAM row is re-derived before the ADR.

### M3 (medium). Determinism by blocking turns overload into hitches, and no metric counts them (05, 06)

**Claims.**

- 06 N2: the tick waits for a fixed-latency job that is late.
- 05 §6.3: a far edit is applied at the first tick when its footprint is resident, and the tick
  waits for that.

`destruction-physics.md` F4 covers the determinism side. This finding covers the frame-time side.

**Numbers from the reports** [ESTIMATE]:

- **Nav repair after DS4 (building collapse).**
  - 06 measured about 0.79 ms per dirty nav chunk (2.37 ms per 3.0 chunks).
  - An 11.2 m building whose rubble spreads to about 22 × 22 m covers about 19 chunk columns ×
    2 layers ≈ 38 chunks ≈ **30 core-ms**.
  - The LOW quota is 1 core-ms × 6 ticks = 6 core-ms per job window.
  - The tick blocks for the rest unless idle workers absorb it. Settle events then re-trigger it
    for seconds.
- **DS6 far edit (artillery at 500 m).**
  - A 2 m blast footprint is 20–30 LOD0 chunks × ~2 ms ≈ 40–60 core-ms.
  - The whole connected building that physics needs is about 300–450 LOD0 chunks (11.2 × 10 ×
    11.2 m in 1.6 m chunks, depending on alignment) × ~2 ms ≈ **0.6–0.9 core-s**. The 2 ms per
    chunk is 05's terrain rate; a building chunk is not measured.

**Settle.**

1. Add a `sim_stall_ms` work meter (07 N1) and assert 0 on DS1–DS9.
2. Specify a deterministic non-blocking policy:
   - (a) the due tick derives from a deterministic work estimate (dirty chunks × unit cost ÷
     quota), so large jobs get later due ticks; or
   - (b) for single-player, record job completion ticks as replay inputs, the way network
     messages are recorded, and reserve strict due ticks for lockstep.
3. Measure both on the DS replays, here.

### M4 (medium). Experiments without decision rules, and a scenario set with no fluid, fire or granular worst case (03, 05, 06; scenarios in 07)

**Problems.**

- B-ST-1's "fast enough", B-STR-2's "≥ 2× on LOW CPUs", B-RB-1's "p99 tick time with 1–4
  threads" on a shared VM, and B-ARCH-7's "≤ 3 s" need:
  - a unit (H1);
  - a pass rule;
  - a stated consequence of failure.
- B-RB-1's wall-time p99 on this VM is not discriminating (M1). It should report µs per body-tick
  in Ir and in calibrated units.
- B-TRAV-1's "distinct 64 B lines" uses CPU line size; GPU sectors and lines differ (H4).
- 05's fragmentation trace uses an invented destruction model (sizes ×U(0.9, 1.5)) and leaves
  fragment SBTs out of the shared pool.
- DS1–DS6 contain no water, fire or granular event, so 03's 2.0 core-ms field budget and its
  overload order ("coarsen fluid columns") are never exercised.

**Settle.** Add these scenarios:

- **DS7 dam breach:** a 100 × 100 m lake released; 10⁶ active columns.
- **DS8 forest fire front:** 1 km² of fuel, with the active-cell count logged.
- **DS9 sand avalanche:** 10⁴–10⁵ active 10 cm cells.

Assert *per-tick* field meters, not averages. Adopt the decision-rule table in §5. All of this
runs here.

### M5 (medium). 8×4 workgroups leave half of every RX 580 wave idle (02 §6.2.4)

**Evidence.** 02 specifies "8 × 4 pixel workgroup tiles", which is 32 invocations. RADV reports a
subgroup size of 64 only (min = max = 64) on Polaris [MEASURED §2.1]. A 32-invocation workgroup
therefore runs as one wave64 with 32 active lanes, halving ALU throughput and rays in flight per
wave slot on the LOW AMD card.

The lavapipe correctness runs cannot reveal this: lavapipe's subgroup size is 8.

**Settle.**

- Choose the workgroup size per adapter: 8×8 = 64 minimum on GCN, or always 64 with two 8×4
  ray tiles per workgroup.
- Use the §2.2 numbers (wave64 util 0.56–0.71 at 960×544 and 720p) for the divergence cost.
- B-ISA reports active lanes per wave.

### M6 (medium). The low-end story covers neither iGPUs nor 4-core/4-thread CPUs (02, 05, 06; tiers in 07)

**Problems.**

1. **iGPUs are LOW-tier but unmodelled.**
   - LOW explicitly includes "a recent iGPU", yet every LOW GPU estimate is for a GTX 1060.
   - An iGPU shares DRAM with the CPU. Dual-channel DDR4-3200 is 51.2 GB/s [ESTIMATE:
     2 × 8 B × 3,200 MT/s], 3.75× below the 1060's 192 GB/s, and it is contended by the CPU's
     streaming decode (05: up to 0.9–1.7 GB/s per core) and physics.
   - The 2 GB VRAM cap and the 3 GB RAM cap (07) come out of the same 8–16 GB. On an 8 GB machine
     the OS leaves essentially no reserve.
   - "Recent iGPU" spans roughly an order of magnitude, from Intel UHD-class to Radeon 780M-class
     [RECALLED].
2. **4C/4T CPUs.** On a 4-core/4-thread CPU, main + audio RT + 2 workers + the driver thread
   oversubscribe the cores. 06's own measurement shows what happens to spinning pools when that
   occurs (5.4 ms dispatch).
3. **AVX-512** is absent on LOW CPUs (H1). Report 01's N1 `vpcompressb` path is therefore a
   HIGH-only optimisation.

**Settle.**

- Split LOW into LOW-dGPU (GTX 1060 6 GB, 6C/6T, 16 GB) and LOW-iGPU (one named part with 16 GB),
  each with its own caps.
- Here: derive DRAM bytes per frame for CPU and GPU from the counters (H4 B2+, 05 stats) and
  check them against UMA bandwidth.
- On hardware: one LOW-iGPU run of SC1 and DS1.

### L1 (low). The instruction-count gate is a regression tripwire, not a decision tool (06 §3.6, §6.6)

**Problems.**

- Valgrind cannot decode AVX-512 (07 measured SIGILL), so the AVX-512 kernels proposed in 01 and
  03 are ungated.
- Ir and cachegrind misses do not see memory-level parallelism, prefetchers or SIMD-width effects.
  A change that batches brick fetches can halve wall time at equal Ir.
- A ±1% Ir gate also trips on toolchain updates.

**Settle.** Keep the gate for regressions, with thresholds from 07's A/A runs. Never decide
between candidates on Ir alone; require calibrated wall time (H1).

### L2 (low). Internal inconsistencies to fix before ADRs

- **03:**
  - fire at 10 Hz (§4.6) against 15 Hz (§6.1, §6.5);
  - L2 latency "0.3–2 s" against 2.7 s at its own LOW quota (H3);
  - L1 called "instant" while its cost is a "ms for 10⁴ nodes" estimate. B-ST-4 needs a rule:
    p99 ≤ 1 ms on a 10⁵-node BCG in LOW units.
- **06 against 07:** 2 against 3 LOW workers.
- **05 N2:** "motion blur and TAA hide most of the loss" at r₀,eff = 7.8 m is a perceptual claim
  with no test. Add a FLIP or flicker metric on lavapipe captures along ST2, as 02's B8 does for
  aliasing.

### L3 (low). Report 02's step-count world is too small for horizon views (02 §4.2)

In the three views that see sky, 25–42% of rays exit the 102 m world [MEASURED §2.2]. Until B2 adds the 2.2 km clipmap and LOD
handoff, quote the T4 numbers as "near field only".

---

## 5. Pre-registered decision rules (proposed)

| Experiment | Metric (unit) | Pass | If it fails | Runs here? |
|---|---|---|---|---|
| CAL-1 (new) | Per-tier conversion factors for the calibration suite | Factors published with ranges | All core-ms budgets stay "unvalidated" | here + one LOW and one MID PC |
| B-ISA (new) | VGPRs, waves/SIMD, spills, VALU per step (polaris10, navi10, navi33) | No spills; ≥ 5 waves/SIMD on Polaris | Restructure the kernel before any B1 run | here |
| B1 (02) | p99 primary ms, SC1–SC5 including horizon views | LOW ≤ 3.0 at 720p; MID ≤ 2.0 at 1080p | Fallbacks in 02 §8.1 order | real GPU |
| B-TICK (new) | Tick span p99 and stall ms, DS1–DS9, W = 2 | ≤ 12 ms (LOW units); stall = 0; per-tick peak ≤ 1.25× average | Re-budget, slice the solvers | here (idle VM) |
| B-ST-1 (03) | Core-ms to a 10⁻² residual, 27.6 k nodes, LL = 9 MiB | ≤ 48 (LOW units) | L2 only for indeterminate residuals after L1.5 | here |
| B-ST-6 (new) | Storm backlog; time to converge after the last event | Backlog bounded; ≤ 2 s after the last event | Event coalescing; a documented latency class | here |
| B-STR-2 (05) | LOD0 m²/s per LOW core, content mix | ≥ 550 | Baked LOD0, or B-GEN-X | here (+ CAL-1) |
| B-GEN-X (new) | GPU/CPU bit-exactness; CPU m²/s actually touched by simulation | Bit-exact; touched ≤ 25% of the render LOD0 intake | Keep CPU-only generation | here + real GPU |
| B-REP-LIT (new) | B/surface voxel on literature scenes | Within 1.5× of 01 Table A | Re-derive VRAM budgets | here |
| DS7–DS9 (new) | Per-tick field meters | ≤ cap every tick | Exercise the overload order | here |
| B-FAR (01) | MB and ray cost | ≥ 2× smaller at equal cost (already pre-registered) | No DAG far field | here + GPU |

---

## 6. Original proposals

- **L1.5: statically determinate section check (novel combination; medium risk).**
  - *Idea.* Suppose a sub-structure S connects to the rest only through a bond set C. Then the
    resultant force and moment that C carries follow from statics alone: F = −m_S·g, and
    M = Σ_i (r_i − c) × (−m_i·g), whatever the stiffness.
  - *Inputs it already has.* m_S and Σ m·r are exact integer sums of 03's N2 brick moments. The
    cut face's area and second moments are popcount moments of the bond face masks.
  - *Stress.* Plane sections give σ = N/A ± M·y/I. For a cantilever this *is* Euler–Bernoulli,
    which 03's RBSM matched within −7.5…+6%.
  - *Where the cuts come from.* L1's min-cut, plus bridge and articulation analysis of the BCG
    near the damage.
  - *Cost.* Microseconds per candidate cut.
  - *Risks.* Indeterminate structures (frames, arches) still need L2. Choosing which cuts to test
    is heuristic. Deep beams break the plane-sections assumption; 03 found that walls act as deep
    beams.
  - *Experiment.* B-ST-5 (H3).
- **Integer-exact dual generator (combination extending 05 N4; medium-high risk).**
  - *Idea.* An integer-only generator compiled for the CPU (authoritative) and in WGSL
    (render-only, every level including LOD0). Integer WGSL arithmetic is exact, so the two
    outputs are bit-identical.
  - The CPU materializes only the chunks that simulation or edits touch.
  - *Risks.* Two implementations of every generator op. GPU time competes with the frame. Shader
    hot reload must keep the two in lock-step.
  - *Experiment.* B-GEN-X.
- **Offline ISA gate (methodology; low risk).** B-ISA in CI, using the RADV null device, which is
  present on this VM. It turns GPU register pressure and per-step instruction cost into
  deterministic counters before any hardware is available.
- **Work-and-span tick accounting (methodology; low risk).** Every phase and job records Ir and its
  dependencies. CI computes T₁, T∞ and the Brent bound per scenario, so "does it fit on 2
  workers" becomes a counter instead of a wall-clock guess.

---

## 7. Overlap with the existing critiques

These are not repeated here. Read them alongside this report:

- **Two incompatible GPU world formats and unstable brick identity:** `gpu-performance.md` F1 and
  F2; `destruction-physics.md` F2.
- **Single queue and PCIe ×8 upload:** `gpu-performance.md` F4.
- **AADF repair cost under insertion:** `gpu-performance.md` M1; `destruction-physics.md` F1,
  measured.
- **The premise of 02's GPU edit operators:** `gpu-performance.md` M9.
- **Simulation→GPU flows unbudgeted:** `gpu-performance.md` M10.
- **Far-edit determinism and footprint:** `destruction-physics.md` F4.
- **N3 bake cost:** `destruction-physics.md` F5. Its 7–9 core-s is used in H2.

---

## 8. Sources

**Read:**

- Reports 01, 02, 03, 05, 06 (full); 07 §1, §2.1, §4.2–4.5; 04 §1. All in `docs/research/`.
- `docs/research/critiques/gpu-performance.md` and `destruction-physics.md` (verdicts and
  headings).
- Jolt Physics, `Docs/Architecture.md` (cross-platform determinism "approximately 8% slower"):
  https://raw.githubusercontent.com/jrouwe/JoltPhysics/master/Docs/Architecture.md
- Mesa RADV behaviour: observed directly through the installed driver (§2.1). The environment
  variables `RADV_FORCE_FAMILY` and `RADV_DEBUG=shaders` were used as documented in Mesa's RADV
  environment-variable list [RECALLED for the documentation; behaviour MEASURED].
- Team prototypes (read and rebuilt): report 01 `proto-voxrep`, report 02
  `proto-rendering/trace_bench`, report 03 `proto-physics`, in
  `/tmp/claude-0/s/285910156668/scratchpad/`.

**Snippet:**

- Steam hardware survey coverage, 2026 (no AVX-512 share found):
  https://www.tomshardware.com/pc-components/16gb-gpus-and-8-core-cpus-officially-become-the-most-popular-configs-on-steam-latest-hardware-survey-shows-modern-gamings-growing-hunger-for-more-resources ;
  https://wccftech.com/october-2026-steam-hardware-survey-16-gb-ram-reclaims-top-spot-intel-gains-cpu-share-linux-approaches-4/

**Recalled (verify before an ADR cites them):**

- NVIDIA SM layouts: Pascal GP106 has 128 shared FP32/INT32 lanes per SM; Ampere GA102 has 128
  FP32 lanes per SM, 64 of them INT32-capable.
- GPU specifications: GTX 1060 6 GB (1,280 lanes, 1.71 GHz, 192 GB/s, 1.5 MB L2); RTX 3090 Ti
  (84 SMs, 1.86 GHz, 1,008 GB/s, 6 MB L2).
- AVX-512 absence on AMD Zen 1–3 and on Intel client cores from Skylake to Comet Lake and from
  Alder Lake onwards.
- Consumer L3 sizes (i5-8400 9 MB; Ryzen 5 2600 2 × 8 MB).
- Single-core DRAM bandwidth of 15–20 GB/s on desktop CPUs.
- Brent's scheduling bound.
- The method of sections and the plane-sections (Navier) assumption.
- The iGPU performance range.
