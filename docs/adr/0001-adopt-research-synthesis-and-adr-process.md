# ADR 0001: Adopt the research synthesis and the ADR process

- **Status:** Accepted. Decision 1's roadmap (SYN §6) is amended in part by ADR 0024: milestones
  M3b and M4b are inserted and M9 is redefined (ADR 0024 §22).
- **Date:** 2026-12-15
- **Decided by:** lead architect (adoption of `docs/research/SYNTHESIS.md` and rulings R1–R5)

Evidence tags and abbreviations (SYN, c-gpu, c-dest, c-eng, c-skep, c-aud, rNN) are defined in
[README.md](README.md#evidence-tags).

## Context

- AGENTS.md rule 5: architecture decisions are recorded as ADRs (context, options, evidence,
  decision, consequences). Changing a decision requires a new ADR that supersedes the old one.
- Phase 1 produced reports 01–10 and five critiques. SYNTHESIS.md consolidates them into:
  33 consensus decisions (D1–D33, SYN §1), 13 open questions with pre-registered experiments and
  decision rules (O1–O13, SYN §2), a benchmark plan (SYN §3), a crate layout (SYN §4), an
  end-to-end architecture (SYN §5) and a roadmap M0–M9 (SYN §6).
- `docs/adr/` was empty. SYN §6 says numbering "continues after the existing
  `docs/adr/0001-dependency-compile-time.md`". That file does not exist; the compile-time record
  is the *benchmark* B-0001 at `docs/benchmarks/0001-dependency-compile-time.md` (ruling R5).
- The evidence is uneven. All GPU timings are estimates; nothing was timed on a real GPU
  (SYN header). The LOW CPU tick does not close: ≈ 59 core-ms needed against 37.5 available
  [ESTIMATE SYN §0, §5.3].
- Contracts must freeze at the end of M1 so that parallel agent tracks can proceed (SYN §4.3).

## Options considered

| Option | Evidence for | Evidence against |
|---|---|---|
| **A. Adopt SYNTHESIS as a whole.** One ADR per decision group; each open question becomes a *Proposed* ADR that names its default and its deciding experiment. | One reconciled input; every decision traceable to tagged evidence; experiments and rules pre-registered before they run (c-skep §0 item 5, §5). | Some decisions rest on estimates and will be revisited when experiments land. |
| B. One ADR per research report. | Mirrors the corpus. | The reports contradict each other at their joints: two GPU world formats (c-gpu F1), chunk- vs brick-level copy-on-write (c-dest F2), tier-dependent simulation (c-eng E1). ADRs would encode the contradictions. |
| C. Defer ADRs until the experiments decide. | Avoids revisiting. | Blocks M0/M1: the contract crates must freeze at M1 (SYN §4.3), and M0's exit gate (6) requires ADRs 0002–0004 (SYN §6). |

## Decision

1. **Adopt SYNTHESIS.md** as the architecture baseline:
   - D1–D33 are **Accepted**.
   - Each of O1–O13 keeps the synthesis's stated default until its pre-registered experiment
     decides. SYNTHESIS states an explicit default only for O1 (B), O2 (clipmap bricks) and O13
     (segmented buffers). For the others, the owning ADR records the position the synthesis text
     implies, cites where it comes from, and marks it for lead confirmation (README, "Open
     questions").
   - The crate layout of SYN §4 and the roadmap M0–M9 of SYN §6 are adopted.
2. **Lead-architect rulings**, binding on all ADRs:

   | Id | Ruling | Effect on the corpus |
   |---|---|---|
   | R1 | Simulation outcome never depends on hardware tier, machine load, camera or wall clock (D2, c-eng E1). Tiers change presentation parameters only. `SimProfile` values are fixed per game/world and recorded in saves. | Per-tier simulation quantities in reports 03, 05, 07 (L2 quotas, body budgets, simulation windows, DE-5 per tier) are read as tier *capacity* figures, not as simulation parameters. ADRs 0002, 0007, 0012, 0015. |
   | R2 | Benchmark/CI baseline build target is `x86-64-v3` (AVX2 + BMI2 + FMA available to the compiler, but simulation code must not rely on FMA contraction; Rust never contracts implicitly). AVX-512 builds are an equivalence-tested variant. Valgrind gates run on `x86-64-v3` builds. | ADRs 0002, 0004. |
   | R3 | GPU workgroups are 64 invocations (8×8 for screen-space kernels) (D22). | ADR 0011. |
   | R4 | Audio follows `critiques/audio-realism.md` §8, which supersedes conflicting parts of reports 08–10. The human 2AFC listening gate and the recording programme are owner dependencies. | ADR 0016. |
   | R5 | ADR 0001 is "Adopt the research synthesis and the ADR process". | This ADR. |

3. **ADR process** as written in [README.md](README.md): file naming, statuses, required
   sections, evidence tags, supersession, and how experiment results change a status.
4. **Allocation of decisions to ADRs** as in the README maps (D1–D33 and O1–O13 to ADRs
   0002–0018). The numbering of SYN §6 (0002–0013) is kept; 0014–0018 are added for lighting,
   physics, audio, persistence and runtime.

## Consequences

**Positive**

- Agents can code against fixed contracts (`vx-voxel`, `vx-epoch`, `vx-lod`, `vx-material`
  schema) once M1 freezes them (SYN §4.3).
- Every open question has a default to build now and a pre-registered rule to replace it later,
  so implementation does not wait for experiments.

**Negative**

- Several Accepted decisions are only as good as their estimates (GPU budgets ±2× by 07 §4.3, as
  quoted in SYN §7 item 2). They will be revisited after CAL-1 and M8.
- Where SYNTHESIS gives no explicit default (O3–O12 except as noted), the interim positions in
  ADRs 0009, 0012–0015 need lead confirmation. Settled by ADR 0019 L1: they are confirmed as
  interim defaults and stay Proposed until their experiments decide.

**Follow-ups**

- `docs/ACCEPTANCE.md` and `docs/ARCHITECTURE.md` are to be written from SYNTHESIS (SYN header);
  they must cite these ADRs.
- `docs/STATUS.md` still says "architecture decisions are pending"; update it when this set is
  merged.
- Corrections to SYNTHESIS wording found while writing ADRs are listed in the README
  ("Known corrections to SYNTHESIS").

## Verification

- Every D1–D33 and O1–O13 has exactly one primary owning ADR (README maps; secondary ADRs that
  apply a decision are listed separately); a reviewer checks the maps against SYN §1–§2.
- Every milestone exit gate in SYN §6 that names an ADR points to an existing file in this
  directory.
- Every number in `docs/adr/` carries an evidence tag and a source (AGENTS.md rule 1).

## Supersedes / Related

- Supersedes: none.
- Related: all ADRs 0002–0018; `docs/research/SYNTHESIS.md`; AGENTS.md rules 1, 5 and 8.
