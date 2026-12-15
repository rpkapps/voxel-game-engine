# 08: Physically based sound-source synthesis

Phase-1 research report, audio synthesis domain. Date: 2026-12-15.

Scope: how the simulation produces sound sources. That covers impacts, contact, rolling and scraping,
fracture, debris and granular flows, water, rain, fire, wind, footsteps and explosions, plus the
modal data pipeline, CPU budgets and level of detail (LOD). Propagation, spatialisation and the
audio runtime are in `docs/research/09-audio-propagation.md`. Here they appear only as the consumer
of a mono source signal plus directivity.

**Evidence legend** (same as reports 01, 02 and 09):

- **[READ]**: I read the source in this session (the full text, or the part cited).
- **[SNIPPET]**: I saw only an abstract, a search snippet or another paper's summary of it.
- **[RECALLED]**: from memory and not verified here. Check it before it drives a decision.
- **[MEASURED]**: produced by the throwaway prototype in §3.1 on this machine.
- **[DERIVED]**: an analytic derivation, shown here and checked numerically.
- **[ESTIMATE]**: arithmetic from stated assumptions, with the derivation shown.

Owner rule 9 applies throughout: *an agent cannot listen*. Nothing in this report claims that any
render "sounds good". Every quality statement below is an objective measurement. The renders need
a human listening pass (§6, T16) before any design here is accepted.

---

## 1. Summary and recommendation

**Recommendation: a "modal-plus" hybrid that is driven entirely by simulation.** It has six parts.

1. **Modal banks from voxel finite elements (FEM).** Each shape class and material gets a bank
   computed asynchronously. The element is hex8 with incompatible modes; one element per voxel works
   even for plates one voxel thick. The eigensolver is shift-invert Lanczos or LOBPCG.
2. **Radiation per mode.** A boundary element method (BEM) gives each mode a *signed complex* far-field
   transfer and a radiation damping term.
3. **Contact excitation.** Hertz contact sets the duration and spectrum. When the struck body is light
   or compliant, the contact is two-way coupled to it.
4. **Band-limiting.** Forces are generated at 16× oversampling and decimated with a FIR filter.
5. **Acceleration noise** from rigid bodies: a dipole, filtered by the exact rigid-sphere response.
6. **Statistical continuum** of energy-matched noise above the highest solved mode.

Debris and granular flows drive the *receiving surface's* shared bank from simulated events. This
works because compact rubble has no audible modes. On the 2.5 cm grid of report 03 that means
chunks up to 2 voxels (5 cm) across, for stone, concrete, metal and glass: in granite, free cubes
under 6.2 cm have their first mode above 20 kHz. It does not hold for soft materials (polycarbonate:
under 2.0 cm) or for thin or elongated chunks. Water uses Minnaert bubbles. Fire, wind and explosions
use simulation-parameterised physical models: heat-release monopole, Strouhal tones, and the
Friedlander waveform with ground coupling. No AI audio is used at runtime or in the assets.

Main measured results [MEASURED, §3]:

- **Voxel elements.**
  - A steel beam one element thick: incompatible-mode hex8 is **1.6 %** from the converged first
    bending frequency. Fully integrated hex8 is **+25 %** off.
  - The first mode of a free cube converges to f₁·L/c_s ≈ 0.455, independent of Poisson's ratio ν.
- **Radiation.** Using the naive surface-monopole sum instead of the BEM under-predicts radiated
  power by **2.5–27 dB** for thin bodies.
- **Contact.**
  - Two-way coupling is required. Decoupled Hertz put **110 %** of the impact energy into an oak
    plank. The coupled solve closes the energy balance to a **1.1 %** residual.
  - The Hertz force spectrum is a universal function of f·τ: the spread across materials and speeds
    is ≤0.016 dB for f·τ ≤ 1.
- **Band-limiting and clicks.**
  - Naive 48 kHz force sampling has spectral errors of **−5 to −29 dB**. The 16× + FIR path achieves
    **−77 to −100 dB**.
  - Hertz-driven renders start at −111 to −133 dB relative to peak; a raw impulse starts at −17.7 dB.
- **Acceleration noise.** The compact-dipole formula over-predicted a 1 cm stone's click by
  **5.4–7.8 dB** peak. It was found and fixed in this session with the exact sphere filter (§3.6).
- **CPU.** A register-resident f32 resonator kernel costs **0.08–0.27 ns per mode-sample** on this
  4-core Xeon, from AVX-512 down to SSE2. That is 77k–260k modes per core in real time.
  - Flush-to-zero/denormals-are-zero (FTZ/DAZ) is mandatory: without it, decayed modes cost
    50–123 ns.

**Not established.**

- Perceptual quality: there has been no listening test.
- Absolute SPL calibration (needs comparison with recordings, T15).
- Accuracy of higher modes against mesh density.
- A Rust FEM/BEM. The prototype uses numpy, with dense solvers.
- Performance on low-end CPUs.
- The water, fire, wind and explosion models. They were not prototyped.

**Rendered WAVs.**

- Calibrated originals (48 kHz mono float32, 1.0 = 20 Pa at 1 m):
  `/tmp/claude-0/s/285910156668/scratchpad/proto-audio-synth/wav/`
- Peak-normalised listening copies (−3 dBTP): its `listen_peaknorm_-3dBTP/` subfolder.
- The workflow, not this report's author, committed those listening copies to
  `docs/audio/prototype-08-modal/` (commit 303303e; SHA-1 hashes match).
- **That folder's README gives three object sizes wrongly.** It quotes voxel counts as centimetres.
  The real sizes are:

  | Object | Actual size |
  |---|---|
  | Granite block | 24×12×12 cm |
  | Oak plank | 80×10×2 cm |
  | Granite slab | 60×60×6 cm |

  The README's owner should correct it.

## 2. Survey

### 2.1 Modal synthesis core

- **van den Doel, Kry, Pai 2001, FoleyAutomatic.** Modal resonators driven by contact models: impact,
  rolling, and scraping using a surface-profile signal. This defined the interactive modal approach.
  - Links: https://doi.org/10.1145/383259.383322 and
    https://www.cs.mcgill.ca/~kry/pubs/foleyautomatic/foleyautomatic.pdf
  - Evidence: [SNIPPET] (PDF host blocked). The model details below are [RECALLED].
- **O'Brien, Shen, Gatchalian 2002**, SCA'02, pp. 175–181. Modes are precomputed by FEM; audio is
  then synthesised from rigid-body simulation forces. The survey lists the venue as SIGGRAPH; the
  eScholarship record says SCA.
  - Link: https://escholarship.org/uc/item/41k3f19n. Evidence: [SNIPPET].
- **Raghuvanshi & Lin 2006**, I3D. Interactive modal synthesis with mode pruning, reported at
  "hundreds of sounding objects at over 100 FPS".
  - Link: https://gamma.cs.unc.edu/symphony/. Evidence: [SNIPPET].
- **Klatzky, Pai, Krotkov 2000**, Presence 9(4):399–410. A shape-invariant decay parameter (loss
  factor) is "a powerful determinant of perceived material". So **damping data matter more than
  exact frequencies**.
  - Link: https://www.cs.ubc.ca/labs/lci/papers/docs2000/pai-KlaPai00.pdf. Evidence: [SNIPPET].
- **Bonneel et al. 2008**, "Fast modal sounds with scalable frequency-domain synthesis". A 5–8×
  speed-up figure appeared in a snippet [SNIPPET].
  - Bibliography [READ] in the survey (ref [22]): https://arxiv.org/abs/2011.05538
- **Sterling & Lin 2016**, generalized proportional damping: frequency-dependent damping beyond the
  Rayleigh model.
  - Link: https://gamma.cs.unc.edu/gpdsynth/data/gpdsynth.pdf. Evidence: [SNIPPET].
- **Liu & Manocha, "Sound Synthesis, Propagation, and Rendering: A Survey".**
  - Link: https://arxiv.org/abs/2011.05538. Evidence: [READ].
  - Used here for bibliography and summaries of papers whose hosts were blocked.

