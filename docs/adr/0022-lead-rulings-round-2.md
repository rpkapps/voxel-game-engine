# ADR 0022: Lead rulings, round 2

- **Status:** Accepted at revision 2 (2026-12-15). Acceptance requires the independent verification
  of AGENTS.md rule 8; revision 2 is the text after that verification (see "Revisions"). The
  work-in-progress snapshot 80a8211 already carried "Accepted" on revision 1; that label was
  premature, and no code depends on revision 1.
- **Date:** 2026-12-15
- **Decides:** the items that ADR 0019's independent verifier left unresolved (ADR README open
  questions 22–24; ACCEPTANCE §7 items 4, 17 and 18; ARCHITECTURE §11 items 1, 13 and 21), plus
  the follow-on points it raised about L10, L13, L25, L28 and L29. Rulings continue ADR 0019's
  numbering: L31–L41.
- **Supersedes in part:** ADR 0019 L10 (audio on the real-time thread), L17 (segment default)
  and L1's confirmation of "LOW speed cap last" (L34); ADR 0014's pointer to "B-L6 / B-L7".

## Context

ADR 0019 settled the lead's open items. Two agents then propagated it through the documents and
verified it claim by claim. The verifier found one misread fact (L5's window, settled by ADR 0020
§12) and several places where ADR 0019 conflicts with an accepted ADR or rests on a partly wrong
premise. This ADR settles each one. Tags follow the ADR README; `[DERIVED ADR 0022]` marks
arithmetic done here from tagged inputs.

## Options considered

For each item: (a) keep the earlier text as written; (b) correct it to the cited source;
(c) defer it to the benchmark that measures it. (a) is rejected wherever the verifier showed the
text contradicts its source. (c) is chosen where only a measurement can decide.

## Decision

- **L31. Default window shape** (README 23; ACCEPTANCE §7 item 18). Settled by ADR 0020 §12: a
  square of side 96 m, ±48 m around each focus point, as 05 §4.6 uses it. ADR 0019 L5's
  "radius" is corrected.

- **L32. Audio CPU inside and outside tick capacity** (README 22; ACCEPTANCE §7 item 17;
  ARCHITECTURE §11 item 1). ADR 0019 L10 assumed all of audio's 10.8 LOW core-ms runs on the
  real-time thread. c-aud §8.5 instead runs excitation, proxy assignment, FEM, propagation and
  cluster updates on workers. The accounting is split by thread, from c-aud §8.6's rows
  [EST c-aud §8.6], with 1 core = 16.67 core-ms per tick:

  | Share | LOW | MID | HIGH |
  |---|---|---|---|
  | Worker jobs, **inside C**: excitation + propagation + async FEM | 3 + 10.9 + 10 = 23.9% → **4.0** | 5 + 27.6 + 25 = 57.6% → **9.6** | 8 + 59 + 100 = 167% → **27.8** |
  | Real-time thread, **outside C**: resonators + ensemble + render | 19.7 + 2.4 + 19 = 41.1% → **6.9** | 24 + 4.8 + 48 = 76.8% → **12.8** | 46 + 9.6 + 85 = 140.6% → **23.4** |
  | Total (c-aud: ≈ 65% / 1.35 / 3.1 cores) | 65.0% → 10.8 | 134.4% → 22.4 | 307.6% → 51.3 |

  Ensemble = 8 / 16 / 32 clusters × 0.3% of a core. All figures [DERIVED ADR 0022 from EST
  c-aud §8.6]; they are estimates, not measurements.
  - PF-4's audio row becomes the worker share: **4.0 / 9.6 / 27.8** core-ms per tick. Async FEM
    runs at idle priority, so counting it inside C is conservative. PF-4's sums become
    8 + 4.0 + 3.0 + 8 = **23.0** of 37.5, 16 + 9.6 + 5.5 + 16 = **47.1** of 87.5, and
    40 + 27.8 + 10.5 + 32 = **110.3** of 187.5 [DERIVED ADR 0022].
  - AU-2 already bounds the real-time thread on every tier: callback time ≤ 50% of the
    128-frame quantum at p99.9, i.e. at most half of one core.
  - On LOW the estimate (41.1%) fits AU-2. On MID (76.8%) and HIGH (140.6%) it does not, and
    HIGH's estimate does not fit on one thread at all. M6 must move render stages
    (spatialisation, FDNs, tier-A banks beyond the bound) to worker jobs that render one quantum
    ahead, or cut the MID and HIGH caps. Rendering ahead adds one quantum (2.67 ms) of latency:
    c-aud §8.5's 25–40 ms becomes about 28–43 ms [DERIVED ADR 0022], inside EBU R37's −60 ms
    audio-lag limit that c-aud cites (+40/−60 ms [READ in 10]). B-AUD-CPU (M6 gate 2) decides.
    Those worker jobs then count inside C.
  - If M6 adopts render-ahead, AU-6's L_sched becomes 1 tick + 2 quanta (16.67 + 2 × 2.67 ≈
    22.0 ms at 60 Hz and 128 frames [DERIVED ADR 0022]), and its "≤ 2 audio buffers" bound
    becomes ≤ 3. The M6 ADR restates AU-6 with the measured design. AU-6's constant-latency
    requirement (0 samples, or ≤ 1 when sub-sample interpolated) is unchanged.
  - SYN §5.3's sums at measured streaming demand (35–39 core-ms on LOW, 72–77 on MID) also
    counted all of audio inside C. With L32 they become 8 + 4.0 + 3.0 + (35–39) ≈ **50–54**
    against 37.5 (LOW) and 16 + 9.6 + 5.5 + (72–77) ≈ **103–108** against 87.5 (MID)
    [DERIVED ADR 0022], instead of ≈ 57–61 and ≈ 116–121. LOW and MID still do not close at
    measured demand. O3 must close them (ARCHITECTURE §9).
  - L10's sentence "on LOW, audio fits on its real-time thread: 10.8 ≤ 12.5" is withdrawn.

