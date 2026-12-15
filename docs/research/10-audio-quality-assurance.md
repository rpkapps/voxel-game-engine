# 10: Audio quality assurance when the developers cannot listen

Phase-1 research report, audio QA domain. Date: 2026-12-15. Repo HEAD at time of writing: `74abd60`.

Scope: how to *guarantee* audio quality when every developer is an AI agent that cannot hear. It covers
why generated and naive procedural sound effects (SFX) sound cheap, an automated objective QA suite
with exact metrics and thresholds, reference data for materials and propagation, and a human listening
protocol. Synthesis is report 08 and propagation/runtime is report 09; this report measures both
reports' test criteria and corrects three of them (§3.4, §3.8).

**Evidence legend** (as in reports 01, 02, 08, 09): **[READ]** source read in this session;
**[SNIPPET]** abstract or secondary summary only; **[RECALLED]** from memory, unverified;
**[MEASURED]** produced by the prototype in §3.1; **[DERIVED]** analytic, checked numerically;
**[ESTIMATE]** arithmetic from stated assumptions; **[ASSUMPTION]** a threshold that must be calibrated
by listening (§4.4) before it can block a release.

Owner rule 9 applies: nothing here claims that anything "sounds good". All statements are objective
measurements. The final judge is the human panel of §4.4.

---

## 1. Summary and recommendation

**Recommendation: three layers of evidence. Each can fail a build, and each covers the others' blind
spots.**

1. **L1, white-box invariants.** Every voice logs what physics asked for: onset sample, modes
   (f, η, gain), contact duration τ and impulse J, energy budget, and parameter ramps. Tests compare
   the audio against this log. These checks are exact and cheap, and they work where black-box
   detectors are provably blind (noise textures, §3.4).
2. **L2, black-box metrics** on WAV stems from a deterministic offline harness: true peak, loudness,
   clicks, DC, noise floor, aliasing, zipper, band T30, spectral evolution, inharmonicity, onset,
   repetition, reverb, energy, determinism, and block-size and sample-rate invariance. **No metric may
   gate anything until it passes analytic test vectors.** Two of the tools tested here failed theirs
   (§3.2, §3.4).
3. **L3, human listening.** A MUSHRA-lite test (Multiple Stimuli with Hidden Reference and Anchor)
   against real recordings, plus ABX runs that calibrate every [ASSUMPTION] threshold in L2. A commit
   needs L1+L2; a milestone needs L3.

No metric can certify "does not sound like AI". The suite can show that every *known mechanism* of
cheapness is absent (§2); only listeners can show that the result convinces. No AI-generated audio
is used anywhere, not even as a test anchor.

**Main findings** [MEASURED unless tagged]:

- **True peak.** The ITU-R BS.1770 4× interpolator under-reads by up to 0.295 dB on stationary sines
  below 20 kHz, and by up to 0.157 dB on band-limited pulses. Sample peak under-reads by up to 3.01 dB.
  The `math-dsp` 0.5.20 crate's table over-reads by up to +6.08 dB and is not a valid interpolator.
- **Loudness.** The integrated loudness of a one-shot depends on padding: one impact reads −26.43 or
  −27.16 LUFS. Max-momentary loudness M_max is invariant (−21.21 LUFS). Use M_max for events.
- **Clicks.** Report 09's T4 rule ("jump above 4× local RMS slope") has these problems:
  - it raises 2–25 false alarms per 2 s on clean noise and impacts;
  - it detects only 0–71 % of injected defects;
  - it passes a block-stepped zipper with sidebands at −41.7 dB.

  An order-32 autoregressive (AR) residual detector with onset masks has 0 masked false alarms on 10
  of 11 clean signals. On tonal and impact signals it detects 10/10 of gain steps ≥ 0.1 dB, spikes
  ≥ 0.5× RMS, DC steps ≥ 1 % RMS, skips and dropouts. On white and pink noise it detects **0/10**, so
  noise needs L1 and the block-size null test.
- **Decay.** Schroeder T30 with noise compensation is within −1.3…+2.1 % for η ≤ 0.05. Without
  compensation, errors reach +456 000 %. Octave-band T30 is valid only while B·T = 1.556/η ≳ 16
  [DERIVED]; damped materials need the per-partial estimator, which put 44 of 46 partials within
  ±3.5 %.
- **Variation.** The repetition distance D_shape (spectral shape, level removed) measures:
  - ±1 dB gain jitter: 0.00 dB;
  - ±1 % pitch jitter: 1.35 dB median;
  - strike point moved 1 cm: 7.04 dB.

  Report 08's T14 threshold (≥ 1 dB) therefore passes pure pitch jitter, the very tell it forbids.
- **Static spectra.** Rayleigh damping moves a steel plate's centroid from 2577 to 876 Hz within
  200 ms. Uniform damping leaves it at 6720 → 6726 Hz.
- **Reverb.** Checking against plain Sabine would fail a correct renderer: a 10×8×4 m room at α = 0.02
  is 8.47 s by Sabine but 6.85 s by Eyring plus air absorption (−19 %); a 40×30×15 m hall is 21.47 s
  vs 13.52 s (−37 %).
- **Determinism.** The same summation order gives bit-identical output. Reversing the f32 summation
  order changes 4113 of 4800 samples (maximum difference 1.19e-7).
- **Cost.** True peak costs 17–19 ns/sample and the AR detector 86–105 ns/sample (f64, scalar). A full
  L2 pass over one minute of mono audio is ≈ 0.4 s on one core [ESTIMATE].

| Decision | Choice |
|---|---|
| QA crate | `audio-qa`, std only, f64 analysis, own BS.1770 code; **no `math-dsp` dependency** |
| Peak gate | Reference meter (FFT ×64 or ≥ 16× long-sinc) ≤ −1.0 dBTP; BS.1770 4× meter reported |
| Event loudness | M_max (400 ms) per event; integrated loudness only for scenes ≥ 10 s |
| Click gate | AR(32) residual + exact zero-run/repeat + onset masks from the event log |
| Decay gate | White-box per-mode T60 (1 %) + band T30 for η ≤ 0.05 + per-partial η median |
| Repetition gate | D_shape ≥ 3 dB for ≥ 90 % of consecutive same-object pairs [ASSUMPTION] |
| Invariance gates | Bit-identical reruns; block-size null ≤ −55 dB; rate null ≤ −50 dB [ASSUMPTION] |
| Human gate | MUSHRA-lite vs recordings with hidden reference, 3.5 kHz anchor and a naive-procedural anchor |

---

## 2. Survey

### 2.1 Why AI-generated SFX sound bad

Each mechanism below is structural, not a matter of model quality.

- **Band limit and time resolution.**
  - AudioLDM resamples everything to 16 kHz and uses a mel front end with fmax = 8 kHz and hop = 160
    samples (10 ms) [READ, arXiv 2301.12503].
  - AudioGen also works at 16 kHz [READ, 2209.15352].
  - Stable Audio 2 uses a 21.5 Hz latent rate, about 46 ms per latent [READ, 2404.10301].
  - Hard-striker Hertz contacts last 47–440 µs (§3.6; about 2 ms for rubber). In a hard impact,
    15 % of the first 2 ms of energy lies above 10 kHz (steel: −8.2 dB, §3.7).
  - So a 16 kHz model cannot represent the material cue at all (Nyquist is 8 kHz). Its decoder must
    *invent* a transient 20× (10 ms hop) to 1000× (46 ms latent) shorter than its time step. The
    audible result is a smeared or pre-echoed attack (Wikipedia "Pre-echo" [READ]).
- **Decoder artifacts.**
  - Transposed and sub-pixel convolution upsamplers add tonal and "filtering" artifacts [READ, Pons
    et al., 2010.14356].
  - Nonlinear activations alias unless anti-aliased; BigVGAN's anti-aliased module exists to fix this
    [READ, 2206.04658].