### 2.2 Acoustic transfer and radiation

- **James, Barbič, Pai 2006, Precomputed Acoustic Transfer (PAT)**, TOG 25(3):987–995. Per-mode
  equivalent sources give the far-field transfer.
  - Links: https://doi.org/10.1145/1141911.1141983 and
    https://www.graphics.cornell.edu/pubs/2006/JBP06.pdf. Evidence: [SNIPPET].
- **Wang & James 2019, KleinPAT.** Conflates modes for time-domain transfer precomputation. The
  survey states it is "2000x faster than the BEM-based approach" [READ in survey, ref 254].
- **Li, Fei, Zheng 2015**, "Interactive acoustic transfer approximation for modal sound", TOG 35(1).
  - Evidence: [READ] bibliography in the survey; content [SNIPPET].
- **Langlois, An, Jin, James 2014, "Eigenmode compression for modal sound models".** Compresses
  mode-shape storage; the survey says "compression ratios in the hundreds" [READ in survey].
  - Link: https://doi.org/10.1145/2601097.2601177
- **Jin, Li, Wang, Manocha 2022, NeuralSound.**
  - Link: https://arxiv.org/abs/2108.07425. Evidence: [READ].
  - This is a learned method and is not usable at runtime under rule 9. Its *non-neural* baselines
    are useful data: for the first 20 modes, Lanczos on CPU takes **15.32 s** and LOBPCG on GPU
    **2.71 s**. Its classic solver uses a 32³ hex grid (`femModel.py`: `res = 32`,
    `length = 0.15` m).
  - Code (pinned): https://raw.githubusercontent.com/hellojxt/NeuralSound/b18e81b1e3dba7e963b09a7d9a45b584707d805f/src/classic/fem/femModel.py
    Evidence: [READ].

### 2.3 Contact, acceleration noise, fracture

- **Zheng & James 2011, "Toward high-quality modal contact sound".** Frictional multibody contact
  that resolves modal vibration *during* contact: chattering and micro-collisions.
  - Links: https://doi.org/10.1145/2010324.1964933 and https://www.cs.cornell.edu/projects/Sound/mc/
  - Evidence: [SNIPPET]. This motivates the coupled contact in §3.5.
- **Chadwick, Zheng, James 2012, "Precomputed acceleration noise for improved rigid-body sound".**
  The rigid-body "click" from short acceleration pulses [SNIPPET; survey summary READ].
  - Links: https://doi.org/10.1145/2185520.2185599 and
    https://research.cs.cornell.edu/Sound/impact/PrecomputedAccelerationNoise2012.pdf (host blocked).
  - **Chadwick, Zheng, James 2012 (SCA), "Faster acceleration noise ... precomputed soundbanks"**:
    https://diglib.eg.org/handle/10.2312/SCA.SCA12.265-274 [SNIPPET].
- **Zheng & James 2010, "Rigid-body fracture sound with precomputed soundbanks".** Uses ellipsoid
  sound proxies for debris [READ in survey summary].
  - Links: https://doi.org/10.1145/1778765.1778806 and https://www.cs.cornell.edu/projects/FractureSound/
- **He & Wettlaufer 2013, "Hertz beyond expectations".** Hertz theory predicts collision time and
  maximum contact area accurately "even when 40% of the kinetic energy" is dissipated.
  - Link: https://arxiv.org/abs/1306.4952. Evidence: [READ].
  - Justification for an elastic-Hertz duration plus a separate restitution coefficient.

### 2.4 Continuous contact

- **Ren, Yeh, Lin 2010**, "Synthesizing contact sounds between textured models". Uses multi-level
  surface texture as the excitation.
  - Evidence: [READ] bibliography in the survey, ref [178]; content [SNIPPET].
- **Conan et al. 2014**, CMJ 38(4):24–37, "An intuitive synthesizer of continuous-interaction sounds:
  rubbing, scratching and rolling".
  - Link: https://hal.archives-ouvertes.fr/hal-01050522. Evidence: [SNIPPET].

### 2.5 Granular, footsteps, game practice

- **Cook 1997, PhISEM**, CMJ 21(3):38–49. Stochastic particle collisions driving shared resonances.
  Bibliography [READ] in the survey, ref [45]; content [RECALLED].
- **Cook 2002**, "Modeling Bill's gait", AES 22nd Conference. Bibliography [READ], survey ref [47];
  content [RECALLED].
- **Lloyd, Raghuvanshi, Govindaraju 2011**, I3D. Modal model plus a residual fitted to recordings,
  shipped in *Crackdown 2*.
  - Link: https://doi.org/10.1145/1944745.1944755. Evidence: [SNIPPET].
- **Tsingos, Gallo, Drettakis 2004.** Perceptual masking-based culling and clustering of hundreds of
  sources.
  - Link: https://doi.org/10.1145/1015706.1015710. Evidence: [SNIPPET].
  - **Moeck et al. 2007**, progressive perceptual rendering: survey ref [138], [READ] bibliography.

### 2.6 Water

- **Minnaert resonance**: f = (1/2πa)·√(3γp_A/ρ). At 1 atm in water, f·a ≈ **3.26 m/s**.
  - Link: https://en.wikipedia.org/wiki/Minnaert_resonance. Evidence: [READ].
- **Zheng & James 2009, Harmonic Fluids.** Particle bubbles plus fast transfer solves.
  - Link: https://www.cs.cornell.edu/projects/HarmonicFluids/. Evidence: [SNIPPET].
- **Moss et al. 2010, "Sounding liquids".** Couples bubble resonance with shallow-water and SPH solvers.
  - Link: https://doi.org/10.1145/1805964.1805965. Evidence: [SNIPPET; survey summary READ].
- **Langlois, Zheng, James 2016.** Bubbles from two-phase fluids, with a power-law micro-bubble
  population model.
  - Link: https://doi.org/10.1145/2897824.2925904. Evidence: [SNIPPET].
- **Pumphrey, Crum, Bjørnø 1989**, JASA 85(4):1518–1526. Drop impacts produce sound "first when the
  drop strikes the surface and, second, when a bubble is created" (for some impacts only).
  - Link: https://doi.org/10.1121/1.397353. Evidence: [SNIPPET].

### 2.7 Fire, wind, explosions

- **Chadwick & James 2011, "Animating fire with sound".**
  - Low frequencies come from the combustion simulation. High frequencies come from power-law
    bandwidth extension plus optional texture synthesis from recordings.
  - Links: https://doi.org/10.1145/2010324.1964979 and https://www.cs.cornell.edu/projects/Sound/fire/
  - Evidence: [SNIPPET; survey summary READ].
- **Dobashi et al. 2003** (aeolian and cavity tones from CFD sound textures; TOG 22(3)) and
  **Dobashi et al. 2004** (vortex sound of flames; CGF 23(3)).
  - Evidence: [READ in survey, refs 55–56].
- **Aeolian tone** f = St·V/D with St ≈ 0.2.
  - Links: https://en.wikipedia.org/wiki/Aeolian_sound and https://en.wikipedia.org/wiki/Strouhal_number
  - Evidence: [READ].
- **Friedlander waveform** P(t) = P_s·e^(−t/t*)·(1 − t/t*).
  - Link: https://en.wikipedia.org/wiki/Blast_wave. Evidence: [READ].

### 2.8 Datasets and differentiable methods (offline validation only)

- **RealImpact** (impact sound fields recorded for real objects).
  Link: https://arxiv.org/abs/2306.09944. Evidence: [SNIPPET].
- **DiffSound** (differentiable modal rendering for inverse tasks).
  Link: https://arxiv.org/abs/2409.13486. Evidence: [SNIPPET]. Whether it contains learned components
  was not verified. Use it for offline parameter fitting only.
- **ObjectFolder 1/2.** Links: https://arxiv.org/abs/2109.07991 and https://arxiv.org/abs/2204.02389
  Evidence: [READ, partially]. These do modal analysis in Abaqus on dataset objects.