- **L33. GPU pool segment size** (README 24; ARCHITECTURE §11 item 21). ADR 0011's O13 default
  stands: the pool requests the adapter's `max_storage_buffer_binding_size` and uses as few, as
  large segments as it allows (c-gpu M4). L17 is narrowed. 128 MiB is wgpu 31's default limit
  [MEAS ADR 0019 L17], the segment size on adapters that report only that (lavapipe, WebGPU
  conformance), and a path CI must test (ADR 0011 §7). It is not the default on adapters that
  allow more. B-BIND (M8) can revise this through O13.

- **L34. No tier-specific speed cap.** ADR 0019 L8 amends ADR 0009's pre-registered rule (b):
  LOW gets no speed cap of its own. A world-wide `SimProfile` speed limit needs a new ADR if it is
  ever wanted. L1's confirmation of the O3 position does not include "LOW speed cap last".

- **L35. DE-5's N_L2** (ACCEPTANCE §7 item 4). *Deferred* to B-ST-5 (M4); it stays TODO in ADR 0012.
  ADR 0019's claim to decide "§7 items 1–16" is narrowed: item 4 is decided only for K.

- **L36. Audio RAM per tier.** c-aud §8.8 sizes only the LOW tier (≈ 50 MB [EST]). AU-8's
  **64 MB** applies to LOW. MID and HIGH budgets are **TODO**, set in M6 from B-AUD-CPU's
  measurements with the same ≥ 25% headroom over the measured sum. ADR 0019 L10's single 64 MB
  figure is read as the LOW budget.

- **L37. GX-9 on LOW.** Under L8 the "tier's maximum traversal speed" is ST-1's 40 m/s on every
  tier. At 20 m/s on LOW terrain, c-gpu E4 measured 3,411 (mean) to 4,122 (max) first-time-seen
  VSRC tiles per frame, against 04's combined cap of 4,000 new or dirty tiles: 85–103% of it
  [MEAS c-gpu E4]. GX-9 requires the new-tile cap to be ≥ 1.3× B-L14's p99 demand at the
  maximum speed, so GX-9 at 40 m/s on LOW is **at risk**. It is not relaxed. B-L14 (M5) measures
  the demand and re-sizes the cap; a failure goes to an ADR with that evidence.