- **Metrics that grade generators barely track perception.**
  - Fréchet Audio Distance (FAD) correlates 0.52 with human ratings [READ, Kilgour, 1812.08466].
  - In the DCASE 2023 Foley challenge, the ranking by FAD-Eval had a Spearman correlation of only
    0.238 with the listening-test ranking (0.524 for FAD-Dev) [READ, 2304.12521].
  - FAD is biased by sample size, by the embedding and by the reference set [READ, Gui et al.,
    2311.01616].
  - A pipeline "validated" by FAD is therefore not validated.
- **No physical coupling.** A text prompt carries no impact speed, contact point, geometry or
  listener position. The same prompt yields unrelated sounds, and different speeds do not brighten
  monotonically. Physics-conditioned generators exist [READ abstract, Su et al., 2303.16897], but
  runtime AI and AI assets are banned here (AGENTS.md).
- **Library-style tells.** One-shots with identical decays, random pitch/volume jitter as the only
  variation, and loudness that is normalised rather than physical.

### 2.2 Why naive procedural audio sounds bad

| Defect | Mechanism | Metric (§4.2) | Measured contrast (§3) |
|---|---|---|---|
| Missing attack noise / harsh "ping" | Raw impulse instead of a contact force | Onset HF ratio, attack time, τ (L1) | Steel: raw −4.6 dB vs Hertz −8.2 dB above 10 kHz |
| Identical decays across materials | One damping law for all | Per-band T30, per-partial η | Wood vs steel η at 1 kHz: 2.21e-2 vs 9.84e-4 |
| Static spectrum | Uniform decay rate | Centroid late/early ratio | 1.00 (uniform) vs 0.34 (Rayleigh) |
| "Beep" timbre | Harmonic partials on solids | Harmonic fraction | 1.00 tone vs 0.00 plates |
| Machine-gun repetition | Gain/pitch jitter only | D_shape | 0.00 / 1.35 dB vs 7.04 dB (1 cm move) |
| Zipper | Block-rate parameter steps | Sidebands at block rate | −41.7 dB stepped vs −89.1 dB ramped |
| Aliasing grit | Naive oscillators, clipping | Alias-to-signal ratio | Saw −13.8 dB naive vs −90.1 dB additive |
| Clicks, truncation | Missing fades, voice steal | AR detector, end level | 10/10 detection at −30 and −50 dB re peak |
| DC, rumble | Unbalanced sources | Event mean | Radiated pressure has zero mean, ∫p dt = 0 [DERIVED] |
| Wrong loudness | Velocity not mapped to level | LU per velocity doubling | Physics gives 6.1–7.3 |
| Dry, placeless | No room or air | T30 vs Eyring + air | §3.11 |
| Non-deterministic | Thread-order float sums | Hash | 4113 of 4800 samples differ |

### 2.3 Standards and tools

- **ITU-R BS.1770** [SNIPPET for the PDF; coefficients READ in crate sources]:
  - K-weighting (pre-filter plus RLB high-pass);
  - 400 ms blocks with 75 % overlap, absolute gate −70 LUFS, relative gate −10 LU;
  - true peak via 4× polyphase FIR, 12 taps per phase (Annex 2).
- **EBU R128:** −23 LUFS target and −1 dBTP maximum true peak in production [READ, Wikipedia].
  - EBU Tech 3341 conformance signals [RECALLED].
  - Sony's −24 LUFS game target appears in report 09 as SNIPPET only.
- **Decay measurement:**
  - ISO 3382: Schroeder backward integration, T20/T30, and the B·T rule of thumb [RECALLED].
  - Lundeby noise-floor truncation [RECALLED].
- **ITU-R BS.1534-3 MUSHRA** [READ, Wikipedia]:
  - hidden reference;
  - 3.5 kHz and 7 kHz low-pass anchors;
  - post-screening drops listeners who rate the hidden reference below 90 on more than 15 % of items.
- **Other listening methods:**
  - BS.1116 for small impairments [READ, Wikipedia].
  - ABX [READ, Wikipedia].
- **Audio/video (AV) sync** [READ, Wikipedia]:
  - ITU BT.1359 detectability is 45 ms audio lead to 125 ms lag;
  - EBU R37 allows +40/−60 ms end to end;
  - ATSC allows 15 ms lead and 45 ms lag.
- **Rust crates** [READ, source]:
  - `ebur128` 0.1.10.
  - `ebur128-stream` 0.2.0. Its true-peak table matches BS.1770 to 3.75e-9.
  - `math-dsp` 0.5.20. Its table is wrong (§3.2).
  - The engine needs about 300 lines of its own code instead (rule: minimal dependencies).
- **webMUSHRA** has a custom Fraunhofer licence with a patent clause [READ]. A 200-line in-repo HTML
  page avoids it.

### 2.4 Ground truth

- **RealImpact:** 150 000 recordings of 50 everyday objects, struck under control, with annotations
  [READ, 2306.09944]. This is the primary reference for η(f), mode frequencies and level. Check its
  licence before redistributing any clip.
- **ObjectFolder 2.0:** 1000 simulated objects [READ, 2204.02389]. It is simulation, not ground truth.
- **DiffSound** [READ, 2409.13486] and **ImpactMat** [READ abstract, 2610.07061] estimate material
  parameters from recordings. They are allowed *offline only*, to fit η tables.
- **Material perception:**
  - Decay is the dominant material cue [SNIPPET, Klatzky, Pai and Krotkov 2000].
  - Bézat et al. built perceptual models of impact sounds from lab listening [READ abstract,
    1003.4908].

---

## 3. Quantitative analysis

### 3.1 Prototype and machine

- **Location:** `/tmp/claude-0/s/285910156668/scratchpad/proto-audio-qa/` (throwaway).
- **Rust crate `rs/`** (std only, f64):
  - `meter.rs`: BS.1770 meter;
  - `click.rs`: detectors;
  - `analysis.rs`: Schroeder, features, repetition;
  - `synth.rs`: exact analytic modal response to a sampled Hertz force, plus test signals.
- **Python checks:** `py/tables.py`, `py/eta_est.py`, `py/blockinv.py`, `py/zip09.py`.
- **Commands:**
  - `cargo build --release && ./target/release/proto_audio_qa all` (35.7 s wall);
  - `... wav <files>`;
  - `python3 -I py/<x>.py`.
- **Outputs:** `out/*.txt`.
- **Machine:** 4-core Intel Xeon @ 2.30 GHz, rustc 1.97.0.
- **Test bodies:** a simply supported Kirchhoff plate, 0.4 × 0.3 m, with Rayleigh damping:

  | Plate | E | ν | ρ | α | β | h |
  |---|---|---|---|---|---|---|
  | Steel | 200 GPa | 0.29 | 7850 | 5 | 3e-8 | 3 mm |
  | Wood | 11 GPa | 0.25 | 750 | 60 | 2e-6 | 10 mm |
  | Glass | 62 GPa | 0.20 | 2600 | 1 | 1e-7 | 4 mm |

- **Strikers:** a steel ball (r 1 cm) and a rubber ball (r 2 cm, E 0.01 GPa).
- **Modal response:** the exact integral C(t) = ∫F(u)e^{−su}du per mode, with modes ≥ 0.45·fs culled,
  so the renders themselves are alias-free.

### 3.2 True peak