## 3. Quantitative analysis

### 3.1 Prototype and machine

- **Code.** Everything is in `/tmp/claude-0/s/285910156668/scratchpad/proto-audio-synth/`.
  - `py/`: numpy FEM, Laplace BEM, audits and analysis.
  - `rs/`: Rust with no dependencies; release profile with fat LTO and codegen-units = 1.
- **Machine.** Cloud VM with 4 vCPUs, Intel Xeon @ 2.30 GHz (AVX-512), 15 GB RAM. Background load
  average was 0.3–1.2. CPU numbers are valid only for *relative* comparisons on this machine
  (AGENTS.md §3).
- **Reproduce:**
  - `cd py && python3 test_beam.py && python3 cube_modes.py && python3 pipeline.py && python3 slab_gains.py`
  - `python3 laplace_bem.py`
  - `python3 energy_audit.py && python3 alias_test.py`
  - `cd ../rs && cargo build --release && ./target/release/proto_audio_synth render`, then `bench ftz`
    and `precision`
  - `cd ../py && python3 analyze.py ../wav ../out` writes `wav/analysis.json`.

### 3.2 Voxel FEM accuracy [MEASURED]

Free-free steel beam, L/b = 10. The Euler–Bernoulli (EB) first bending mode is 2594.2 Hz; the rod
(longitudinal) mode is 12618.9 Hz.

| Elements across | Full integration f₁ (Hz) | Incompatible modes f₁ (Hz) | IM vs converged ≈2511 Hz |
|---|---|---|---|
| 1 | 3143.0 | 2550.7 | +1.6 % |
| 2 | 2682.5 | 2521.8 | +0.4 % |
| 3 | 2586.8 | 2514.0 | +0.1 % |
| 4 | 2552.3 | 2511.1 | 0 |

- The converged value is 3.2 % below EB, as expected from shear and rotary inertia. Full integration
  shear-locks (+25 % at one element). The incompatible-mode (Wilson–Taylor) hex8 does not.
- The longitudinal mode is within 0.5 %.
- **Free cube.** f₁·L/c_s = 0.4807, 0.4664 and 0.4613 at n = 4, 6 and 8 elements per side. This is
  identical for ν = 0.19–0.29 to 4 digits. Richardson extrapolation gives ≈0.455.
- Hence the edge length below which a compact cube has no mode under 20 kHz is L = 0.455·c_s/20 kHz:

  | Material | Edge length L |
  |---|---|
  | Granite | 6.2 cm |
  | Concrete | 5.2 cm |
  | Steel | 7.1 cm |
  | Glass | 7.8 cm |

- Report 03 proposes 2.5 cm voxels. On that grid, compact rubble up to 2 voxels across is silent
  modally: granite 2×2×2 voxels gives f₁ ≈ 24.8 kHz [ESTIMATE]. Its sound is acceleration noise
  plus the surface it hits.
- Higher-mode accuracy against mesh density is **not measured** (T2).

### 3.3 Object models [MEASURED]

The models use loss factors η from §4.3. Damping is d = π·f·η + d_rad.

| Object (voxels × h) | Material | DOFs | Modes < 20 kHz | f_min (Hz) | Check | T60(f_min) | max d_rad/d_mat |
|---|---|---|---|---|---|---|---|
| block 12×6×6 × 2 cm = 24×12×12 cm | granite | 1911 | 36 | 5280.6 | – | 0.083 s | 0.013 |
| slab 20×20×2 × 3 cm = 60×60×6 cm | granite | 3969 | 189 | 451.8 | plate estimate ≈459 | 0.96 s | 0.195 |
| plank 40×5×1 × 2 cm = 80×10×2 cm | oak, orthotropic | 1476 | 120 (top 11.49 kHz) | 122.6 | EB 122.9 | 1.79 s | 0.295 |
| bar 40×2×2 × 1 cm = 40×2×2 cm | steel | 1107 | 24 | 643.8 | EB 648.4 | 11.4 s | 0.473 |
| pane 30×20×1 × 1 cm = 30×20×1 cm | soda-lime glass | 3906 | 64 | 583.8 | – | 2.5 s | 1.004 |

- For the pane, radiation damping reaches the material damping. Omitting d_rad would double some
  pane T60s.
- Eigen-solve times were 0.3–50 s, using numpy dense Cholesky with subspace iteration. They say
  nothing about a sparse Rust solver: **not measured**.

### 3.4 Radiation [MEASURED]

- **Method.** Laplace (incompressible near-field) collocation BEM for the exterior surface potential,
  then a Kirchhoff far-field integral. Radiation efficiency is capped at σ ≤ 1 at high ka. Output is
  per-mode complex pressure on 128 directions.
- **Validation (rigid translation added-mass ratio D/V):**
  - Voxel spheres: 1.609, 1.578 and 1.561 at R = 5, 7 and 9 voxels. The exact value is 1.5;
    staircase error is 4 % at R = 9.
  - Thin disks: 763.7 vs (8/3)a³ + V = 688 at a = 6, and 2413.6 vs 2200 at a = 9.
  - The naive model (D = V) is 6.8× and 9.4× low (16.7 dB and 19.5 dB) on the disks.
- **Naive vs BEM radiated power, first six modes:**

  | Object | Naive under-prediction |
  |---|---|
  | block | 1.2–3.9 dB |
  | slab | 1.8–11.6 dB |
  | plank | 2.5–23.8 dB |
  | bar | 6.2–7.3 dB |
  | pane | 15.3–26.6 dB |

- First-mode radiation efficiency σ ranges from 3·10⁻⁶ (plank) to 0.48 (block).
- **Signed transfer is required.** The steel bar has a degenerate pair at 14,125.72 Hz with strike
  gains ±0.841 and damping 14.64 vs 14.89 s⁻¹.
  - With magnitude-only transfer, the two modes cancel at t = ln(1.091)/0.252 = 0.35 s. The measured
    T60 error was −24 %.
  - Signed complex transfer plus a per-mode output phase in the resonator fixed it.
- **Directivity matters.**
  - At the fixed listener direction (0.35, 0.5, 0.79), directional ÷ omni radiated energy is
    **2.08** (plank), **2.33** (bar) and **2.46** (pane): face-normal dipole lobes.
  - For the block it is **0.04 (−14 dB)**: the listener sits in a near-null for its dominant modes.
  - Radiated energy in the v2 WAVs, converted to an omni equivalent as 4π·∫p²dt/(ρc), agrees with
    the per-mode prediction:
    - Pane: +5 %.
    - Plank: +16 %, from the continuum, the click and close-mode interference; not decomposed.
    - Bar: +36 %. It has 16 modes in degenerate clusters. Summing each cluster coherently predicts
      a ratio of exactly 1.358.

### 3.5 Contact [MEASURED, DERIVED]

**Hertz duration.**

- Formula: τ = 2.868·(m*²/(R·E*²·v))^(1/5), with m* the effective mass, R the effective radius and
  E* the effective modulus. The coefficient 2.868 = 2.943·(15/16)^(2/5).
- For a 1 cm granite sphere on granite at 2 m/s, RK4 gives 70.56 µs against 70.45 µs from the formula.
- Sensitivities: τ ∝ v^(−1/5) and τ ∝ R^(−1/5).
  - A 10× error in the contact-radius guess changes τ by only 1.58×. Voxel corners have no
    curvature, so R must be modelled (§4.4); this weak sensitivity makes that safe.

**Universal spectrum [MEASURED].**

- Across 4 pulses (τ = 39–279 µs, three material pairs):
  - J = 2.00000·m·v (elastic impulse).
  - F_max·τ/J = 1.840.
  - |F̂(f)|/J = Φ(f·τ) with a spread of ≤0.016 dB for f·τ ≤ 1, and ≤0.062 dB for f·τ ≤ 1.5.
