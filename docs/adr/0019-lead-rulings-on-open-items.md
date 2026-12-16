# ADR 0019: Lead rulings on the open items from the architecture docs

- **Status:** Accepted (items marked *deferred* stay open, and their owning ADR's status is unchanged).
  L5's window shape is corrected by ADR 0020 §12. L10, L17 and L1's "LOW speed cap last" are
  superseded in part by ADR 0022.
  L13 is amended in part by ADR 0024 §8: for a `Place` op admitted with a declared slice
  schedule, DE-3's bulk bound counts from the op's first slice and the declared schedule replaces
  the 30-tick bound (ACCEPTANCE DE-3's paced-construction note); unpaced edits keep ≤ 30 ticks
  from admission. Proposed until B-ANIM-PLACE (M4b+) and PL-2 (ADR 0024 header).
- **Date:** 2026-12-15
- **Decides:** README "Open questions for the lead" 1–21; ACCEPTANCE §7 items 1–16 (item 4 only
  for K: ADR 0022 L35); the verifier's remaining items (DEPENDENCIES.md coverage,
  `.cargo/config.toml` target, SYN errata)

## Context

Writing ADRs 0001–0018, ACCEPTANCE.md and ARCHITECTURE.md exposed contradictions and gaps in the
research corpus. An independent verifier checked the documents and listed the items only the lead
can settle. This ADR settles each one or records that it is deferred, with the reason and the
experiment or milestone that will settle it. Tags follow the README. Two tags are new:
`[MEAS ADR 0019]` marks a check run for this ADR (the command is given), and
`[DERIVED ADR 0019]` marks arithmetic done here from tagged inputs.

## Options considered

Each item below names its options in one line. The general options were:

- (a) decide every item now;
- (b) decide only items whose evidence is complete, and defer the rest to their experiments.

(b) is chosen. Deciding a value without evidence would break AGENTS.md rules 1 and 8.

## Decision

### Process and scope

- **L1. Interim defaults for O3–O12** (README 1). The positions in the README open-question map are
  confirmed as the interim defaults. They stay **Proposed**. Each is replaced only by its own
  pre-registered experiment. ADR 0022 L34: this does not include O3's "LOW speed cap last" (L8).
- **L2. R1 exclusions** (README 3). Confirmed. Bake priority (O10, c-gpu F3) and completion ticks
  (c-skep M3 option (b)) may depend only on simulation state. Screen area, visibility class and
  camera distance may order only cosmetic, non-authoritative work, such as GPU upload order and
  lighting refresh.
- **L3. Layering** (README 14). ADR 0003's wording governs: intra-layer edges are allowed if the
  crate graph stays acyclic and each edge is listed in ARCHITECTURE.md. SYN §4.1 rule 1 is
  corrected by the errata below.
- **L4. Benchmarks added to the plan** (README 18), with the milestone in which each first runs:

  | Benchmark | Source | Milestone |
  |---|---|---|
  | B-COMP-2 | c-eng E5 | M0 |
  | B-ID-1 | c-gpu F2 | M1 |
  | B-ATOM-1 | c-dest F3 | M3 (it needs the GPU upload path) |
  | B-FAR-DET-1 | c-dest F4 | M2 |
  | B-L4+ | c-dest F10 | M5 |

  ADR 0022 L38 adds B-L7 (r04 §7.2), first run in M5. ADR 0021 §12 adds B-EPOCH-1, first run
  in M1, with stages in M2, M3 and M4.

### Simulation profile and capacity

- **L5. Default `SimProfile`** (README 2; ACCEPTANCE §7 item 7). There is one default profile, sized
  for LOW capacity (c-eng E1). Its quotas are **work-meter units**, never time (R1). Until CAL-1
  converts LOW core-ms into work units, the LOW-capacity figures are the sizing target:

  | Quantity | Default (LOW capacity) | Source |
  |---|---|---|
  | Simulation window | 96 m (a square of side 96 m, ±48 m: ADR 0020 §12 corrects "radius") | 05 §4.6 |
  | Active rigid-body cap (PH-4) | 450 | 03 [EST r03, D29] |
  | L2 structural quota per tick | 1.6 LOW core-ms | 03 [as quoted in ADR 0012] |
  | Edit admission budget per tick | **TODO** (B-EDIT-SLICE; DE-7's K follows from it) | ADR 0010 |
  | Fire field rate | 15 Hz (L9) | 03 §6.1, §6.5 |

  A game or world may choose a larger profile. That profile is recorded in its saves and replays
  and is the same on every machine. The machine never selects the profile.
- **L6. Capacity formula** (README 4; ACCEPTANCE §7 item 1). The three sources count different
  threads, so they do not conflict:
  - The thread plan is 06 §6.3: one main/sim thread, W = cores − 2 workers, one low-priority
    background queue, and one real-time audio thread.
  - B-TICK's W = 2 on LOW is this formula on 4 cores.
  - The main/sim thread executes tick jobs alongside the workers. This is a requirement on
    `vx-jobs`: the submitting thread helps execute its batch until the batch completes.
  - Tick capacity is therefore C = (W + 1) × 16.67 ms × u = (cores − 1) × 16.67 ms × u. This is
    SYN §5.3's formula: 37.5 / 87.5 / 187.5 core-ms at 4 / 8 / 16 cores with u = 0.75
    [ESTIMATE SYN §5.3].
  - u stays 0.75 until 07's B-PAR-1 measures it.
  - The audio real-time thread is outside C (L10).
- **L7. CAL-1 units** (ACCEPTANCE §7 item 2). `SimProfile` quotas are in work units, sized in LOW
  core-ms. A per-tier budget column (PF-4, the frame budgets) is in that tier's reference-CPU
  core-ms and is converted with that tier's CAL-1 factor. SYN §5.3's phrase "in LOW units" is read
  this way.
- **L8. Speed cap** (ACCEPTANCE §7 item 3). A tier-specific traversal speed cap is **excluded**:
  player speed is simulation, so a per-tier cap would break R1.
  - ST-1 (0 frames with missing required coverage at ≤ 40 m/s) applies on every tier.
  - LOW may meet ST-1 only by degrading presentation: coarser LOD at the streaming frontier, or a
    slower lighting refresh.
  - If O3 (LOD0 production) cannot meet ST-1 on LOW, the remedy is a new ADR. That ADR either
    changes the generator or sets a world-wide speed limit in the `SimProfile` for all tiers.
  - Re-sizing the VSRC new-tile cap stays with B-L14 in M5 [MEAS c-gpu E4: 85–103% used at 20 m/s
    on LOW].
- **L9. Fire rate** (README 15). 15 Hz, one fire step every 4th tick.
  - 03's design sections (§6.1, §6.5) state 15 Hz. The 10 Hz figure appears only in 03 §4.6's
    cost row.
  - Scaling that row: 6.5 ms per step × 15 / 60 ≈ 1.6 core-ms per tick, against 1.1 at 10 Hz
    [DERIVED ADR 0019 from EST r03 §4.6, a section marked "[ESTIMATE unless marked]"].
  - B-DEST-1+ measures the real cost against PF-4's physics/structure/fields row.

### Audio

- **L10. Audio budgets** (README 16; ACCEPTANCE §7 item 9). R4 makes c-aud §8 govern.
  - RAM budget: **64 MB** [EST c-aud §8.8: ≈ 50 MB on LOW]. SYN §5.4's 0.15 / 0.25 / 0.5 GB are not
    allocated to audio. They return to the general RAM budget. ADR 0022 L36 reads 64 MB as LOW's
    budget; MID and HIGH are TODO.
  - CPU: c-aud's estimate governs (SYN §5.3: 10.8 / 22.5 / 51.7 core-ms per tick
    [ESTIMATE SYN]). 06's 5.0 / 12.6 / 24.1 allowance is superseded.
  - On LOW, audio fits on its real-time thread: 10.8 ≤ 16.67 × 0.75 = 12.5 core-ms
    [DERIVED ADR 0019]. Withdrawn by ADR 0022 L32, which splits audio's CPU by thread.
  - On MID and HIGH the audio work exceeds one core. How the work beyond one core is scheduled
    off the real-time thread is decided in M6 (ADR 0016 follow-up).
  - Render quantum: **128 frames** (09, c-aud §8.5). AU-1's 256-frame figure (07) is superseded.
    AU-2's bound becomes ≤ 50% of 128 / 48,000 s, i.e. ≤ 1.33 ms at p99.9 [DERIVED ADR 0019].

### Physics and edits

- **L11. PH-2 tolerance** (README 19; ACCEPTANCE §7 item 5). **≤ 0.1% of system kinetic energy per
  simulated second**, never sustained (07).
  - 03 §6.6's 1% is not used as the gate.
  - AGENTS.md requires conservation "within stated numerical tolerances", and the stricter figure
    is the one that would catch a real energy leak.
  - If TGS-Soft cannot meet it on B-RB-2, a new ADR records the measured figure and the choice.
- **L12. PH-3** (ACCEPTANCE §7 item 6). ±15% for the default `SimProfile`. A tier-dependent ±10% is
  excluded by R1. A higher-fidelity profile chosen by a game may state its own tolerance, verified
  under that profile.
- **L13. DE-3 in ticks** (README 17).
  - The first visible change stays at ≤ 2 frames.
  - Bulk convergence of ≤ 64 k bricks is restated as **≤ 30 simulation ticks from admission**
    (0.5 s at 60 Hz). This counts every slice of a sliced edit.
  - DE-7's K stays **TODO** (B-EDIT-SLICE).
  - ADR 0022 L39: this needs an edit budget of about 2.1–3.8 LOW core-ms per tick
    [DERIVED ADR 0022], which B-EDIT-SLICE sizes.

### Format, IDs and persistence (M1/M2 contracts)

- **L14. `BrickId` placement and dirty sets** (README 11). ADR 0006's proposal is confirmed for the
  M1 implementation:
  - `BrickId`s live in a per-chunk side array, because uniform bricks have no payload header.
  - The dirty set is c-dest's definition: edited bricks plus exposure neighbours, with a
    per-4³-block mask.
  - B-ID-1 and B-COW-1 can still overturn it through a new ADR.
- **L15. Chunk entry** (README 12). The entry stays **8 bytes**. Its empty form holds six
  per-direction chunk distances (+x, −x, +y, −y, +z, −z) of 4 bits each, capped at 15. That is 24
  bits, which fits beside the kind tag. `vx-voxel` fixes the exact bit layout in M1:
  - it is documented in ARCHITECTURE.md;
  - round-trip tests cover every kind;
  - the CPU traversal twin is tested against a brute-force reference.
- **L16. Journal semantics** (README 13). The journal records input `Command`s (ADR 0017).
  - `EditOp`s are derived from them deterministically and are not journaled.
  - Replay time on load and the checkpoint interval are **TODO**. B-PERSIST-1 measures them in M2.
- **L17. Segment size** (README 5).
  - The GPU pool uses **128 MiB** segments by default. This equals wgpu 31's default
    `max_storage_buffer_binding_size` (`128 << 20` in wgpu-types 31.0.1 `Limits::default()`)
    [MEAS ADR 0019: read from the crate source in the local cargo registry, 2026-12-15].
  - Larger segments where the adapter allows them are part of O13 (B-BIND) and stay Proposed.
  - Narrowed by ADR 0022 L33: the pool requests the adapter's limit, and 128 MiB is the segment
    size only on adapters that report wgpu's default (lavapipe, WebGPU conformance).

### Benchmarking and tooling

- **L18. Cachegrind LL pins** (README 6; ACCEPTANCE §7 item 15). Every pin has a stated geometry:

  | Pin | Option |
  |---|---|
  | LOW, 9 MiB | `--LL=9437184,9,64` |
  | 16 MiB | `--LL=16777216,16,64` |
  | 32 MiB (CI default) | `--LL=33554432,16,64` |

  - Each of these has a power-of-two set count of 16,384 or 32,768 [DERIVED ADR 0019].
  - The 9 MiB pin keeps a real 9 MiB part's capacity at lower associativity than its 12 or 16
    ways, so it is expected to over-count conflict misses slightly, which errs on the safe side.
  - 9 MiB at 12-way and 16-way is rejected by cachegrind 3.22 [MEAS ADR 0004].
- **L19. Miri** (README 7). A pinned nightly, `nightly-2026-12-01` (rustc 1.102.0-nightly
  75a3786af), is installed **only** for `cargo +nightly-2026-12-01 miri test -p <crate>`.
  - The build toolchain stays stable 1.97.0.
  - A crate that contains `unsafe` must pass Miri on its unsafe-covering tests before its status
    becomes "done".
  - [MEAS ADR 0019] On this VM, 2026-12-15, the install command was `rustup toolchain install
    nightly-2026-12-01 --profile minimal --component miri,rust-src`. A smoke crate's unit test that
    dereferences a raw pointer then passed under `cargo +nightly-2026-12-01 miri test`.
- **L20. x86-64-v3** (R2). `.cargo/config.toml` adds `-C target-cpu=x86-64-v3` for the
  `x86_64-unknown-linux-gnu` target.
  - Rust does not contract `a * b + c` into FMA without an explicit `mul_add`, so enabling FMA in
    the target does not change simulation results. DT-1's build-variant equivalence test checks
    this.
- **L21. EN-4** (README 8, 20; ACCEPTANCE §7 item 14).
  - EN-4a–c (c-eng E5) replace 07's EN-4 and are **accepted**.
  - EN-4a's limit is ≤ 8 direct third-party dependencies.
  - EN-4b's CPU-seconds budget is **TODO** until B-COMP-2 (M0).
- **L22. Compile budgets** (ACCEPTANCE §7 item 10).
  - EN-1 and EN-2 stay provisional until B-COMP-2.
  - B-ARCH-3's "leaf edit ≤ 1 s" is defined as the wall time of `cargo build -p <leaf crate>` after
    a one-line change to a function body in that crate, warm cache, dev profile, on this VM, as the
    median of 3 runs.
  - The ≤ 1 s value is provisional until B-COMP-2 reports it.
- **L23. Dependencies** (verifier). DEPENDENCIES.md gets a "Planned" table:
  - Entries: `wgpu` (ADR 0011), `winit` (ADR 0003), `zstd` (ADR 0017) and `windows-sys`
    (ADR 0016), each pointing to its ADR and to B-0001's compile-time measurement where one
    exists.
  - A planned crate becomes "Accepted" only in the commit that adds it to a `Cargo.toml`, with its
    measured clean-build cost.
  - `cpal` stays rejected, except as a possible optional backend.

### Criteria and goals

- **L24. Verifier-added criteria** (README 21; ACCEPTANCE §7 item 16). GX-10, GX-11, GM-3 and EN-8
  are **confirmed**. They introduce no new numbers.
- **L25. GM-1** (ACCEPTANCE §7 item 8). SYN's bounds are **means** and 07's are **p99**:
  - query: mean ≤ 0.5 ms and p99 ≤ 1 ms;
  - repair after a 2.5 m blast: mean ≤ 2.5 ms and p99 ≤ 5 ms.
  - 06's prototype measured a repair mean of 2.4 ms and a max of 4.4 ms [MEAS r06], within both
    bounds. ADR 0022 L41 confirms this reading.
- **L26. Goals without criteria** (ACCEPTANCE §7 item 12). These are assigned to milestones, not
  valued now:
  - G-D4 (fracture patterns) and G-D8 (fill and construction throughput): M4.
  - G-G6 (weather and clouds) and the GX-3 / GX-6 τ values: M5.
  - Until then they stay **TODO**.
- **L27. LOW-iGPU split** (ACCEPTANCE §7 item 11). *Deferred* to M8. No integrated-GPU data can be
  measured here.

### Deferred (evidence or owner input needed)

- **L28. D18 lighting algorithm names and thin-shell leaks** (README 9, 10). *Deferred* to the
  start of M5. The B-L suite, B-L4+ included, picks one algorithm per lighting feature.
  ADR 0014's statuses are unchanged. ADR 0022 L38 restates how the M5 choice is made.
- **L29. Owner questions from 07 §8 item 7** (ACCEPTANCE §7 item 13). These are lead defaults; the
  owner may override any of them.
  - Refresh rates: as in the tier table (60 Hz everywhere; 120 Hz presets on MID and HIGH).
  - DT-5 (cross-OS determinism): a stretch goal, **not required**. AGENTS.md rule 4 requires
    reproducibility on the same build and platform.
  - Per-tier GI quality gap: allowed, as presentation. It is measured per tier by the GX criteria.
  - 1 cm voxels: **not** a target. 2.5 cm (D11) stays. Finer apparent detail comes from O7's
    smooth-surface plane.
  - PH-2: L11.
  - M8 hardware: supplied by the owner, who has said they will test on a real GPU (source:
    ADR 0022 L40).
  - The 2AFC listener panel and the recording programme stay owner dependencies (R4).

### SYNTHESIS errata

- **L30.** SYNTHESIS.md gets an "Errata" note at its top. The note points to the README's "Known
  corrections to SYNTHESIS" table and to this ADR. The body of SYNTHESIS is not rewritten, so the
  record of what was synthesised stays intact.

## Consequences

**Positive**

- Every open item now has an owner: a decision, a measuring experiment, or a milestone. M1 can
  freeze the voxel contract (L14, L15).
- No tier can change simulation results (L5, L8, L12).

**Negative**

- PH-2 at 0.1% per second may be hard for TGS-Soft. L11 names the escape route.
- A nightly toolchain is installed alongside the stable one; L19 restricts it to Miri.

**Follow-ups**

Apply L1–L30 to ACCEPTANCE.md, ARCHITECTURE.md, the ADR README, ADRs 0001–0012 and 0014–0018
(those that state an item settled here), DEPENDENCIES.md, STATUS.md, AGENTS.md (Miri) and
SYNTHESIS.md (errata only).

## Verification

- L19: the Miri smoke test is above. CI runs Miri on every crate with `unsafe`.
- L20: the M0 build gate builds with the new flag. DT-1 compares results across build variants.
- L6, L9, L10: re-checked when B-PAR-1, B-DEST-1+ and the M6 audio CPU benchmark report.
- An independent agent checks this ADR against its sources before commit (AGENTS.md rule 8).

## Supersedes / Related

- Supersedes nothing as a whole. It settles open items in 0001, 0002, 0003, 0004, 0005, 0006,
  0007, 0008, 0009, 0010, 0011, 0012, 0014, 0015, 0016, 0017 and 0018, whose texts are updated
  to point here.
- Related: 0001 (R1–R5), 0004 (cachegrind, CAL-1), 0011 (segments), 0014 (deferred lighting items).