| Test (48 kHz) | Sample peak | BS.1770 4× | `math-dsp` table |
|---|---|---|---|
| fs/4 sine at 45° (true peak 0 dB; numpy FFT ×64: 0.0000 dB) | −3.010 dB | +0.045 dBTP | +4.675 dBTP |
| Sines, 50 Hz–20 kHz, worst of 48 phases | −3.010 dB | −0.295 / +0.204 dB | +0.031 / +6.076 dB |
| Band-limited pulse, B = 10 / 15 / 18 / 20 kHz, 64 offsets, worst | −0.629 / −1.443 / −2.111 / −2.640 dB | −0.069 / −0.091 / −0.137 / −0.157 dB | – |
| 21 / 22 kHz sines | – | −0.33 / −0.55 dB | – |

- **ITU table.** Phases 1 and 2 have −0.237 dB DC gain (coefficient sums 0.973), which explains
  part of the under-read.
- **`math-dsp` table.** One phase is the identity, the others have +4.6 to +5.2 dB peaks, and the
  group delays are inconsistent (7.87, 7.46, 6.0 and 3.54 samples). Both orientations of the table
  were tested. It is not an interpolator.
- **Cost:** 17.4–19.2 ns/sample, scalar f64, 48 MAC/sample.
- **Consequence.** A 4× meter reading −1.0 dBTP may hide −0.7 dBTP. The QA gate uses an exact
  reference meter (FFT ×64 for files, ≤ 10 min; or ≥ 16× long-sinc streaming). The limiter targets
  −1.3 dBTP on its own 4× detector [ESTIMATE: 0.3 dB worst-case margin].

### 3.3 Loudness

- **K-weighting gain:**

  | Frequency | 31.5 Hz | 100 Hz | 1 kHz | 2 kHz | 4 kHz | 10 kHz |
  |---|---|---|---|---|---|---|
  | Gain (dB) | −7.790 | −1.133 | +0.698 | +3.071 | +3.968 | +4.042 |

- **Conformance:**
  - 0 dBFS 1 kHz mono sine: −3.004 LKFS (expected −3.01).
  - Stereo 1 kHz sine at −23 dBFS per channel: −22.993 LUFS (Tech 3341 case 1: −23.0 ± 0.1
    [RECALLED]).
- **Padding.** A 1 s steel impact (peak −6 dBFS) reads −26.43 LUFS integrated with no padding and
  −27.16 LUFS with 1 s or 5 s of silence appended. M_max stays −21.21 LUFS in every case. Gating
  makes integrated loudness depend on how much tail is included, so per-event gates use M_max.
- **Loudness vs impact speed** (LU per doubling of v):

  | Pair | v = 0.5→1 m/s | v = 4→8 m/s | Contact time τ |
  |---|---|---|---|
  | Steel plate, steel ball | 6.20 | 6.13 | 81 → 47 µs |
  | Wood plate, steel ball | 6.15 | 6.11 | 202 → 116 µs |
  | Wood plate, rubber ball | 7.29 | 6.55 | 2734 → 1570 µs |

- **Physics of the slope.** When the force spectrum is flat over the modes, level ∝ J ∝ v, i.e.
  6.02 dB per doubling. A shortening τ adds brightness, hence ≥ 6.02. The gate is therefore
  6.0–7.5 LU per doubling [ASSUMPTION]. A flat or sub-6 dB slope means velocity is not driving the
  synthesis.

### 3.4 Clicks, dropouts and zipper

**Detectors.**

- **Naive (D0):** my reading of report 09 T4. Flag n if |x[n]−x[n−1]| > 4 × the RMS of the first
  difference over ±256 samples.
- **AR (D1):**
  - Fit an order-32 predictor (Levinson–Durbin) on the previous Hann-windowed 1024-sample block.
  - Compute the residual on the current block, then take its first difference.
  - Flag samples above 12σ, where σ = max(1.4826·MAD, 1e-4·block RMS, 1e-7).
  - Mask [−64, +1280] samples around each *declared* onset from the event log.
- **D2:** runs of ≥ 8 exact zeros between active (≥ −60 dBFS) neighbours, plus sudden bit-identical
  64-sample block repeats.

**False alarms on clean signals** (events per 2 s; masked count in brackets):

| Detector | Sines 0.1–18 kHz | White | Pink | Log chirp | Steel impacts | Wood impacts | Crackle |
|---|---|---|---|---|---|---|---|
| Naive | 0 | 2 (2) | 8 (8) | 0 | 25 (15) | 17 (13) | 63 (7) |
| AR | 0 | 0 | 0 | 2 (2) | 3 (0) | 5 (0) | 56 (0) |

The two chirp flags fall at 1.941 s and 1.963 s, at about 17–19 kHz near the end of a 5-octave/s
sweep.

**Detection of injected defects** (10 random positions per signal; quiet positions skipped):

| Defect | AR + D2 on tonal and impact signals | AR + D2 on white or pink noise | Naive, all signals |
|---|---|---|---|
| Gain step 0.1 / 0.3 / 1 / 3 dB | 10/10 each† | 0/10 | 0 / 1.1 / 11.7 / 21.3 % |
| Spike 0.5 / 1 / 2 / 4 × local RMS | 10/10 each | 0/10 | 36–71 % |
| DC step 1 / 3 / 10 / 30 % of RMS | 10/10 each | 0/10 | 0–23 % |
| Skip of 1 / 4 / 16 samples | 10/10, except 100 Hz skip(1) 9/10* | – | 0–43 % |
| Dropout of 128 samples | 10/10 | 10/10 (D2) | 36 % |
| Tail truncation at −30 / −50 dB re peak (wood) | 10/10 | – | 100 % |

\*Skip(4) at 12 kHz and skip(16) at 12 and 18 kHz remove whole periods, so there is no defect to find.
†Wood impacts decay fast, so only 3–4 positions per defect were loud enough to count; all were hit.

- **AR cost:** 86–105 ns/sample.
- **Correction to report 09 T4.** D0 false-alarms on clean noise and impacts, and misses most defects.
  For a 1 kHz sine at −6 dBFS with gain moving 0 → −20 dB over 200 ms in 128-sample steps:
  - the sidebands at 1 kHz ± k·375 Hz sum to −41.7 dB;
  - D0 raises 0 flags;
  - T4's second clause (energy ≥ 16 kHz ≤ −60 dB) reads −61.6 dB and **passes**.

  Per-sample linear ramps give −89.1 dB and exact ramps −110.8 dB. The zipper gate must measure
  sidebands at the block rate (§4.2 Z1).
- **Report 08 T7** ("no sample step above the band-limited bound"). If this is Bernstein's bound
  2πB·peak/fs, it equals 2.62 × peak at B = 20 kHz. No step between samples bounded by ±peak can exceed
  2 × peak, so the check cannot fail for B > fs/π = 15.3 kHz [DERIVED]. Replace it with D1 + D2.
- **Noise blind spot and the block-size null test.** No sample-level detector can see a 4σ spike in
  Gaussian noise: about 6 such samples occur naturally in 2 s. Detection therefore comes from
  *differential* renders (`py/blockinv.py`). White noise with a 0 → −20 dB ramp was rendered at several
  control-block sizes and compared with a per-sample exact render; residual re signal during the ramp:

  | Block | Stepped gain | Per-sample linear |
  |---|---|---|
  | 32 | −47.3 dB | −105.4 dB |
  | 128 | −35.1 dB | −62.7 dB (ramp corner falls mid-block) |
  | 512 | −23.1 dB | −49.9 dB |

  A 3 dB gain error lasting 100 ms leaves a −33.1 dB residual. The gate is residual(block 128 vs
  block 1) ≤ −55 dB during parameter motion [ASSUMPTION]. It requires counter-based noise generators
  keyed by (event id, absolute sample), so that the noise is independent of block size.

### 3.5 Decay

Octave-band T30 used a zero-phase FFT band filter and Schroeder integration. Each band held three
modes, the renders were 6 s long, and noise sat at −60 dB re peak. Errors vs analytic T30:

| η | True T30 range | Noise-compensated | T20 compensated | Uncompensated |
|---|---|---|---|---|
| 0.001 | 0.62–4.98 s (500 Hz–4 kHz) | −0.1 … −0.8 % | −1.6 … −2.4 % | +0.9 … +4574 % |
| 0.01 | 0.062–1.99 s | −1.3 … +0.6 % | −1.2 … −1.9 % | +1.0 … +47 319 % |
| 0.05 | 0.012–0.398 s | −0.9 … +2.1 % | −0.3 … +2.2 % | +8.1 … +229 058 % |
| 0.1 | 0.006–0.199 s | +1.5 … +6.3 % | +0.3 … +14.0 % | to +456 167 % |

- **Long decays.** At η = 0.001, 250 Hz reads −17.1 % because T = 9.95 s exceeds the 6 s render, and
  125 Hz is not measurable. Render length must be ≥ 1.5 × T60 [ESTIMATE].
- **Bandwidth–time limit** [DERIVED]:
  - mode half-power bandwidth η·f;
  - octave bandwidth B = f/√2;
  - T = 2.2/(η·f) (exact constant ln 1000/π = 2.1988);
  - so B·T = 1.556/η.
- **Consequence.** "B·T > 16" [RECALLED, ISO 3382 practice] means η < 0.097, consistent with the bias
  that appears at η = 0.1 even without noise (clean +1.8 … +6.0 %). Wood (η ≈ 0.02–0.08, §3.10) is near
  the edge, so white-box per-mode checks carry the load.
- **Per-partial η estimator** (`py/eta_est.py`: STFT peak tracking with a log-slope fit, 8 partials,
  noise at −90 and −60 dB):
  - steel-like and wood-like Rayleigh cases: −3.5 … +2.8 %;
  - constant η = 0.01: one −5.7 % and one gross −87.7 % outlier;
  - total 44 of 46 within ±3.5 %.
  - **Use the median over ≥ 4 partials per band.**

### 3.6 Contact onset (Hertz)

Contact time τ = 2.87·(m²/(R·E*²·v))^0.2 matched RK4 integration within 0.1 % in every row; the impulse
was exactly 2mv. Steel ball, r = 1 cm, m = 32.9 g, v = 1 m/s. Force-spectrum −3/−10 dB points are on a
0.48 kHz FFT grid.

| Struck material (E) | τ (µs) | −3 / −10 dB (kHz) | Level at 20 kHz |
|---|---|---|---|
| Steel (200 GPa) | 70.7 | 9.54 / 16.69 | −16.4 dB |
| Aluminium (68) | 91.9 | 7.63 / 12.87 | −42.3 dB |
| Float glass (72) | 92.2 | 7.63 / 12.87 | −41.3 dB |
| Granite (~50, SNIPPET-level E) | 102.7 | 6.68 / 11.44 | −29.6 dB |
| Concrete (30) | 122.9 | 5.72 / 9.54 | −33.0 dB |
| Oak along grain (~11) | 171.7 | 4.29 / 7.15 | −40.2 dB |
| Oak across grain (~0.9 [DERIVED from E_T/E_L ≈ 0.08, SNIPPET]) | 439.1 | 1.91 / 2.86 | −76.4 dB |
| HDPE (1) | 428.2 | 1.91 / 2.86 | −64.3 dB |

- **Speed dependence:** glass reads τ = 146.1 / 92.2 / 58.1 µs at 0.1 / 1 / 10 m/s.
- **Grain.** Grain direction alone changes the bandwidth by 2.2× in this table. Wood "with grain" must
  be a per-voxel orientation, not a material constant.
- **Hard vs soft contacts** (plate renders, §3.7). The 10–90 % attack on a 0.25 ms RMS envelope cannot
  resolve hard contacts: steel reads 0.167 ms for τ = 61.5 µs. It does track soft contacts: rubber on
  wood reads 1.979 ms for τ = 2.07 ms. So:
  - hard contacts are checked by L1 τ and by the spectral onset ratio;
  - attack time is used only for τ ≥ 0.5 ms.

### 3.7 Spectral evolution, flatness, inharmonicity

Plate struck at (0.2, 0.15), observed at (0.13, 0.11), v = 2 m/s:

| Case | Attack | E > 10 kHz in first 2 ms | Centroid 0–85 ms → 200–285 ms | Harmonic fraction |
|---|---|---|---|---|
| Steel, raw impulse | 0.000 ms | −4.6 dB | 2783 → 886 Hz | 0.00 (27 peaks) |
| Steel, Hertz | 0.167 ms | −8.2 dB | 2577 → 876 Hz | 0.00 (27 peaks) |
| Glass, Hertz | 0.208 ms | −12.1 dB | 1194 → 346 Hz | 0.00 (14 peaks) |
| Wood, steel ball | 0.083 ms | −26.2 dB | 312 → 311 Hz (one dominant mode) | n/a (2 peaks) |
| Wood, rubber ball | 1.979 ms | −28.6 dB | 311 → 311 Hz | n/a (1 peak) |
| Steel, uniform decay 91.96/s | – | – | 6720 → 6726 Hz | – |

- **Centroid drift.** With constant or rising η, T60 ∝ 1/f, so the centroid must fall. A static
  centroid in a body with ≥ 3 strong modes is non-physical damping. The wood rows show the rule needs
  that ≥ 3-mode condition.
- **Harmonic fraction** is the share of peaks within 0.03·f0 of a harmonic of the best f0 (≤ 24
  harmonics, ≥ 3 peaks). It reads 1.00 for a 10-harmonic tone and 0.17 for a free-free beam.
- **Flatness depends on the estimator.** For white noise:
  - a single periodogram gives 0.552 (theory e^{−γ} = 0.561);
  - Welch averaging gives 0.988;
  - pink noise (Welch) gives 0.454 and a sine 1.96e-14.

  Any flatness threshold must name its estimator.
- **Event DC:** |mean| is 1e-6 to 2.3e-5 at peak 0.5, i.e. at most −86.7 dB re peak.

### 3.8 Repetition

D is the RMS difference in dB over a 1/3-octave × 10 ms spectrogram of the first 300 ms, with a −60 dB
floor. D_shape is the same after per-frame level normalisation.

| Variation between consecutive hits | D min / median / max (dB) | D_shape median (dB) |
|---|---|---|
| Identical input | 0 (bit-identical) | 0 |
| Gain ±1 dB | 0.05 / 0.66 / 0.95 | 0.00 |
| Velocity × U(0.8, 1.25) | 0.05 / 0.89 / 1.95 | 0.03 |
| Pitch ±1 % (all modes) | 0.01 / 1.36 / 2.60 | 1.35 |
| Strike point moved 1 cm | 5.39 / 7.09 / 7.33 | 7.04 |
| Strike point moved 5 cm | 9.97 / 12.19 / 12.63 | 11.80 |
| Random strike point | 10.10 / 13.96 / 15.27 | 13.55 |

- **Correction to report 08 T14** (≥ 1 dB). That threshold passes ±1 % pitch jitter, which report 08
  §4.9 forbids as the only variation. Strike-point physics gives ≥ 5.4 dB. The gate is D_shape ≥ 3 dB
  for ≥ 90 % of consecutive same-object pairs [ASSUMPTION; ABX calibration in §4.4].

### 3.9 Aliasing, zipper, determinism

- **Aliasing**, alias energy re total:
  - saw at f0 = 1661.3 Hz: naive −13.8 dB, PolyBLEP −29.6 dB, additive −90.1 dB;
  - 7.1 kHz sine hard-clipped 6 dB over full scale: −25.4 dB at 48 kHz, −59.9 dB with 8× oversampling.
  - Report 08 measured −77 to −100 dB for its 16× FIR force path.