- Points on Φ:

  | Φ | f·τ |
  |---|---|
  | −1 dB | 0.40 |
  | −3 dB | 0.67 |
  | −6 dB | 0.93 |
  | −10 dB | 1.17 |
  | −20 dB | 1.52 |
  | −40 dB | 1.77 |
  | first null (−66 dB) | 1.80 |

- A raw impulse therefore over-drives every mode above f ≈ 0.4/τ. Examples:
  - **+16.3 dB at 20 kHz** for the granite stone at 2 m/s.
  - **+54 dB at 10 kHz** for a stone on oak (τ = 279 µs).
- So "pings" from impulses are too bright and identical at every speed. With Hertz, brightness
  follows speed: onset spectral centroid is 6.5 / 7.7 / 8.5 kHz at 0.5 / 2 / 6 m/s (files 02–04).
- A raw impulse also starts with a step. Its first sample is −17.7 dB relative to peak, against
  −111 to −133 dB with Hertz pulses.

**Coupled vs decoupled.** The decoupled audit is in `out/energy_audit.json`; the coupled solve is in
the Rust render log.

| Case | τ (µs) | Decoupled E_vib/KE | Coupled E_vib/KE | Coupled balance residual |
|---|---|---|---|---|
| block, v = 2 | 70.6 | 0.76 % | 0.74 % | 9.9·10⁻⁵ |
| bar, v = 1.5 | 39 | 12.7 % | 12.0 % | 3.2·10⁻⁵ |
| pane, v = 1 | 55 | 32.5 % | 27.9 % | 6.1·10⁻⁴ |
| oak plank, v = 3 | 279 → 319 | **110 %** (impossible) | 59.5 % | 1.1·10⁻² |

- In the coupled plank case, 32 % of KE rebounds and 7.8 % becomes rigid motion.
- Coupling lengthened τ by 14 %, cut F_max from 1462 to 1040 N, and lowered the peak by 4.1 dB.
- **Rule:** use the coupled solve whenever the decoupled prediction of E_vib/KE exceeds 2 %.
  Decoupled over-estimates are +6 % for the bar, +16 % for the pane and +85 % for the plank.

### 3.6 Acceleration noise: an error found and fixed [DERIVED, MEASURED]

**The compact formula.**

- A compact rigid body radiates p = κ·ρ₀·V·ȧ·cosθ/(4π·r·c), where ȧ is the time derivative of
  acceleration (jerk). For a sphere κ = 1.5 (displaced plus added mass), giving ρ₀·a³·ȧ/(2rc).
- I first rendered with this formula. Its condition ka ≪ 1 fails for a 1 cm stone at 10 kHz, where
  ka = 1.83.

**The exact sphere.**

- Derivation, with the e^(−iωt) convention: the oscillating rigid sphere has
  p = A·h₁(kr)·cosθ and A = iρcU/h₁′(ka).
- The far-field ratio to the compact result is H(x) = 2/(2 − 2ix − x²), with x = ka.
  - So |H|² = 4/(x⁴ + 4).
  - The implied radiation resistance is (4π/3)·a²·ρc·x⁴/(x⁴ + 4). This matches the textbook form
    as I recall it [RECALLED]; the derivation itself is [DERIVED].
- In the Laplace domain, H(s) = 2/(2 + 2sT + s²T²) with T = a/c. This is a **2nd-order Butterworth
  low-pass at f_c = √2·c/(2πa)**:

  | Sphere radius | f_c |
  |---|---|
  | 1 cm | 7.7 kHz |
  | 6 mm | 12.9 kHz |
  | 4 mm | 19.3 kHz |

- I implemented H as a prewarped bilinear biquad at 768 kHz (`sphere_dipole_filter_os`). It matches
  the analytic |H| within 0.04 dB from 1 to 20 kHz for a = 4–10 mm.
- At high ka, H tends to the piston-like ρ·c·a·v/r. One equivalent-sphere model is therefore
  well-behaved for small and large bodies.

**Effect.** Version 1 renders (compact formula) are kept in `wav_v1_compact_dipole/`.

| File | Peak v1 | Peak v2 | Onset centroid v1 | Onset centroid v2 | Energy > 10 kHz v1 | v2 |
|---|---|---|---|---|---|---|
| 03 granite v = 2 | 3.89 Pa | 2.09 Pa (−5.4 dB) | 11.1 kHz | 7.7 kHz | 58 % | 25 % |
| 04 granite v = 6 | 15.6 Pa | 6.33 Pa (−7.8 dB) | 12.7 kHz | 8.5 kHz | 71 % | 32 % |
| 09 gravel | 8.61 Pa | 4.93 Pa (−4.8 dB) | 7.6 kHz | 4.8 kHz | 38 % | 19 % |

**Why the struck body's own rigid-body term is omitted.**

- For equal densities, the two bodies' dipole moments are equal and opposite (V·a = F/ρ). They cancel
  where *both* bodies are compact.
- For the 9.3 kg block, the rigid velocity step is J/M = 4.8 mm/s. Its radiation above 1 kHz is at
  most ≈1.3·10⁻⁸ J [ESTIMATE: ρcA·2∫|J/(Mω)|²df over 1–20 kHz].
  - File 03 radiates 6.2·10⁻⁶ J (omni-equivalent), almost all of it striker click, so this term is
    ≈ −27 dB.
  - In that file the click carries ≈4.2× the omni modal energy (1.45·10⁻⁶ J). The modal null at
    the listener direction makes the difference larger still.
- For the plank it is ≈ −25 dB [ESTIMATE].
- Pebble–pebble contacts, where both bodies are compact, are rendered as a pair of opposite dipoles.
  The second dipole is delayed by the projected separation, (r₁ + r₂)·cosψ/c.

### 3.7 Band-limiting [MEASURED]

- **Filter.** 16× oversampling (768 kHz) with a Kaiser windowed-sinc FIR: 1025 taps, f_c = 21 kHz,
  β = 10. Linear phase, causal, 32-sample (0.67 ms) latency.
- **Response:**

  | Frequency | Gain |
  |---|---|
  | 19 kHz | −0.01 dB |
  | 20 kHz | −0.82 dB |
  | 21 kHz | −6.02 dB |
  | 22 kHz | −20.9 dB |
  | 23 kHz | −56.5 dB |
  | ≥24 kHz | ≤ −101.3 dB |

  Passband ripple is 5·10⁻⁵ dB.
- **Alias test** (`py/alias_test.py`). Worst error over 0–20 kHz relative to max|F̂|, across 8
  sub-sample onset offsets:

  | Pulse | Point-sampled at 48 kHz | Box-integrated | 16× + FIR |
  |---|---|---|---|
  | r 4 mm, R_eff 0.6 mm, 4.43 m/s, τ 35.2 µs | −7.7 dB | −7.7 dB | **−77.5 dB** |
  | r 4 mm, 2 m/s, τ 28.2 µs | −5.1 dB | −6.1 dB | **−100 dB** |
  | r 10 mm, 2 m/s, τ 70.6 µs | −28.8 dB | −22.9 dB | **−93.3 dB** |

- My first harness reported −4 to −22 dB for the FIR. That was a harness bug: the oversampled grid
  stopped before τ + offset and truncated the pulse tail. Fixed and rerun.
- Earlier, a non-causal FIR cut the pulse precursor, leaving the first sample at −8 dB (0 dB for the
  bar). The causal version fixed this.

### 3.8 Renders [MEASURED]

Analysis by `py/analyze.py`; the full output is in `wav/analysis.json`. "1st sample" is the first
non-zero sample relative to peak.

