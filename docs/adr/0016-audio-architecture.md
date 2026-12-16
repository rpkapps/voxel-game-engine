# ADR 0016: Audio architecture

- **Status:** Accepted (D31, D32, D33 as amended by ruling R4). Two parts depend on the owner:
  the **human 2AFC listening gate** and the **recording programme** (R4). The air-graph pathing is
  **blocked by legal review** of patent US 9,937,422 (§4). §1 is superseded in part, by addition,
  by ADR 0023 §7: e(v) and the acoustic records are indexed by `phys_class`, still shared by
  physics and audio under gate G-EV.
- **Date:** 2026-12-15
- **Decides:** D31–D33; ruling R4: `docs/research/critiques/audio-realism.md` §8 (c-aud §8) is the
  audio architecture and supersedes conflicting parts of reports 08–10.
- **Crates:** `vx-audio-synth`, `vx-audio-prop`, `vx-audio-out`, `vx-audio`, `vx-audio-qa`.

## Context

- **Synthesis evidence** [MEAS r08]: incompatible-mode hex8 FEM within 1.6% of the converged first
  mode; naive radiation is wrong by 2.5–27 dB for thin bodies (BEM needed); decoupled Hertz contact
  put 110% of the impact energy into an oak plank, the coupled solve closes the balance to a 1.1%
  residual; a register-resident f32 resonator costs 0.08–0.27 ns per mode-sample, and without
  FTZ/DAZ decayed modes cost 50–123 ns (30–80× slower).
- **c-aud findings** [MEAS / DERIVED c-aud]: the inertia-matched box proxy over-estimates f₁ by a
  median +17% (−0.6…+60%) with 74% of the mode count; in-situ damping is 11× shorter than
  free-free (free-free banks make floors and walls ring like bells); plastic contacts give
  5.5–5.8 dB per doubling of speed, which Hertz contact does not reproduce.
- **Propagation evidence** [MEAS r09]: Dijkstra over a 65,537-node air graph of a 51 × 51 × 13 m
  building: 5.0–6.3 ms; Eyring reverb from 1024 rays × 4 segments: 1.2 ms per update; 16-line FDN
  per-octave T30 within ±4.3% in 20 of 24 octave measurements, never worse than 14.3%.
- **HRTF**: SADIE KU100, Apache-2.0 [READ/SNIPPET r09].
- **Backends**: `windows-sys` with audio features is 2 crates; `cpal` 0.18.2 is 8 / 17 / 15
  crates (Linux / Windows / macOS) and failed to build here without ALSA headers [MEAS r09].
- **Legal**: Microsoft holds US 9,937,422, "Voxel-based, real-time acoustic adjustment" [SNIPPET
  r09]; flagged for counsel review before the affected propagation code is written.
- **Budgets**: c-aud §8.6 estimates ≈ 65% of a core (LOW), ≈ 1.35 cores (MID), ≈ 3.1 cores (HIGH)
  [EST c-aud]; SYN §5.3 converts this to 10.8 / 22.5 / 51.7 core-ms per tick [ESTIMATE SYN]; 06 had
  allowed 5.0 / 12.6 / 24.1. Memory ≈ 50 MB on LOW, budget 64 MB [EST c-aud §8.8]; SYN §5.4
  allocates 0.15 / 0.25 / 0.5 GB of RAM.
- **Human gate statistics** [DERIVED c-aud]: one-sided 95% Clopper–Pearson upper bound on accuracy
  ≤ 0.65 means ≤ 93 / 160, ≤ 118 / 200, ≤ 193 / 320 correct.

## Options considered

| Question | Options | Chosen (source) |
|---|---|---|
| Architecture | reports 08–10 as written; **c-aud §8 (08–10 with amendments)** | **c-aud §8** (R4) |
| Contact | Hertz always (08); **elastic-plastic fitted to measured e(v), plus crackle** | **Elastic-plastic** (c-aud §2.3, §8.2) |
| Damping of world surfaces | free-free; **in-situ η_tot(f)** | **In-situ** (c-aud §3.2) |
| Dense surfaces | modal only; **explicit low modes + statistical bands above 4 modes/ERB** | **Statistical above crossover** (crossover is an [ASSUMPTION c-aud] start value) |
| Dense events | per-event voices; **ensemble renderer** | **Ensemble** (c-aud §8.6) |
| Output | `cpal`; **own thin backends** (dlopen ALSA, WASAPI via `windows-sys`, CoreAudio), WAV/Null for CI | **Own backends**, `cpal` feature-gated for bring-up |
| Human gate | MUSHRA-lite "how synthetic ≤ 30" (10); **blind real-vs-synthetic 2AFC vs own recordings** | **2AFC** (c-aud §8.10.1) |