- **Zipper:** −41.7 / −89.1 / −110.8 dB for block-stepped / per-sample linear / exact (§3.4).
- **Determinism:** the FNV-1a hash of the f32 bits matches across runs (`ea65bb0b1cf8945e`). Reversed
  summation order differs in 4113/4800 samples, maximum 1.19e-7. Mixing must therefore use a fixed
  reduction order, voice-id sorted with a fixed thread-partition tree, independent of scheduling.

### 3.10 Reference data

**Mechanical.** This table is consistent with report 08 §4.3; tags follow the original source. η is the
loss factor; T60 = 2.2/(η·f).

| Material | ρ (kg/m³) | E (GPa) | ν | η |
|---|---|---|---|---|
| Granite (stone) | 2650–2750 [READ] | 40–55 [08: SNIPPET] | 0.25 [08: SNIPPET] | 0.005 [08: SNIPPET] |
| Concrete, high-strength | 2400 [RECALLED] | 30 [READ] | 0.20 [RECALLED] | 0.004–0.05, conflicting [08: SNIPPET] |
| Oak/hardwood, along grain | 750 (NeuralSound preset) [READ] | 9.5–11.9 beech, 9.6–11.3 red maple [READ] | orthotropic | 0.022 at 1 kHz (preset) [DERIVED] |
| Wood, across grain | as above | E_T/E_L ≈ 0.080, E_R/E_L ≈ 0.125 (white ash) [SNIPPET] | – | not verified |
| Steel A36 | 7750–8050 [READ] | 200 [READ] | 0.29 (preset) [READ] | 1e-4–1e-2 [08: SNIPPET]; 9.8e-4 at 1 kHz (preset) |
| Aluminium | 2700 [READ] | 68 [READ] | 0.33 [RECALLED] | not verified |
| Soda-lime glass | 2520 [READ] | 72 [READ] (float 47.7–83.6) | 0.20–0.24 [READ/08] | 6e-4–2e-3 [08: SNIPPET]; 7.9e-4 at 1 kHz (preset) |
| Ceramic | 2700 (preset) [READ] | 72 (preset) [READ] | 0.19 (preset) | 1.6e-3 at 1 kHz (preset) [DERIVED] |

**Rayleigh presets** from NeuralSound `femModel.py` [READ], with damping C = αM + βK, so
η(f) = α/ω + βω and T60 = 13.8155/(α + βω²) [DERIVED]:

| Preset (α, β) | η at 125 Hz / 1 kHz / 4 kHz | T60 at 125 Hz / 1 kHz / 4 kHz (s) |
|---|---|---|
| Ceramic (6, 1e-7) | 7.72e-3 / 1.58e-3 / 2.75e-3 | 2.279 / 1.389 / 0.200 |
| Glass (1, 1e-7) | 1.35e-3 / 7.87e-4 / 2.55e-3 | 13.013 / 2.792 / 0.215 |
| Wood (60, 2e-6) | 7.80e-2 / 2.21e-2 / 5.27e-2 | 0.226 / 0.099 / 0.010 |
| Iron (5, 1e-7) | 6.44e-3 / 1.42e-3 / 2.71e-3 | 2.729 / 1.544 / 0.203 |
| Steel (5, 3e-8) | 6.39e-3 / 9.84e-4 / 9.53e-4 | 2.753 / 2.234 / 0.577 |
| Polycarbonate (0.5, 4e-7) | 9.51e-4 / 2.59e-3 / 1.01e-2 | 18.501 / 0.848 / 0.055 |

- **Rayleigh extrapolates badly.** Polycarbonate rings for 18.5 s at 125 Hz. This agrees with report
  08's decision to store η(f) per octave, fitted to RealImpact or bar measurements. The tests check the
  engine against that table, never against Rayleigh.
- **Thresholds scale with η.** A 1 kHz mode rings 21.99 s at η = 1e-4 and 0.022 s at η = 0.1 [DERIVED].
  That 1000× range sets the decay-test render lengths.

**Absorption coefficients**, random incidence, octave bands 125 Hz–4 kHz:

| Surface | 125 | 250 | 500 | 1k | 2k | 4k | Source |
|---|---|---|---|---|---|---|---|
| Rough concrete | 0.02 | 0.03 | 0.03 | 0.03 | 0.04 | 0.07 | pyroomacoustics (Vorländer) [READ] |
| Smooth unpainted concrete | 0.01 | 0.01 | 0.02 | 0.02 | 0.02 | 0.05 | same |
| Brickwork | 0.01 | 0.02 | 0.02 | 0.03 | 0.03 | 0.04 | same |
| Limestone | 0.02 | 0.02 | 0.03 | 0.04 | 0.05 | 0.05 | same |
| Marble | 0.01 | 0.01 | 0.01 | 0.02 | 0.02 | 0.02 | same |
| Ceramic tiles | 0.01 | 0.01 | 0.01 | 0.02 | 0.02 | 0.02 | same |
| Glass, 3 mm | 0.08 | 0.04 | 0.03 | 0.03 | 0.02 | 0.02 | same |
| Wood, 1.6 cm on planks | 0.18 | 0.12 | 0.10 | 0.09 | 0.08 | 0.07 | same |
| Solid wooden door | 0.14 | 0.10 | 0.06 | 0.08 | 0.10 | 0.10 | same |
| Hard surface (average; use for metal) | 0.02 | 0.02 | 0.03 | 0.03 | 0.04 | 0.05 | same |
| Snow (σ 12.5) | 0.71 | 0.82 | 0.89 | 0.92 | 0.93 | 0.92 | Delany–Bazley [DERIVED; σ RECALLED] |
| Forest floor / leaf litter (σ 31.5) | 0.51 | 0.66 | 0.79 | 0.87 | 0.91 | 0.92 | same |
| Loose soil, grass (σ 80) | 0.32 | 0.46 | 0.61 | 0.75 | 0.85 | 0.90 | same |
| Pasture (σ 200) | 0.19 | 0.28 | 0.41 | 0.56 | 0.71 | 0.82 | same |
| Compacted dirt, gravel (σ 500) | 0.11 | 0.16 | 0.25 | 0.37 | 0.51 | 0.66 | same |
| Dirt road (σ 2000) | 0.04 | 0.07 | 0.11 | 0.16 | 0.25 | 0.37 | same |
| Water | 0.001 | 0.001 | 0.001 | 0.001 | 0.001 | 0.001 | Impedance ratio [DERIVED] |

Notes on the absorption table:

- **Ground rows.** σ is flow resistivity in kPa·s/m², taken from my recollection of the Nord2000
  classes [RECALLED]. The rows assume a rigid-frame, semi-infinite, locally reacting ground, with
  random incidence from the Paris integral. Miki's model is within 0.08 of Delany–Bazley in every
  cell. Only the snow row lies wholly inside Delany–Bazley's validity range (0.01 < X = ρf/σ < 1);
  the others fall below it at low frequency or throughout, so treat them as estimates.
- **Sand.** No verified σ. Bracket it with the σ 80–500 rows and measure.
- **Metal.** Massive metal is rigid: for a steel half-space Z = ρc ≈ 4e7 rayl gives α ≈ 4e-5
  [DERIVED]. Real sheet metal absorbs through panel vibration; no data was found.
- **Water.** Z_water = 1.479e6 rayl vs Z_air = 413.2 rayl gives α = 1.12e-3.
- **Foliage.** As a surface, use the forest-floor row. As a volume, ISO 9613-2 gives a per-metre
  foliage attenuation [RECALLED values; search failed to verify]. Do not ship it until the standard is
  read.

**Air absorption**, ISO 9613-1 [formula RECALLED], 20 °C, dB/km:

| RH | 125 | 250 | 500 | 1k | 2k | 4k | 8k |
|---|---|---|---|---|---|---|---|
| 50 % | 0.45 | 1.32 | 2.73 | 4.66 | 9.86 | 29.42 | 103.91 |
| 30 % | – | – | – | 5.01 | 14.06 | 48.47 | 166.35 |
| 70 % | – | – | – | 4.98 | 9.02 | 22.91 | 76.62 |

- Values are at exact mid-bands 10^(0.3k).
- **Agreement:**
  - report 09 §3.2, to 0.01 dB/km;
  - my recollection of ISO 9613-2 Table 2 points [RECALLED].
- **Disagreement:** the pyroomacoustics table [READ] matches to ≤ 1 kHz but is 15–47 % lower at 2–8 kHz
  if read as an energy coefficient. This is unresolved, and report 09's T10 rightly demands the
  standard's own table.

### 3.11 Rooms

Air term 4mV at 1 kHz, 50 % RH. Critical distance r_c = √(A/16π) ≈ 0.057·√(V/T).

| Room (m), α | Sabine | Eyring | Eyring + air | r_c |
|---|---|---|---|---|
| 10×8×4, 0.02 | 8.47 s | 8.39 s | 6.85 s | 0.35 m |
| 10×8×4, 0.1 | 1.69 s | 1.61 s | 1.54 s | 0.78 m |
| 10×8×4, 0.3 | 0.56 s | 0.48 s | 0.47 s | 1.35 m |
| 40×30×15, 0.03 (cavern) | 21.47 s | 21.14 s | 13.52 s | 1.64 m |
| 3×3×2.5, 0.05 | 1.51 s | 1.47 s | 1.42 s | 0.22 m |

Stone rooms (α ≈ 0.02–0.05 from the table above) are exactly where Sabine-only checks fail by 19–37 %.
The RT60 gate is "Eyring + air ±10 %" (aligned with report 09 T2), never plain Sabine.

### 3.12 Trial run on report 08's renders

The suite was run on a snapshot of report 08's calibrated renders (1.0 = 20 Pa at 1 m;
`wavsnap/`, with SHA-256 prefixes logged in `out/`). This is a demonstration, not a bug report.

- **Velocity.** Granite at 0.5 → 2 → 6 m/s reads M_max −69.3 → −55.6 → −45.1 LUFS, i.e. 6.85 and 6.62 LU
  per doubling. The onset >10 kHz share rises −9.5 → −6.6 → −5.3 dB. Both pass the slope and
  brightness-monotonicity gates.
- **Clicks.** No AR clicks in any single impact.
- **Gravel.** The gravel pour raised 492 AR flags. Its 1093 contacts are real onsets; without the event
  log no detector can tell them from clicks.
- **Calibrated stems exceed full scale.** The oak renders read +2.38 and +6.59 dBTP. This is
  physically scaled, not clipping, so stems need calibration metadata and the peak gate applies after
  the mix and limiter.
- **Empty bands.** Band T30 in bands with no modes is meaningless (steel bar, 250 Hz: 0.047 s). Bands
  must be gated by energy (≥ −30 dB re strongest band [ASSUMPTION]).
- **Process lesson.** I nearly reported a 14 LU level bug between two renders. Reading the code showed
  that the "full" render adds acceleration noise. Compare like-for-like **component stems**, never
  mixes.

---

## 4. Recommended design

### 4.1 Harness and data

- **`qa-render` binary.**
  - Drives the real engine offline from a scripted scene file: seed, events and camera path.
  - Uses the same code as runtime, with a fixed thread-partition tree.
  - Writes per-bus and per-component f32 WAV stems (contact, modal, acceleration noise, continuum,
    reverb send, master).
  - Writes `stems.json` with calibration (Pa per full scale at 1 m), sample rate, block size, build
    hash and seed.
- **Event log** (`events.jsonl`), one line per event:
  - `id`, `class`, `object_id`, `material`;
  - `t_phys`, `onset_sample`;
  - `v_n`, `tau_us`, `J`;
  - `modes` (f, η, gain), `energy_in` and `energy_vib`;
  - fade-in/fade-out samples, `voice_end_reason`;
  - path gains per band.

  This log feeds the masks, the L1 checks and the repetition pairing.
- **`audio-qa` crate** (std only, f64, ≈ 2500 lines [ESTIMATE]):
  - `meter`: true peak, reference peak, K-weighting, M_max, integrated;
  - `click`: D1, D2;
  - `decay`: Schroeder, per-partial η;
  - `spectral`: centroid, roll-off, flatness, harmonic fraction, onset ratio;
  - `repeat`: D, D_shape;
  - `null`: block and rate invariance;
  - `room`: Eyring, air, r_c;
  - `report`: JSON results.
- **Test vectors and golden hashes.**
  - Every metric ships with analytic vectors (§6).
  - Golden render hashes live in `docs/audio/golden.json`. A hash change needs a commit note naming
    the intended change.

### 4.2 Metrics and thresholds

| ID | Metric (stem) | Pass | Basis |
|---|---|---|---|
| P1 | Reference true peak (master, after limiter) | ≤ −1.0 dBTP | R128 [READ]; §3.2 |
| P2 | Integer output clipping | 0 samples at full scale | – |
| P3 | NaN, Inf, subnormal in any stem or state | 0 | Report 08: subnormals cost 30–80× |
| D1 | Event DC: \|mean\| over event + tail | ≤ −80 dB re event peak | ∫p dt = 0; measured worst −86.7 dB |
| D2 | Master DC, 10 s windows | ≤ −80 dBFS | [ASSUMPTION] |
| N1 | Silence between events (non-ambient stems) | exactly 0, or ≤ −120 dBFS | [ASSUMPTION] |
| C1 | AR clicks outside event-log masks | 0 | §3.4 |
| C2 | Zero runs (≥ 8) or sudden block repeats in active audio | 0 | §3.4 |
| C3 | Voice end: last sample, or fade length | ≤ −90 dB re peak, or fade ≥ 5 ms | Report 09: 5–20 ms fades |
| Z1 | Zipper: sidebands at k·f_block, 20 dB move in 200 ms | ≤ −80 dB re carrier | −41.7 stepped / −89.1 ramped |
| Z2 | Block-size null (block 128 vs 1) during parameter motion | ≤ −55 dB re signal | §3.4 [ASSUMPTION] |
| A1 | Alias ratio of any nonlinear block (sine sweep) | ≤ −60 dB | §3.9 |
| A2 | Modes ≥ 0.45·fs submitted (L1) | 0 | §3.1 |
| A3 | Rate null: 96 kHz vs 48 kHz render, both low-passed at 20 kHz | ≤ −50 dB | [ASSUMPTION], not yet measured |
| L1 | Event M_max slope vs speed | 6.0–7.5 LU per doubling | §3.3 |
| L2 | Event M_max outliers within a class at equal speed | ≤ 6 LU from class median | [ASSUMPTION] |
| L3 | Scene integrated loudness (≥ 60 s reference scenes) | target ± 2 LU (target is a mix decision) | [ASSUMPTION] |
| T1 | Per-mode T60 vs logged η (L1, STFT) | ±1 % | Report 08 T8 |
| T2 | Band T30, energy-gated bands, render ≥ 1.5 T60 | ±5 % (η ≤ 0.05), ±10 % otherwise | §3.5 |
| T3 | Per-partial η median vs the material table η(f) | ±5 % | §3.5 |
| S1 | Centroid late/early (≥ 3 modes within 20 dB) | ≤ 0.9 | 0.34 vs 1.00 |
| S2 | Harmonic fraction, inharmonic classes | ≤ 0.5 | 0.00–0.17 vs 1.00 |
| S3 | Features (centroid, roll-off 95 %, Welch flatness) vs class corpus | within corpus 5–95 % range ± 20 % | [ASSUMPTION]; corpus = renders validated by T15/L3 |
| O1 | Contact τ vs Hertz (L1) | ±10 % | §3.6 |
| O2 | Onset >10 kHz share vs reference renderer | ±3 dB; non-decreasing with speed | §3.7, §3.12 |
| R1 | D_shape between consecutive same-object hits | ≥ 3 dB for ≥ 90 % of pairs | §3.8 [ASSUMPTION] |
| R2 | Identical event inputs | bit-identical output | §3.8 |
| V1 | Room T30 vs Eyring + air | ±10 % per octave | §3.11, report 09 T2 |
| V2 | Steady-state level vs L_W + 10·log10(Q/4πr² + 4/A) | ±1.5 dB at r = r_c and 4 r_c | [ASSUMPTION] |
| E1 | Per surface and band: R + A + T | = 1 ± 1e-6 | Data invariant |
| E2 | Any path or send gain | ≤ 1 (passive) | – |
| E3 | Reciprocity, omni source ↔ listener swap | ≤ 0.5 dB | [ASSUMPTION] |
| E4 | Contact energy balance (L1) | residual < 2 %, radiated ≤ vibration ≤ KE | Report 08 T5 |
| X1 | Determinism across runs and thread counts | identical hash | §3.9 |
| X2 | AV sync offline: onset sample vs t_phys·fs + fixed latency | ≤ 48 samples (1 ms) | BT.1359 detectability 45/125 ms [READ] |