| File | Peak dBFS (dB SPL @1 m) | 1st sample | DC | 20–24 kHz energy | Isolated-mode T60 error |
|---|---|---|---|---|---|
| 01 granite, raw impulse | −44.1 (75.9) | −17.7 | −102 | −31.1 | ≤0.1 % |
| 02 granite, Hertz v = 0.5 | −34.8 (85.2) | −129.3 | −127 | −47.3 | ≤0.1 % |
| 03 granite, v = 2 | −19.6 (100.4) | −126.6 | −155 | −32.2 | ≤0.2 % |
| 04 granite, v = 6 | −10.0 (110.0) | −122.1 | −143 | −25.7 | ≤0.1 % |
| 05 granite, other point | −19.6 (100.4) | −126.6 | −154 | −32.1 | ≤0.2 %; one weak mode −6.7 % |
| 06 oak plank, coupled | **+2.3** (122.3) | −111.2 | −116 | −78.7 | 0.0 % |
| 06b plank, decoupled (wrong) | +6.4 (126.4) | −115.5 | −119 | −85.7 | 0.0 % |
| 07 steel bar, 12 s | −26.8 (93.2) | −116.1 | −122 | −46.9 | 0.0 % |
| 08 glass pane, 6 s | −16.9 (103.1) | −132.7 | −107 | −53.2 | 0.0 % |
| 09 gravel pour, 4 s | −12.2 (107.8) | −122.2 | −103 | −25.6 | – |

Notes on the table:

- The 20–24 kHz energy is inside the FIR transition band, below Nyquist; it is not aliasing.
- The one weak 15.25 kHz mode in 05 sits next to a stronger mode. STFT leakage is suspected but not
  proven.
- All files end with a 50 ms raised-cosine fade. Every impact file's tail was ≤ −159 dB relative to
  peak before the fade; the gravel file's was not logged.
- File 06 exceeds float full scale (+2.3 dBFS). The engine needs headroom and a limiter; this is not
  a synthesis error.
- **Absolute SPLs are unvalidated** (T15).
- The whole render list, 31 s of audio from scalar code, took 8.5 s on one thread.

**Gravel scene (09).**

- 243 pebbles produced 1093 contact events. Pebbles are 4–10 mm log-uniform, dropped from
  0.3–1.0 m, with up to 5 bounces; arrivals ramp to 150 /s.
- 612 events hit the slab: coupled contact into one shared slab bank. That is 189 modes driven at
  361 tabulated strike points.
- The rest are pebble–pebble dipole pairs.
- Slab vibration was ≤3.6 % of KE, and the energy-balance residual ≤1.6·10⁻⁴.
- Contact duration τ was 35.5 / 54.4 / 87.5 µs at p10 / p50 / p90.

### 3.9 Resonator numerics and CPU [MEASURED]

**f32 precision.** Steel-like damping, η = 3·10⁻⁴, waveform error over 3 s of ringing against f64:

| Form | Pitch error | Waveform error, f ≤ 300 Hz | Waveform error at 1 / 5 / 15 kHz |
|---|---|---|---|
| Impulse-invariant 2-pole | ≤0.39 cent | −18 to −25 dB | −57 / −74 / −92 dB |
| Complex phasor | ≤10⁻⁴ cent | −57 to −67 dB | −74 / −77 / −94 dB |

Decay error is ≤1.3 % at 20 Hz in both forms.

**Benchmark.** `bench ftz`, ns per mode-sample, block of 256, 4 s of audio. Variant E is the
register-resident 2-pole in 32-mode chunks with free ringing.

| Build | E @128 | E @512 | E @2048 | Real-time modes/core @2048 | Driven general (A) |
|---|---|---|---|---|---|
| x86-64 (SSE2) | 0.35 | 0.27 | 0.16 | 128k | 2.9–3.2 |
| x86-64-v3 (AVX2) | 0.16 | 0.13 | 0.088 | 238k | 1.7–3.2 |
| native (AVX-512) | 0.11 | 0.080 | 0.080 | 261k | 1.6–2.0 |

- An earlier run gave SSE2 0.174–0.19, AVX2 0.088–0.11 and native 0.072–0.10 at 512–2048 modes. Run
  to run, results vary by up to ≈1.5× on this shared VM.
- **Without FTZ/DAZ**, decayed f32 states go subnormal: 50–123 ns per mode-sample (30–80× slower).

## 4. Recommended design

### 4.1 Data flow

```
physics events (typed, timestamped)            asset/async builders (worker threads)
  impact{bodies, v_n, v_t, point, normal,        shape key -> FEM (hex8-IM, shift-invert Lanczos/
         masses, R_contact, material pair}         LOBPCG) -> modes f_k, M-normalised surface gains
  slide/roll{speed, normal force, patch}         BEM transfer -> complex directivity, d_rad, P_rms
  fracture{energy, crack area, fragments}        canonical bank per (shape class, material)
  splash/bubble, combustion rate, wind field
        |                                                     |
        v                                                     v
 excitation (worker): Hertz or coupled contact at 16x OS -> sphere-dipole jerk -> FIR decimate
        |                              |
        v                              v
 per-voice modal bank (f32, FTZ)   click / continuum / noise-based sources
        \______________ mono source + directivity ______________/
                                  |
                    propagation and spatialisation (report 09)
```

- Report 03 (P11) lists the physics fields audio needs:
  - contact impulses, relative speed, material pair, contact patch size;
  - fracture energy, splash volume and combustion rate.
- Audio must merge the ≤96 sample contacts per body per step into **one impact event per body pair
  per manifold**. Otherwise each step produces dozens of clicks.
- Each event's continuous contact time must be estimated (step time plus time-of-impact from
  speculative contacts). Snapping to the physics step would impose the step rate as an audible
  rhythm on bounce sequences and granular flows.

### 4.2 Precomputed vs runtime

| Item | When | Cost and storage |
|---|---|---|
| Canonical banks per (shape class, material): f̂_k, gains on a surface grid, complex directivity, P_rms, d̂_rad | asset build, or async at runtime | FEM + BEM. Seconds per object (NeuralSound CPU Lanczos: 15 s at 32³). Rust timing **not measured** |
| Exact scaling to the instance size | runtime, O(modes) | free (see below) |
| Universal Hertz shape φ(t/τ) and the FIR | startup | KB |
| Per event: τ, J, coupled solve if needed, OS pulse → filters → decimate | worker job per event | ≈10⁵ flops for decoupled [ESTIMATE]; coupled O(steps·modes), **not measured** |
| Resonator update | audio thread, per sample | 0.08–0.35 ns per mode-sample on this VM (§3.9) |
| Directivity evaluation, LOD | per audio block | O(modes) |

**Scaling is exact [DERIVED].**

- Take geometrically similar bodies of one material with constant η. Then f ∝ c_s/L, modal gains
  ∝ (ρL³)^(−1/2), d_mat = π·f·η ∝ 1/L and d_rad ∝ L^(−1). The ratio d_rad/d_mat is invariant.
- ka = 2π·f̂·c_s/c does not depend on L. So the normalised directivity and σ are invariant too.
- A bank per (shape class, material) therefore covers every size exactly.
- It must be solved up to 20 kHz × (L_max/L_ref), because larger instances bring more modes into the
  audible band.
- Rayleigh damping breaks this invariance. That is one reason to prefer loss-factor tables (§4.3).

**Shape classes.**

- Bin boxes and plates by sorted aspect ratios. Map irregular voxel fragments to the class whose
  principal inertias match, in the spirit of Zheng & James' ellipsoid proxies.
- When a fragment persists or is hero-relevant, refine it with an exact async FEM solve. Cross-fade
  ≥20 ms when switching banks.
- The proxy error distribution is **not measured** (T3).

**Memory.**

- Gains: surface samples × modes. The slab table, 361 × 189 in f32, is 273 KB.
- Compression: store gains on a coarsened surface grid and quantise per mode. Langlois et al. report
  ratios in the hundreds.

### 4.3 Material table

**Isotropic and wood parameters.**