- **L38. Lighting algorithm choice** (ADR 0014 §3; ADR 0019 L28). The single algorithm per D18
  feature (direct many-light sampling, micro-visibility, final gather) is chosen at the start of
  M5 from evidence that is valid without real GPUs:
  - **B-L7** (r04 §7.2): image quality against the path-traced reference (FLIP and a temporal
    flicker metric under motion), run on lavapipe, where quality is valid and timing is not.
    r04 defines it for its approximations (N2 ambient cube, N3 sky factorisation, N4
    micro-visibility ratio); c-eng E7 requires this FLIP calibration for every algorithm path,
    so it runs on each candidate. B-L7 is added to the M5 benchmark set (SYN's list omits it).
  - **Per-pass work counters** recorded on lavapipe (rays, samples and tiles per frame) as the
    cost proxy. They are counts, never timings.
  - **B-L4+** (c-dest F10, CPU) as a leak gate: a candidate that fails GX-4 is excluded.
  - B-L6's real-GPU timings (M8) can revise the choice by ADR.
  - The rule that combines these (GX-3's quality thresholds, still TODO under B-ARCH-9, and the
    cost comparison) is pre-registered in an ADR before M5 starts.

- **L39. DE-3 feasibility** (ADR 0019 L13). DE-3's ≤ 30 ticks for ≤ 64 k bricks needs an edit
  budget of about **2.1–3.8 LOW core-ms per tick**: 64 k bricks × 1.0–1.8 µs ÷ 30 ticks. The
  per-brick cost is c-eng E3's ≥ 0.31–0.56 core-s per ≈ 312 k bricks, a lower bound before bond
  patches, L0 and the ledger [DERIVED ADR 0022 from ESTIMATE c-eng E3, whose inputs 01 and 03
  measured].
  - B-EDIT-SLICE sizes the default `SimProfile` edit budget to meet DE-3.
  - With L32, PF-4's LOW headroom is 37.5 − 23.0 = 14.5 core-ms, which covers it.
  - If B-EDIT-SLICE's measured cost does not fit, DE-3 is revised by ADR with that evidence.

- **L40. Source of L29's real-GPU statement.** The owner stated in the working session of
  2026-12-15 that they will test on a real GPU later. M8 depends on that.

- **L41. Other confirmations.**
  - ARCHITECTURE §8.3's restoration of 07 §4.4's memory rows (pipelines/driver, navigation,
    streaming I/O, replay, code) is confirmed, because SYN §5.4's reserves assume them
    (ARCHITECTURE §11 item 13).
  - L25 reads SYN's B-NAV bounds as means. That reading is confirmed: it matches 06's prototype,
    which reported a mean.

## Revisions

- **Revision 1 → revision 2 (2026-12-15), from the independent verification of the rollout,**
  before acceptance and before any code depended on it:
  - L32's latency sentence corrected: 25–40 ms becomes about 28–43 ms;
  - L32 gained the render-ahead consequence for AU-6 and the measured-demand sums;
  - L37's wording made precise about which cap c-gpu E4 measured against;
  - L38's inputs restated: it had called B-L4+ a lavapipe work count, but B-L4+ is a CPU leak
    suite, and it had dropped B-L7, which r04 §7.2 defines and c-eng E7 prescribes;
  - the "Supersedes in part" lines name L1's confirmation of "LOW speed cap last", which L34
    already narrowed.

  No other decision changed.

## Consequences

- PF-4 is now consistent with the thread plan (ADR 0018, ADR 0019 L6), and its LOW headroom
  grows from 7.7 to 14.5 core-ms [DERIVED ADR 0022]. That headroom is where the edit budget
  (L39) goes.
- M6 carries a known risk on MID and HIGH (L32). The audio design must parallelise rendering
  before those tiers can meet AU-2.
- GX-9 on LOW is flagged at risk rather than silently relaxed (L37).
- GPU memory is not limited to 256–512 MiB of pool on capable adapters (L33).

## Follow-ups

- Apply L31–L41 to ACCEPTANCE (PF-4, AU-2, AU-6, AU-8, GX-9, §7 items 4, 17 and 18),
  ARCHITECTURE (§8.2, §8.3, §11 items 1, 7, 13 and 21), the ADR README (open questions 22–24,
  index), and pointers in ADRs 0006, 0009, 0010, 0011, 0012, 0014, 0016 and 0019.
- STATUS.md lists AU-2 on MID and HIGH and GX-9 on LOW as known risks.
- Before M5: an ADR pre-registers L38's combination rule.

## Supersedes / Related

Supersedes in part: ADR 0019 L10 (real-time-thread sentence; the RAM figure is read as LOW's), L17
(segment default), and L1's confirmation of "LOW speed cap last"; ADR 0014 §3's "B-L6 / B-L7".
Related: 0009, 0011, 0012, 0016, 0018, 0019, 0020.