### 4.3 CI tiers and cost

- **Per commit** (< 30 s on 4 cores):
  - all §6 analytic vectors;
  - 40 single-event renders (≈ 60 s of audio);
  - L1 on every event;
  - P, D, C, Z1, A2, T1, O1, R2 and X1.
  - Cost: AR + true peak ≈ 125 ns/sample → 0.36 s per mono minute [ESTIMATE from §3.2/§3.4].
- **Nightly:**
  - five 60 s scenes (destruction, gravel and debris, cave reverb, outdoor wind and rain, footsteps on
    6 materials);
  - Z2, A3 (the 96 kHz render doubles synthesis cost), V, E, R1, L and S;
  - stems in f64 analysis take 46 MB per stereo minute [ESTIMATE].
- **Runtime debug monitor:**
  - true peak, NaN/subnormal scan and DC on the master tap: ≈ 6 µs per 128-frame stereo quantum
    (2.67 ms), i.e. 0.2 % of a core [ESTIMATE];
  - optional AR: 27 µs (1 %).
  - It is a tap, so it adds zero latency.
- **Milestone:** L3 panel (§4.4) and the RealImpact comparison (report 08 T15).

### 4.4 Human listening protocol

**Renders** go in `docs/audio/qa-<date>/`: 48 kHz, f32, dry plus in-room, each with `stems.json` and a
README per item.

| Set | Content | Purpose |
|---|---|---|
| M | 8 materials × 3 speeds (0.5, 2, 6 m/s) × 2 strikers, dry, 1 m | Material identity, brightness vs speed |
| R | 10-hit sequences per material: physics variation vs ±1 % pitch jitter vs identical | Repetition; calibrates R1 |
| C | Same object: Hertz vs raw impulse; Rayleigh vs uniform damping; coupled vs uncoupled | Known-bad contrasts |
| P | 2 sources × 3 rooms (stone room, hall, outdoors) × 3 distances (1, 10, 40 m) | Room, distance, air |
| T | 60 s scenes from §4.3 | Overall plausibility, fatigue |
| A | Clips with audio offset by −80, −40, 0, +40 ms | AV sync check of the runtime |
| K | ABX pairs at graded defect sizes: clicks (0.1–3 dB steps), zipper (−40 … −90 dB), D_shape (0–8 dB), T60 ±(2, 5, 10, 20 %) | Calibrates every [ASSUMPTION] |

**MUSHRA-lite** (BS.1534-style, simplified):

- **Per item:** 4–6 stimuli:
  - hidden reference (a RealImpact or in-house recording of the same object class);
  - current build;
  - previous build;
  - the 3.5 kHz low-pass anchor;
  - a **naive-procedural anchor** (raw impulse, uniform damping, harmonic partials, pitch jitter).

  The naive anchor fixes the "synthetic" end of the scale without using AI audio.
- **Matching:** loudness-matched on M_max; fixed playback volume.
- **Questions:**
  - a 0–100 quality rating;
  - a separate 0–100 rating, "how synthetic or game-like does this sound";
  - forced-choice material identification.
- **Panel:** 8–12 items, 6–10 listeners, ≤ 30 min per session; headphone model logged.
- **Screening:** drop listeners who rate the hidden reference below 90 on more than 15 % of items.
- **Statistics:**
  - medians with 95 % bootstrap confidence intervals;
  - paired current-minus-previous differences;
  - material confusion matrix.
- **Pass conditions** [ASSUMPTION]:
  - no significant regression vs the previous build;
  - median "synthetic" rating ≤ 30;
  - material identification ≥ 80 % for stone/wood/metal/glass.
- **ABX:** 16 trials per pair; 12/16 correct gives p = 0.038 [DERIVED, binomial]. A metric threshold
  is set just below the smallest defect that ≥ 50 % of listeners detect.
- **Tooling:** a minimal in-repo HTML page plus `results.jsonl` (listener hash, build hash, item,
  stimulus, score, time). There is no webMUSHRA dependency.

---

## 5. Quality risks and mitigations

| Risk: how it could still sound cheap or synthetic | Mitigation |
|---|---|
| All metrics pass yet listeners reject it ("Goodhart") | L3 is a hard milestone gate; metrics are necessary, not sufficient |
| η tables wrong, so materials read wrong though decay "matches" | T3 against measured η(f) (RealImpact); confusion matrix in L3 |
| Thresholds set by guess are too loose or too tight | Every [ASSUMPTION] is recalibrated with set K; thresholds versioned |
| Detector false alarms train agents to widen masks | Masks only from the event log, ≤ 1280 samples; a mask-coverage metric is reported |
| Defects hidden in noise textures (rain, gravel, fire) | L1 ramps and fades, Z2 null test, counter-based RNG |
| Meter bugs (cf. `math-dsp`) | Own code, analytic vectors, cross-check vs `ebur128` in dev tests only |
| Repetition at scene level (same three sounds in a loop) | R1 per object and per class; 60 s scenes in L3 |
| Dry close-up renders judged "clinical" | Always rate dry and in-room versions; V1/V2 |
| Loudness inconsistent across classes | Pa-calibrated stems; L1/L2; class-level M_max report |
| Limiter pumping masks problems | Log gain reduction; flag > 3 dB GR for > 1 % of time [ASSUMPTION] |
| Non-determinism makes regressions unreproducible | X1, fixed reduction order, seeded RNG |
| AV lag at runtime | X2 offline plus clips (set A); runtime budget per report 09 |
| Listeners few or untrained | Post-screening, expert subset, repeated sessions |
| Absolute SPL wrong (all too loud or too soft) | RealImpact level comparison (report 08 T15) |

## 6. Tests

Each test names its analytic vector.

- **T-QA-1 True peak.**
  - fs/4 sine at 45° reads 0 ± 0.01 dB on the reference meter and −3.01 dB sample peak.
  - Band-limited pulses at 64 offsets read within 0.01 dB (reference meter) and 0.2 dB (4× meter).
  - Reproduce §3.2 exactly.
- **T-QA-2 Loudness.**
  - 1 kHz mono at 0 dBFS reads −3.01 ± 0.05 LKFS.
  - Stereo at −23 dBFS reads −23.0 ± 0.1 LUFS.
  - M_max is padding-invariant to 0.01 LU.