| Material | ρ (kg/m³) | E (GPa) | ν | Loss factor η | c_s (m/s) | Edge for f₁ = 20 kHz | f_coinc, 1 cm plate |
|---|---|---|---|---|---|---|---|
| Granite | 2650–2750 [READ] | 40–55 [SNIPPET] (lab 57–89 [SNIPPET]) | 0.25 (0.18–0.32 [SNIPPET]) | 0.005 (resonant bar Q⁻¹ = 0.0053 [SNIPPET]) | 2722 | 6.2 cm | 1459 Hz |
| Concrete, high-strength | 2400 [RECALLED] | 30 [READ] | 0.20 [RECALLED] | 0.004–0.008 vs 0.02–0.05 [SNIPPETS conflict → measure] | 2282 | 5.2 cm | 1798 Hz |
| Clay brick, solid | ≈2000 [READ] | **not verified** | – | 0.01–0.02 [SNIPPET] | – | – | – |
| Steel A36 | 7850 [READ, NS] | 200 [READ] | 0.29 [READ, NS] | 10⁻⁴–10⁻² [SNIPPET]; prototype 3·10⁻⁴ | 3142 | 7.1 cm | 1230 Hz |
| Aluminium | 2700 [RECALLED] | 68 [READ] | 0.33 [RECALLED] | not verified | 3077 | 7.0 cm | 1220 Hz |
| Soda-lime glass | 2520–2530 [READ] | 72–74 [READ]; G = 29.8 [READ] → ν 0.21–0.24 | 0.21–0.24 | 0.0006–0.002 [SNIPPET]; prototype 0.0015 | 3436 | 7.8 cm | 1186 Hz |
| Oak and hardwoods (L axis) | 750 [READ, NS] | 9.5–11.9 beech, 9.6–11.3 maple [READ] | orthotropic | 0.013 plywood [SNIPPET]; prototype 0.010 | – | – | 1587 Hz (L) |
| Polycarbonate | 1190 [READ, NS] | 2.2 [READ] (NS 2.4) | 0.37 [READ, NS] | see Rayleigh rows | 858 | 2.0 cm | 4243 Hz |
| Soil | – | loose sand 0.01–0.03, dense 0.03–0.07, clay 0.001–0.2 [SNIPPET] | – | not modal | – | – | – |

- **Wood stiffness ratios.** E_T/E_L = 0.082, E_R/E_L = 0.154, G_LR/E_L = 0.089, G_LT/E_L = 0.081.
  Source: Wood Handbook [SNIPPET]; the column order is uncertain, so verify before use.
- **Derived columns.**
  - Coincidence frequency: f_coinc = c²·√3/(π·h·√(E/(ρ(1−ν²)))).
  - The edge-length column uses the cube constant 0.455 from §3.2.
- **NeuralSound Rayleigh sets [READ, `femModel.py`]** converted with η(f) = α/ω + β·ω [DERIVED]:

  | Material | ρ, E, ν, α, β | η at 200 Hz / 1 kHz / 5 kHz | T60 at 200 Hz / 5 kHz |
  |---|---|---|---|
  | Ceramic | 2700, 72 GPa, 0.19, 6, 10⁻⁷ | 0.0049 / 0.0016 / 0.0033 | 2.2 s / 0.13 s |
  | Glass | 2600, 62 GPa, 0.20, 1, 10⁻⁷ | 0.0009 / 0.0008 / 0.0032 | 11.9 s / 0.14 s |
  | Wood | 750, 11 GPa, 0.25, 60, 2·10⁻⁶ | 0.050 / 0.022 / 0.065 | 0.22 s / 0.007 s |
  | Plastic | 1070, 1.4 GPa, 0.35, 30, 10⁻⁶ | 0.025 / 0.011 / 0.032 | 0.44 s / 0.014 s |
  | Polycarbonate | 1190, 2.4 GPa, 0.37, 0.5, 4·10⁻⁷ | 0.0009 / 0.0026 / 0.0126 | **12.2 s** / 0.035 s |
  | Steel | 7850, 200 GPa, 0.29, 5, 3·10⁻⁸ | 0.0040 / 0.0010 / 0.0011 | 2.7 s / 0.40 s |

- **Decision.** Store η(f) as a short table per material (e.g. 8 octave points), fitted to
  measurements: resonant-bar data, RealImpact recordings, or an offline differentiable fit.
- Do **not** use two-parameter Rayleigh damping as the runtime model. Outside its fitted band it
  extrapolates absurdly (polycarbonate rings 12 s at 200 Hz), and it breaks scale invariance.
- Per Klatzky et al., η is the single most perceptually important number in this table. Several η
  entries are snippet-level or conflicting, so an acceptance gate on them is mandatory (T15).

### 4.4 Contact and excitation

1. **Effective radius.** Voxel faces are flat. R_eff is a per-material edge or corner radius (e.g.
   1–5 mm for stone, an ASSUMPTION to tune by listening). It is varied per event by contact feature
   (face, edge, corner). Since τ ∝ R^(−1/5), the guess is low-risk.
2. **Decoupled path.** Use it if the predicted E_vib/KE is < 2 %.
   - J = (1 + e)·m*·v, using He & Wettlaufer to justify the Hertz τ with restitution e < 1.
   - F(t) = (J/τ)·φ(t/τ), sampled at 768 kHz from a φ table (no ODE).
   - Sub-sample onset phase resolution is 1.3 µs.
3. **Coupled path** (light or compliant targets, as in §3.5). Solve the contact ODE together with the
   target's modes on a worker. The prototype is `hertz_coupled`.
4. **Signals.**
   - Force → FIR → per-mode driven input for (pulse + 64) samples, then free ringing.
   - Jerk → sphere filter (radius of the equivalent sphere of each body) → FIR → direct click.
   - Do **not** inject state "kicks" with non-zero output phase. That creates the onset step
     measured in the raw-impulse file (−17.7 dB first sample).
5. **Low-frequency bodies on soil.** Hertz on soil is crude because soil is plastic, but it gives the
   right scale. A 10 kg rock (R = 0.1 m) on soil (E* ≈ 33 MPa) at 5 m/s gives τ ≈ 8.1 ms
   [ESTIMATE]. So Φ is −3 dB at 83 Hz and −20 dB at 187 Hz: a thud. The ground is a damped
   low-frequency response, not a modal bank.

### 4.5 Resonator engine

- **Layout.** SoA f32, 32-mode register-resident chunks (variant E), with FTZ/DAZ set on every audio
  thread. It is an `unsafe` MXCSR write with a `// SAFETY:` comment (rule 7). An ARM build needs
  the equivalent FPCR FZ bit [RECALLED].
- **Voice kill.** Kill a voice when its predicted level is < −100 dB relative to its peak, or below the
  audibility floor.
- **Phasor form or f64** for modes below 500 Hz whose T60 exceeds 1 s. There the 2-pole form's
  waveform error reaches −18 to −25 dB after 3 s (§3.9). A register-resident phasor kernel is
  **not benchmarked**.
- **Per-mode output phase.** Implement it as α·y[n] + β·y[n−1] (2-pole) or Re(c·z) (phasor). Update it
  once per block from the directivity, with linear ramps.
- **Directivity per path.**
  - Direct path: directional complex transfer.
  - Reverb and diffuse sends: direction-averaged P_rms, which is energy-correct.
  - At ka_k > ≈3, store only P_rms plus a deterministic phase. Low-order directivity cannot
    represent fine lobes there. A single-direction null (the −14 dB block case) moves with small
    changes of direction, so it should not decide the level.
- **Degenerate modes.** Find clusters with |Δf|/f < 10⁻⁴. Keep signed complex transfer, or merge
  each cluster into one effective resonator per excitation. Never sum magnitudes.
- **Statistical continuum.** Above the top solved mode (or a mode cap), add band noise in 1/3-octave
  bands. Match it in energy to modal density × mean |P·g/ω|² × Φ², and decay it with the extrapolated
  η.
  - The only render where it was active (the plank) had it at **−40 dB** relative to the modal
    energy, because the stone contact had no content above 11.5 kHz.
  - Its perceptual value is **untested**.

### 4.6 Continuous contact, fracture

**Rolling, sliding, scraping.**

- Generate a deterministic per-material surface profile h(x), seeded from voxel coordinates. Use a
  spectral slope and rms roughness per material [ASSUMPTION to fit]. Excitation is F(t) = k·h(x(t))
  plus a micro-impact process (FoleyAutomatic [RECALLED], Ren 2010).