## Decision

### 1. Event contract with physics (c-aud §8.1)

- Physics emits typed events into a per-tick buffer published with the epoch (ADR 0006): impact,
  contact-persist, fracture, granular flux, fluid entrainment, combustion, with the fields listed
  in c-aud §8.1. Amended by ADR 0021 §3: the event records and `EventKind` live in `vx-epoch`.
- One impact event per body pair per manifold per TOI; separate TOIs produce separate events;
  resting contacts need hysteresis before emitting micro-impacts.
- Shared tables: e(v) per material pair (used identically by physics and audio, gate G-EV) and the
  acoustic fields of the material table (η(f), p_y_eff, crackle fraction, h_nom, in-situ η_tot(f)).
- Audio never feeds back into the simulation. The audio render is a pure function of the event
  stream, the listener path and the tier configuration.

### 2. Synthesis (D31 as amended; c-aud §8.2–§8.3)

- Per event type, "physics plus physical residual" as tabulated in c-aud §8.2 (impacts, bodies,
  thin panels, static world surfaces, rolling/sliding, fracture and creak, collapse debris and
  granular, water, rain, fire, wind, explosions, footsteps, ambience).
- Body hierarchy: at fracture time a bias-corrected box proxy (divide by the measured median bias,
  deterministic per-fragment perturbation, continuum fill); async refinement by exact 2.5 cm FEM
  (≤ 300 voxels) or coarse 5 cm FEM (300–2000 voxels); a refined bank replaces the proxy only at
  the fragment's next event. Settled rubble uses the world-surface model.
- Radiation from BEM or analytic models; resonators in SoA f32 with FTZ/DAZ set on every audio
  thread (audio threads only; simulation threads follow ADR 0002).

### 3. Propagation (D32; c-aud §8.4)

- Report 09 §4.1–§4.9: air graph from the shared free-space labels (`vx-space`), Eyring reverb,
  16-line FDN, binaural with SADIE KU100 HRTFs, plus c-aud's amendments: source clustering,
  impulsive early reflections and discrete echoes, a ground-reflection tap, two-sided radiation of
  struck world surfaces, and event-time geometry (topology edits near audible sources re-path them
  within the same tick).

### 4. Legal gate

Counsel review of US 9,937,422 is required before implementing the air-graph pathing (c-aud §8.4
step 1; SYN M6 gate 4). This is an owner action.

### 5. Runtime (c-aud §8.5–§8.8)

- Real-time callback: resonators, ensemble tier, spatialisation, FDNs, master bus. Workers:
  excitation, proxy assignment, FEM, propagation, clustering. All handoffs are SPSC rings and
  triple buffers; no allocation in the callback. Amended by ADR 0021 §7.5, C8: the audio worker
  converts epoch event records into `vx-audio`'s ring records, in lockstep with its acoustic
  geometry; the real-time thread never holds an epoch.
- Constant-latency scheduling: onset = t_event·fs + L_sched, L_sched = 1 physics tick + 1 render
  quantum (≈ 19.3 ms at 60 Hz and 128 frames); late events drop from tier A to tier C, keeping
  their timing. If M6 renders stages one quantum ahead, L_sched becomes 1 tick + 2 quanta
  (ADR 0022 L32).
- Deterministic LOD: tier assignment, voice stealing and mode truncation depend only on the event
  stream, listener state and tier configuration, never on measured CPU time. A deadline miss fades
  to silence and is logged as a defect.
- Levels: pressure in Pa; HDR loudness window; −1 dBTP true-peak limiter.
- Voice budget per tier (c-aud §8.6, [EST/ASSUMPTION]): tier A 32 / 64 / 128 voices; active mode
  cap 4096 / 10 k / 24 k; tier B 128 / 256 / 512; tier C ensemble clusters 8 / 16 / 32.
- Output backends: WAV/Null first (CI), `cpal` feature-gated for bring-up, then dlopen ALSA,
  WASAPI (`windows-sys`), CoreAudio; each in a delimited `unsafe` module.

### 6. Quality assurance (D33 as amended; c-aud §8.9–§8.10)

- Objective gates: report 10 §4.2's gates with L1′ and S3′ replacing L1 and S3, plus G-CONTACT,
  G-EV, G-INSITU, G-PROXY, G-ENS, G-LOD-DET, G-SCHED, G-BOUNCE, G-ZERO, G-IMPORT, G-BUDGET (c-aud
  §8.9). CI renders every scene with zero loaded clips (G-ZERO).