- **T-QA-3 Clicks.** Reproduce the §3.4 matrix with
  - 0 masked false alarms on sines, noise and impacts;
  - ≥ 99 % detection on tonal and impact classes.
- **T-QA-4 Zipper.** The block-stepped 1 kHz case fails Z1 (−41.7 dB) and the per-sample ramp passes.
- **T-QA-5 Null.** Stepped gain on noise fails Z2 (−35.1 dB at block 128); linear ramps pass.
- **T-QA-6 Decay.** Three-mode octave renders at η 0.001–0.1 meet T2 with noise at −60 dB. The
  uncompensated estimator must fail, proving that compensation is active.
- **T-QA-7 η estimator.** Median over 8 partials within ±3.5 % (Rayleigh steel- and wood-like).
- **T-QA-8 Hertz.** τ within 0.1 % of 2.87(m²/(R·E*²·v))^0.2 and impulse = 2mv, for §3.6.
- **T-QA-9 Spectral.**
  - Single-periodogram flatness of white noise is 0.56 ± 0.02.
  - Harmonic fraction is 1.00 for the tone and ≤ 0.2 for the beam.
  - The centroid ratio is ≤ 0.4 for Rayleigh steel and 1.00 ± 0.01 for uniform damping.
- **T-QA-10 Repetition.**
  - Identical input gives D = 0.
  - Gain jitter gives D_shape = 0.
  - Pitch jitter fails R1; strike-point variation passes.
- **T-QA-11 Aliasing.** Naive saw fails A1 (−13.8 dB); additive passes (−90 dB).
- **T-QA-12 Rooms.** Analytic shoebox fixtures reproduce §3.11 to 0.01 s. V1 compares engine IRs
  against them.
- **T-QA-13 Energy.** Random material tables satisfy E1. A 1000-path random graph satisfies E2. A
  swapped-endpoint scene satisfies E3.
- **T-QA-14 Determinism.** Two runs at 1, 2 and 4 threads produce an identical hash.
- **T-QA-15 Air.** The ISO 9613-1 implementation reproduces the standard's printed table (report 09
  T10). The pyroomacoustics discrepancy must be explained before release.
- **T-QA-16 Listening.** §4.4, every milestone; results committed as JSONL.

## 7. References

- ITU-R BS.1770 (loudness and true peak): https://www.itu.int/rec/R-REC-BS.1770 [SNIPPET; coefficients
  READ via crates below]
- `ebur128-stream` 0.2.0, `ebur128` 0.1.10 and `math-dsp` 0.5.20 crate sources: https://crates.io
  [READ]
- EBU R128 (Wikipedia): https://en.wikipedia.org/wiki/EBU_R_128 [READ]
- LUFS (Wikipedia): https://en.wikipedia.org/wiki/LUFS [READ]
- EBU Tech 3341: https://tech.ebu.ch/publications/tech3341 [RECALLED]
- MUSHRA / ITU-R BS.1534 (Wikipedia): https://en.wikipedia.org/wiki/MUSHRA [READ]
- ABX test (Wikipedia): https://en.wikipedia.org/wiki/ABX_test [READ]
- Audio-to-video synchronization (Wikipedia; BT.1359, EBU R37, ATSC IS-191):
  https://en.wikipedia.org/wiki/Audio-to-video_synchronization [READ]
- Pre-echo (Wikipedia): https://en.wikipedia.org/wiki/Pre-echo [READ]
- Young's modulus (Wikipedia): https://en.wikipedia.org/wiki/Young%27s_modulus [READ]
- Steel (Wikipedia): https://en.wikipedia.org/wiki/Steel [READ]
- Aluminium (Wikipedia): https://en.wikipedia.org/wiki/Aluminium [READ]
- Soda–lime glass (Wikipedia): https://en.wikipedia.org/wiki/Soda%E2%80%93lime_glass [READ]
- Granite (Wikipedia): https://en.wikipedia.org/wiki/Granite [READ]
- Wood (Wikipedia): https://en.wikipedia.org/wiki/Wood [READ]
- Damping (Wikipedia): https://en.wikipedia.org/wiki/Damping [READ]
- Q factor (Wikipedia): https://en.wikipedia.org/wiki/Q_factor [READ]
- Contact mechanics (Wikipedia): https://en.wikipedia.org/wiki/Contact_mechanics [READ]
- Reverberation (Wikipedia): https://en.wikipedia.org/wiki/Reverberation [READ]
- USDA Wood Handbook, ch. 4: https://www.fpl.fs.fed.us/documnts/fplgtr/fplgtr113/ch04.pdf [SNIPPET]
- NeuralSound `femModel.py`:
  https://raw.githubusercontent.com/hellojxt/NeuralSound/master/src/classic/fem/femModel.py [READ]
- pyroomacoustics materials and air table: https://github.com/LCAV/pyroomacoustics [READ]
- webMUSHRA licence: https://github.com/audiolabs/webMUSHRA [READ]
- Liu et al., AudioLDM: https://arxiv.org/abs/2301.12503 [READ]
- Kreuk et al., AudioGen: https://arxiv.org/abs/2209.15352 [READ]
- Evans et al., Long-form music generation with latent diffusion: https://arxiv.org/abs/2404.10301
  [READ]
- Pons et al., Upsampling artifacts in neural audio synthesis: https://arxiv.org/abs/2010.14356 [READ]
- Lee et al., BigVGAN: https://arxiv.org/abs/2206.04658 [READ]
- Kilgour et al., Fréchet Audio Distance: https://arxiv.org/abs/1812.08466 [READ]
- Choi et al., Foley sound synthesis at DCASE 2023: https://arxiv.org/abs/2304.12521 [READ]
- Gui et al., Adapting FAD for generative music evaluation: https://arxiv.org/abs/2311.01616 [READ]
- Su et al., Physics-driven diffusion for impact sounds: https://arxiv.org/abs/2303.16897 [READ
  abstract]
- Clarke et al., RealImpact: https://arxiv.org/abs/2306.09944 [READ]
- Gao et al., ObjectFolder 2.0: https://arxiv.org/abs/2204.02389 [READ]
- Jin et al., DiffSound: https://arxiv.org/abs/2409.13486 [READ]
- Cho, Kim and Chung, ImpactMat: https://arxiv.org/abs/2610.07061 [READ abstract]
- Bézat et al., Perceptual analyses of action-related impact sounds: https://arxiv.org/abs/1003.4908
  [READ abstract]
- Klatzky, Pai and Krotkov 2000, "Perception of material from contact sounds", Presence 9(4):
  https://doi.org/10.1162/105474600566736 [SNIPPET; DOI RECALLED]
- ISO 3382-1/-2 (room acoustic parameters): https://www.iso.org/standard/40979.html [RECALLED]
- Schroeder 1965, "New method of measuring reverberation time", JASA 37: https://doi.org/10.1121/1.1909343
  [RECALLED]
- Lundeby et al. 1995, "Uncertainties of measurements in room acoustics", Acustica 81 [RECALLED]
- ISO 9613-1 and 9613-2: https://www.iso.org/standard/17426.html, https://www.iso.org/standard/20649.html
  [RECALLED]
- Delany and Bazley 1970, Applied Acoustics 3: https://doi.org/10.1016/0003-682X(70)90031-9 [RECALLED]
- Miki 1990, J. Acoust. Soc. Jpn (E) 11: https://doi.org/10.1250/ast.11.19 [RECALLED]
- Nord2000 ground classes: https://www.delta.dk [RECALLED]
- Godsill and Rayner, *Digital Audio Restoration* (AR click detection), Springer 1998:
  https://doi.org/10.1007/978-1-4471-1561-8 [RECALLED]
- Report 08 (synthesis): `docs/research/08-audio-synthesis.md` [READ]
- Report 09 (propagation): `docs/research/09-audio-propagation.md` [READ]