- Speed maps spatial to temporal frequency, so pitch follows speed physically, with no loops.
- Rolling low-passes h by the contact patch (radius √(R·δ)).
- **Band-limiting by profile mip-level.** Choose the level whose spatial cutoff × speed is
  < 20 kHz [DERIVED design].
- Friction stick-slip (squeal) is a later extension.

**Fracture.**

1. A crack transient: the parent bank is driven by a force pulse with duration ≈ crack length /
   crack speed. Brittle crack speeds are a fraction of the Rayleigh wave speed [RECALLED]. For
   10 cm in stone, that is ≈100 µs [ESTIMATE].
2. Fragments start with their own banks (proxies) excited at the crack face.
3. Most of the sound comes from the subsequent debris impacts (Zheng & James 2010).

None of this is prototyped.

### 4.7 Debris, granular flows, LOD

- **Compact rubble below the 20 kHz cube size** (§3.2): no modal voice. It contributes only the jerk
  click, filtered by the sphere response, plus the receiving surface's shared bank. For compact
  chunks this drops nothing audible, because their first mode is above 20 kHz.
- **Shared receiving banks.** All impacts on one surface drive one bank. Cost is O(modes) per sample
  plus O(64·modes) per event, independent of how many particles are ringing.
  - At 1000 events/s with 200 modes, that is 1.3·10⁷ driven mode-samples/s. At the measured
    driven-bank cost (variant A, 1.6–3.2 ns) this is ≈2–4 % of a core.
  - Excitation generation adds ≈10⁵ flops per event [ESTIMATE].
- **Pours without particle simulation.** Generate events from the mass flow rate and size
  distribution as an inhomogeneous Poisson process with bounces and restitution (§3.8), then apply
  the same physics.
- **Pile damping.** Damping and the fraction of impacts landing on the pile grow with accumulated
  mass, as in the prototype.
- **Collapse rumble.** Large masses landing on soil or structure have long τ (≈ms), so their spectra
  are low-frequency; the ground response handles them.
- **Priority** = predicted loudness at the listener: initial modal energy × distance law × a
  loudness weighting. Masking-based culling as in Tsingos 2004.
- **Mode truncation per voice.** Drop modes more than 60 dB below the strongest. Cap modes per voice
  by priority.
- **Voice stealing.** Steal the lowest-priority voice with a ≥10 ms fade.
- **Budget [ESTIMATE].**
  - Assume ≤0.8 ns per mode-sample on a low-end core. That is ≈3× this VM's SSE2 figure, an
    ASSUMPTION to be measured (T11).
  - 25 % of one core then sustains ≈6,500 concurrent modes.
  - **4,096 active modes** is the proposed default cap.

### 4.8 Water, rain, fire, wind, footsteps, explosions

None of these is prototyped; every item needs T16.