- **Owner gate (R4):** blind real-vs-synthetic 2AFC per category against our own calibrated
  recordings; ≥ 8 listeners including ≥ 3 audio professionals; pass if the one-sided 95% upper
  bound on accuracy is ≤ 0.65 (≤ 118 / 200 correct); a category also fails if any expert alone
  scores ≥ 12 / 16 on it.
- Supporting tests: MUSHRA-lite with a commercial library foil, ABX calibration of every
  [ASSUMPTION] threshold, material identification ≥ 80%, scene plausibility (c-aud §8.10.2).
- Results as JSONL with stimulus hashes; WAVs under `docs/audio/` (AGENTS.md rule 9).

### 7. Recording programme (owner dependency, R4)

Humans record and calibrate reference material (c-aud §8.10.3 protocols 1–8: free-free
resonance, drop tests, in-situ taps, gravel/sand pours, water, wood fire, wind, demolition) with
a class 1–2 measurement microphone and calibrator, 24-bit/96 kHz recorder and known drop masses.
Recordings are fitting and foil data, never runtime dependencies. Licence project-owned (CC0
preferred).

### 8. Phases

c-aud §8.11 phases A0–A6 run inside milestone M6 (parallel from M1).

## Consequences

**Positive**

- Every sound is driven by a physical event; the engine needs no audio assets (G-ZERO).
- Offline QA renders equal what players hear (deterministic LOD).

**Negative**

- The audio CPU budget (10.8 / 22.5 / 51.7 core-ms [ESTIMATE SYN §5.3]) is about twice 06's
  allowance and adds to the LOW gap (ADR 0009). ADR 0022 L32: only its worker share
  (4.0 / 9.6 / 27.8 [DERIVED ADR 0022]) counts inside C; the rest runs on the real-time thread,
  bounded by AU-2.
- The human gate cannot pass until recordings exist (SYN §7 risk 5).
- Fire and water may stay below the 2AFC bar (c-aud §9).

**Follow-ups**

- Owner: start the recording programme in M6; arrange counsel review of US 9,937,422.
- B-AUD-FEM: the Rust sparse eigensolver must be within 2× of the scipy times before tier budgets
  are final (c-aud §8.3).
- Reconcile the audio RAM allocation (0.15 GB on LOW, SYN §5.4) with c-aud's ≈ 50 MB estimate.
  Settled by ADR 0019 L10: the audio RAM budget is 64 MB [EST c-aud §8.8]; SYN §5.4's
  0.15 / 0.25 / 0.5 GB return to the general RAM budget. L10 also fixes the render quantum at
  128 frames and keeps c-aud's CPU estimate.
- ADR 0019 L10: on MID and HIGH the audio work exceeds one core; decide in M6 how the work beyond
  one core is scheduled off the real-time thread.
- ADR 0022 L32 splits the audio CPU by thread: worker jobs count inside C (PF-4); the real-time
  thread is bounded by AU-2, which the MID and HIGH estimates exceed, so M6 moves render stages to
  workers or cuts those caps (B-AUD-CPU decides). L36: AU-8's 64 MB is LOW's; MID and HIGH TODO.

## Verification

- **B-AUD-OBJ** (SYN §3.2): modes within 2% of FEM, BEM within 1 dB, 0 clicks, 0 underruns over
  30 min of DS5 (M6 gate 1).
- **B-AUD-CPU**: ≤ 10.8 / 22.5 / 51.7 core-ms per 16.67 ms in LOW units (M6 gate 2).
- WAVs and objective reports committed under `docs/audio/` (M6 gate 3); patent review (M6 gate 4);
  recording programme started (M6 gate 5).
- **B-2AFC** (SYN §3.3): ≤ 118 / 200 correct; deferred until recordings exist; required at M9.

## Supersedes / Related

- Supersedes, where they conflict with c-aud §8: report 08's Hertz-always contact and free-free
  world damping; report 10's L1 and S3 gates and its uncalibrated MUSHRA "how synthetic ≤ 30" bar; 06's audio
  CPU allowance.
- SYNTHESIS D31's sentence "Its proxy bias is +17%" refers to the box proxy for fragments, not to
  the statistical surface model (c-aud §2.2).
- Related: 0002 (determinism), 0003 (`windows-sys`, `cpal`), 0006 (epochs), 0015 (contact events),
  0018 (threads).