- **Bubbles.**
  - Damped sinusoids at f = 3.26/a Hz. The frequency rises as a bubble nears the surface
    (van den Doel's ξ ≈ 0.1 [SNIPPET]).
  - Damping should come from published thermal, viscous and radiation curves. I recalled a closed
    form but could not verify it, so it is omitted here.
  - Events come from the water simulation: entrainment at splashes, pours and drop impacts. Sizes
    follow a power-law population (Langlois 2016).
- **Rain.**
  - On water: each drop gives an impact transient, plus a bubble for some drops (Pumphrey 1989).
    A 14 kHz bubble has a = 3.26/14000 ≈ 0.23 mm radius [DERIVED]. A snippet described this as a
    230 µm *diameter*, which conflicts; check the primary source.
  - On roofs and leaves: drop impacts drive the surface's shared bank. Duration is about drop
    diameter / speed (≈0.3 ms for 2 mm at ≈6.5 m/s [RECALLED speed]).
- **Fire.**
  - Low frequency: the thermoacoustic monopole p ≈ (γ−1)/(4π·r·c²)·dQ̇/dt [RECALLED], driven by the
    voxel combustion heat-release rate.
  - High frequency: bandwidth extension with a power-law spectrum (Chadwick & James 2011).
  - Crackle: a Poisson micro-impulse process scaled by burning area.
- **Wind.**
  - Per exposed thin feature (wire, branch, edge): narrow-band tones at f = 0.2·V/D.
  - Cavities and windows as Helmholtz resonators [RECALLED formula].
  - Broadband level ∝ V⁶ for dipole aeolian sound [RECALLED, Curle], so doubling V gives +18 dB.
- **Footsteps.**
  - Heel and toe contacts with sole compliance: rubber at a few MPa [RECALLED], giving multi-ms τ.
    They drive the floor's bank, or a PhISEM-style grain process for gravel, sand and snow.
  - Timing comes from animation contacts; force from body mass and gait.
- **Explosions.**
  - The Friedlander positive and negative phases [READ]. Note that ∫P dt = P_s·t*·(1 − 1) = 0, so
    the waveform carries no DC [DERIVED].
  - The shock front must use the same OS + FIR band-limiting.
  - P_s and t* follow scaled distance Z = R/W^(1/3) [RECALLED]. The charts are not included here and
    must be sourced.
  - Ground coupling drives nearby modal banks (window rattles) and adds an early low-frequency
    ground-borne component [RECALLED]. Debris comes after.

### 4.9 Variation without repetition

Variation comes from physics, in order of effect:

- **Contact point.** It sets the gains (files 03 vs 05: onset centroid 7.7 vs 8.3 kHz).
- **Normal speed.** It sets τ and level.
- **Contact feature** (R_eff).
- **Striker mass and material.**
- **Listener direction** (directivity).
- **Coupled-contact chatter.**
- **Per-instance mode perturbation.** A deterministic, seeded spread of ±0.5–1 % on f_k (an
  ASSUMPTION to tune), standing in for real manufacturing variance.

What is forbidden:

- Uniform random pitch or volume jitter as the *only* source of variation. It is the classic tell of
  library SFX.
- Looping recorded one-shots.
- Any AI-generated asset.

All randomness uses the engine's seeded deterministic RNG (rule 4).

## 5. Quality risks and mitigations

| Risk (how it could still sound cheap or synthetic) | Evidence | Mitigation |
|---|---|---|
| Impulse "pings": too bright, identical at every speed | Φ: +16 to +54 dB over-drive; −17.7 dB onset step | Hertz or coupled contact always; T4, T7 |
| Over-bright or over-loud clicks from the compact dipole | +5.4 to +7.8 dB measured, fixed | Sphere filter; T12 |
| Wrong decay, so materials read wrong | Klatzky; η tables are snippet-level | Measured η(f) tables; RealImpact gate (T15) |
| Energy non-conservation on light targets (too loud and bright) | 110 % vs 59.5 % | Coupled contact rule; T5 |
| Aliasing grit on small debris | −5 to −29 dB naive | OS + FIR (−77 to −100 dB); T6 |
| Spurious beating or nulls in symmetric objects | −24 % T60 | Signed complex transfer or cluster merge; T8 |
| Directivity nulls or "sound vanishes" | −14 dB block case | Omni floor, P_rms for sends, high-ka magnitude-only; T13 |
| Sparse "tinny" spectra (missing high-frequency modal density) | plank top mode 11.5 kHz | Continuum, mode caps chosen by audibility |
| Machine-gun repetition | – | Physics-driven variation; T14 |
| Timing quantised to physics steps | – | Continuous time-of-impact events |
| Dropouts from denormal CPU spikes | 30–80× slowdown | FTZ/DAZ plus voice kill; T11 |
| Clicks on voice steal or tail cut | – | ≥10 ms fades, 50 ms tail fade; T7 |
| Clipping or limiter pumping | plank at +2.3 dBFS | f32 headroom, true-peak limiter; T18 |
| Granular textures that read as "noise" | – | Per-event physics, pair cancellation, pile damping; T16 |
| Noise-only water, fire and wind | not prototyped | Event-based bubbles, heat-release LF, Strouhal tones; T16 |
| Dry sources heard without propagation | out of scope | Report 09 |
| Unvalidated absolute SPL | – | T15 |

## 6. Tests

Each test has a pass criterion.

- **T1. Element sanity.** Beam (L/b = 10, one element thick) f₁ within 2 % of the converged value;
  longitudinal mode within 1 %; free-cube f₁·L/c_s → 0.455 ± 1 %.
- **T2. Higher modes.** Plates and bars against analytic or converged references at 1–4 elements per
  thickness. Find the elements per bending wavelength needed for 2 % accuracy up to 20 kHz.
- **T3. Proxy banks.** f₁ and spectral distance of proxies vs exact FEM over 1000 random voxel
  fragments. Report the distribution and set a threshold.
- **T4. Contact.** τ within 0.5 % of the formula; Φ universality spread < 0.1 dB for f·τ ≤ 1.
- **T5. Energy.** For every impact, coupled-balance residual < 2 %, with radiated ≤ vibrational ≤ KE.
  Decoupled use is allowed only if predicted E_vib/KE < 2 %.
- **T6. Band-limiting.** Spectral error < −70 dB over 0–20 kHz for τ ≥ 25 µs at all sub-sample
  phases. FIR stopband ≤ −100 dB at ≥ 24 kHz.
- **T7. Click-free.** First sample ≤ −100 dB relative to peak; no sample-to-sample step above the
  band-limited bound; DC ≤ −90 dB; fades on every stop.
- **T8. Decay.** Isolated-mode T60 within 1 % of the model (STFT). Degenerate pairs show no spurious
  null.
- **T9. Precision.** Pitch error ≤ 0.5 cent. Long low modes use the phasor or f64 form, with error
  ≤ −50 dB after 3 s.
- **T10. Determinism.** Bit-identical WAV hash across runs and thread counts for a fixed seed and
  event stream.
- **T11. CPU.** ns per mode-sample on minimum-spec CPUs (SSE2 and AVX2) with FTZ on. Include a
  denormal stress test with fully decayed states. Budget assertion in CI.
- **T12. Radiation.** Sphere-filter |H| within 0.1 dB of analytic. BEM D/V for a sphere within 5 %
  (R ≥ 9). Later, a Helmholtz BEM or KleinPAT-style comparison at high ka.
- **T13. Directivity.** No listener direction gives below −20 dB (an ASSUMPTION) relative to omni
  for compact objects once the omni floor is applied.
- **T14. Repetition.** Log-spectral distance between successive impacts of one object under typical
  physics variation is ≥1 dB (an ASSUMPTION; calibrate with T16).
- **T15. Recordings.** RealImpact (or our own resonant-bar measurements) for granite, concrete,
  steel, glass and wood. Mode frequencies, T60 per band (aim within the 5 % decay JND cited in report
  09) and level.
- **T16. Listening.** Blind MUSHRA-style comparison against recordings and against library SFX,
  including an explicit "sounds synthetic or AI-like" rating. Use the files in §3.8 plus scene
  renders. This is required before acceptance.
- **T17. LOD transparency.** At ≥ 200 debris events/s, full vs culled renders differ by < 0.5 LU,
  plus a spectral-difference bound.
- **T18. Mix.** True peak ≤ −1 dBTP after the limiter; gain-reduction statistics recorded.

## 7. References

All links are as cited in §2. Evidence status is in brackets.

1. Liu & Manocha, survey: https://arxiv.org/abs/2011.05538 [READ]
2. van den Doel, Kry, Pai 2001: https://doi.org/10.1145/383259.383322 [SNIPPET]
3. O'Brien, Shen, Gatchalian 2002: https://escholarship.org/uc/item/41k3f19n [SNIPPET]
4. Raghuvanshi & Lin 2006: https://gamma.cs.unc.edu/symphony/ [SNIPPET]
5. Klatzky, Pai, Krotkov 2000: https://www.cs.ubc.ca/labs/lci/papers/docs2000/pai-KlaPai00.pdf [SNIPPET]
6. James, Barbič, Pai 2006: https://doi.org/10.1145/1141911.1141983 [SNIPPET]
7. Wang & James 2019, KleinPAT: survey ref [254] [READ bibliography]
8. Li, Fei, Zheng 2015: survey ref [106] [READ bibliography]
9. Langlois et al. 2014: https://doi.org/10.1145/2601097.2601177 [SNIPPET]
10. NeuralSound: https://arxiv.org/abs/2108.07425 [READ]; `femModel.py` at the pinned URL in §2.2 [READ]
11. Zheng & James 2011: https://doi.org/10.1145/2010324.1964933 [SNIPPET]
12. Chadwick, Zheng, James 2012: https://doi.org/10.1145/2185520.2185599 [SNIPPET]
13. Chadwick, Zheng, James 2012 (SCA): https://diglib.eg.org/handle/10.2312/SCA.SCA12.265-274 [SNIPPET]
14. Zheng & James 2010: https://doi.org/10.1145/1778765.1778806 [SNIPPET]
15. He & Wettlaufer 2013: https://arxiv.org/abs/1306.4952 [READ]
16. Ren, Yeh, Lin 2010: survey ref [178] [READ bibliography]
17. Conan et al. 2014: https://hal.archives-ouvertes.fr/hal-01050522 [SNIPPET]
18. Cook 1997 (PhISEM) and Cook 2002: survey refs [45], [47] [READ bibliography; content RECALLED]
19. Lloyd, Raghuvanshi, Govindaraju 2011: https://doi.org/10.1145/1944745.1944755 [SNIPPET]
20. Tsingos, Gallo, Drettakis 2004: https://doi.org/10.1145/1015706.1015710 [SNIPPET]
21. Moeck et al. 2007: survey ref [138] [READ bibliography]
22. Bonneel et al. 2008: survey ref [22] [READ bibliography]
23. Sterling & Lin 2016: https://gamma.cs.unc.edu/gpdsynth/data/gpdsynth.pdf [SNIPPET]
24. Minnaert resonance: https://en.wikipedia.org/wiki/Minnaert_resonance [READ]
25. Zheng & James 2009: https://www.cs.cornell.edu/projects/HarmonicFluids/ [SNIPPET]
26. Moss et al. 2010: https://doi.org/10.1145/1805964.1805965 [SNIPPET]
27. Langlois, Zheng, James 2016: https://doi.org/10.1145/2897824.2925904 [SNIPPET]
28. Pumphrey, Crum, Bjørnø 1989: https://doi.org/10.1121/1.397353 [SNIPPET]
29. Chadwick & James 2011: https://doi.org/10.1145/2010324.1964979 [SNIPPET]
30. Dobashi et al. 2003 and 2004: survey refs [55], [56] [READ summary]
31. Aeolian sound: https://en.wikipedia.org/wiki/Aeolian_sound [READ]
32. Strouhal number: https://en.wikipedia.org/wiki/Strouhal_number [READ]
33. Blast wave (Friedlander): https://en.wikipedia.org/wiki/Blast_wave [READ]
34. Young's modulus: https://en.wikipedia.org/wiki/Young%27s_modulus [READ]
35. Soda–lime glass: https://en.wikipedia.org/wiki/Soda%E2%80%93lime_glass [READ]
36. Granite: https://en.wikipedia.org/wiki/Granite [READ]
37. Brick: https://en.wikipedia.org/wiki/Brick [READ]
38. RealImpact: https://arxiv.org/abs/2306.09944 [SNIPPET]
39. DiffSound: https://arxiv.org/abs/2409.13486 [SNIPPET]
40. ObjectFolder: https://arxiv.org/abs/2109.07991 and ObjectFolder 2.0: https://arxiv.org/abs/2204.02389 [READ, partially]

Search-snippet-only numbers come from searches made this session; full texts could not be fetched
because their hosts are blocked. These cover granite E, all loss factors, soil moduli, and the Wood
Handbook ratios. Treat them as [SNIPPET] until verified.
