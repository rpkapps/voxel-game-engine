# 09: Sound propagation, spatialisation and the audio runtime

Phase-1 research report, audio propagation domain. Date: 2026-12-15.

Scope: how sound travels from an emitter to the listener in a fully destructible world of 2.5 cm voxels.
This covers occlusion, transmission, diffraction, reflections, reverberation, outdoor effects and
Doppler. It also covers how the result is spatialised (HRTF, ambisonics, speaker panning), and the
real-time audio runtime and OS output layer that render it. Sound *synthesis* (contact, fracture,
fluid and fire sources) is a separate domain. Here it appears only as an input to the mixer.

**Evidence legend** (same as reports 01 and 02):

- **[READ]**: I read the source in this session (the full text, or the part cited).
- **[SNIPPET]**: I saw only a search snippet or an abstract.
- **[RECALLED]**: from memory and not verified here. Check it before it drives a decision.
- **[MEASURED]**: produced by the throwaway prototypes in §3.0 on this machine.
- **[ESTIMATE]**: arithmetic. The derivation is shown.

Owner rule 9 applies throughout: *an agent cannot listen*. Nothing in this report claims that
anything "sounds good". Quality claims are objective measurements. Every design choice that affects
perceived quality is paired with a test in §6 and with a human listening pass.

---

## 1. Summary and recommendation

**Do not use precomputed wave acoustics. Use incremental geometric acoustics computed directly on the
engine's voxel LOD, plus parametric rendering.** Pieces:

1. **Wave methods do not survive destruction.** Project Acoustics-style baking (Raghuvanshi & Snyder
   2014/2018) costs about one machine-hour per probe: 12 h × 140 machines / 1622 probes = 1.04
   machine-h [READ, ESTIMATE]. Live 3D FDTD at 1 kHz needs about 1.7·10¹² cell-updates/s for a
   20×20×10 m room. This CPU manages 0.77–0.97·10⁹ per core [ESTIMATE, MEASURED]. Only a *2D or
   coarse 3D low-frequency* live simulation around the listener (Planeverb-style, below about 275 Hz)
   is affordable. It remains an optional high-tier research item (§4.9), not the base system.
2. **Acoustic geometry = engine LOD-2 occupancy (10 cm voxels), read directly from the sparse brick
   tree of report 01.** That LOD uses one `u64` per 4³ block, the same layout as my prototype. Audio
   adds a small per-brick *acoustic attribute plane*: material class, mass per area and porosity. It
   needs a reduction rule from 2.5 cm to 10 cm that never erases thin walls (§4.1).
3. **Direct and diffracted paths: a listener-rooted Dijkstra over a voxel "air graph".** Nodes are
   the 6-connected air components inside each 0.8 m cell. Each tick, one Dijkstra gives path lengths
   to *every* source. Paths for audible sources are then straightened by line-of-sight string
   pulling. Measured on a 51×51×13 m destructible building: 6.3 ms per Dijkstra (65 537 nodes),
   2.9 ms to straighten 32 source paths, and 7–10 µs to rebuild one edited cell. Path-length error
   after straightening is 1.3–2.2% against analytic geodesics [MEASURED]. Because the barrier term
   depends on the detour, this becomes up to 14% detour error and at most about 0.8 dB of level error
   (§3.4) [ESTIMATE]. Attenuation along the path uses an ISO 9613-2-style Fresnel-number barrier
   term per octave. Transmission *through* solids uses the mass law with a composite-porosity term.
   The two paths are summed incoherently. This is the
   Rainbow Six Siege idea of "obstruction by diffraction, not occlusion" [SNIPPET], made automatic and
   voxel-native.
4. **Reverberation is estimated from rays, not from authored rooms.** 1024 listener rays × 4 diffuse
   bounces cost 1.2 ms per update (0.29 µs per segment). They give the mean free path and the mean
   absorption per octave. Eyring T60 = 13.82·l̄ / (c·(−ln(1−ā))) then needs neither V nor S. Against
   a full ray-traced energy decay it lands within −4.3% to +7.2% for N ≥ 256 rays, with relative SD
   1.1–2.8% per update at 1024 rays [MEASURED]. Volume comes from 4π/3·E[r³] of first hits:
   unbiased in a box, 4.3% SD at 1024 rays from a central position [MEASURED].
5. **Late reverb: a 16-line FDN with a per-line 10-band graphic-EQ absorption filter** (2 shelves and
   8 peaking biquads, least-squares fitted). Per-octave T30 is within ±4.3% of target in 20 of 24
   octave measurements and never worse than 14.3%. Cost is 235–262 ns per sample, about 1.2% of a
   core [MEASURED]. Two tempting cheaper designs measured **wrong**. A 3-band first-order shelf design
   missed by up to 23.5%. A bells-only EQ has unity gain at DC, so its near-DC loop gain is 1 and the
   low end never decays (§3.7).
6. **Early reflections:** 6–12 taps from "reflector patches" clustered from the listener rays, with one
   LOS ray per source and patch. They are directional, they update when walls break, and they cost
   only a few hundred rays.
7. **Spatialisation:** binaural is the default. The generic HRTF is the SADIE KU100 set. It is
   Apache-2.0 and Valve and Google already redistribute it [READ]. Use a minimum-phase HRIR with a
   separate ITD delay: 64 taps (≤1.3 dB error) on the low tier, 128 taps (≤0.41 dB) on the high tier
   [MEASURED on 2 directions]. A 3rd-order ambisonic bed carries reverb, early reflections and
   low-priority voices. Speakers use VBAP for direct voices and an ambisonic decoder for the bed. The
   analytic Brown–Duda head model is only a fallback when no data is available.
8. **Runtime:** a home-grown mixer on the OS callback thread. 48 kHz, f32, 128-frame render quantum,
   no allocation, locks or syscalls in the callback. Lock-free SPSC command queues and triple-buffered
   parameter snapshots connect it to the rest of the engine. Voices have LOD tiers. The master bus has
   a true-peak limiter at −1 dBTP. Tests use a BS.1770/R128 meter and a deterministic offline renderer.
   FDN output re-rendered bit-identically [MEASURED].
9. **OS output: own thin backends behind a trait.** Linux uses ALSA through `dlopen("libasound.so.2")`,
   which reaches PipeWire and PulseAudio through their ALSA plugins. Windows uses WASAPI through
   `windows-sys` (2 crates [MEASURED]). macOS uses CoreAudio through direct FFI. `cpal` 0.18.2 would
   add 8 crates on Linux, 17 on Windows and 15 on macOS (unique crates, cpal included). Its Linux
   build **failed in this container** because `alsa-sys` needs ALSA development headers at build time
   [MEASURED]. Keep it only as an optional, feature-gated bring-up backend.

**CPU per tier** (propagation and rendering only; sound synthesis is budgeted in its own report).
"Computed" is the sum of the single-thread costs measured on this machine (§3.9). "Budget" adds a
1.5× margin for slower desktop cores.

| Tier | Cores | Render: computed / budget | Propagation (computed) | Contents |
|---|---|---|---|---|
| Low | 4 | 12.6% / 19% of 1 core | 10.9% of 1 core @ 10 Hz | 24 HRTF-64 voices, 64 ambisonic-O1 voices, 2 FDN, 32 pathed sources |
| Mid | 6–8 | 31.7% / 48% of 1 core | 27.6% of 1 core @ 20 Hz | 32 HRTF-128, 128 ambisonic-O3, 3 FDN, 64 pathed sources |
| High | 12+ | 56.8% / 85% of 1 core (or 2 RT threads) | 59% of 1 core @ 30 Hz | 64 HRTF-128, 256 ambisonic-O3, 4 FDN, 128 pathed sources, optional LF wave solver |

**Legal flag.** Microsoft holds US 9,937,422, "Voxel-based, real-time acoustic adjustment". By the
abstract it claims a voxelizer and a "pathing analyzer" that compute indirect sound paths around
obstructions [SNIPPET]. The Planeverb code is MIT-licensed, but its README says it uses Project
Acoustics IP covered by Microsoft patents [READ]. Point 3 above has to go through counsel before
implementation. This is not legal advice.

---

## 2. Survey

### 2.1 Wave-based methods

- **FDTD.** This is the direct numerical solution of the wave equation. Cost scales with
  (domain / Δx)³ cells × (c√3/Δx) steps per second, and Δx = c / (f_max · points-per-wavelength).
  Standard leapfrog schemes need 8–10 points per wavelength to keep dispersion low [READ, ARD
  paper]. Real-time 3D FDTD for mid frequencies was shown on GPUs (Savioja 2010, cited by Planeverb)
  [READ citation].
- **ARD**, adaptive rectangular decomposition (Raghuvanshi, Narain, Lin, IEEE TVCG 15(5) 2009). The
  scene is split into rectangles that are solved analytically with DCTs, with interface operators
  between them. About 2.7 points per wavelength suffice (Δ = 3/8·λ_min) [READ, PWC 2014]. A
  17×15×5 m house at 2 kHz, 0.4 s IR: reference FDTD about 3.5 days, ARD 4.5 h on CPU (FFTW), 24 min
  on a GTX 280. A 35×15×26 m cathedral, 1 s IR: 29 min and under 1 GB, against a projected week and
  25 GB for FDTD [READ]. **Offline only**, and each source position needs its own simulation.
- **Parametric wave field coding** (Raghuvanshi & Snyder, SIGGRAPH 2014). ARD at ν_max = 500 Hz,
  Δ = 25.5 cm. Probes are 3 m apart horizontally and 1.6 m vertically. Each probe's 7D impulse-response
  field is encoded into perceptual parameters (direct-sound loudness, early reflection loudness,
  early decay time, late reverb time). The Citadel map (224×187×53 m, 1622 probes) has 56 TB of raw
  field data, encoded to 44.1 MB, with a **12 h bake on a 140-machine cluster**. Run-time decode is
  100 µs per source. The paper uses ISO JNDs of 1 dB for loudness and 5% for decay times [READ].
- **Parametric directional coding** (Raghuvanshi & Snyder, SIGGRAPH 2018). Simulates up to 1 kHz. "A
  typical simulation" has 120 M cells, runs 5 h and needs 40 GB RAM. Probes are 3–4 m apart. The
  encoding fits in about 100 MB [READ]. This is the basis of Microsoft **Project Acoustics**, which
  bakes on Azure Batch (PA 3.0 bakes "2x" faster than 2.0) [SNIPPET].
- **Planeverb** (Rosen, Godin, Raghuvanshi, SCA 2020). This is the only *live, dynamic* wave method
  shown on a game budget. A 2D FDTD slice at listener height is re-run at 10 Hz on static snapshots:
  ν_m = 275 Hz, Δx = 0.36 m, 1443.75 Hz update rate, 25×25 m domain, one CPU core. Reciprocity gives
  the parameters for every source at once. Parameter latency is about 100 ms, close to the 70 ms
  threshold for noticing acoustic latency (Brungart et al. 2004) [READ]. The code is MIT-licensed,
  but "uses intellectual property from Microsoft's Project Acoustics, covered by related Microsoft
  patents". Reverb decay must stay at fixed RT60 values [READ, README].

**What survives destruction?** Nothing that is tabulated per probe. One probe costs about 1
machine-hour (2014 hardware), and a blown wall changes the field of every probe whose simulation
domain (45 m radius in the 2014 paper) contains it [READ, ESTIMATE]. These things *can* be updated
incrementally:

- (a) occupancy-derived graphs and fields, rebuilt per edited cell;
- (b) stochastic ray estimates, re-sampled every tick;
- (c) a small live low-frequency simulation around the listener (Planeverb-style), re-run every tick
  on the current snapshot.

The recommended design uses (a) and (b) everywhere and keeps (c) as an optional high-tier add-on.

### 2.2 Geometric methods

- **Steam Audio** (Valve, Apache-2.0). I read its source this session [READ]:
  - **Bands:** 3 bands, 0–800, 800–8000 and 8000–22000 Hz (an 11-band octave build option exists).
  - **Air absorption:** amplitude gain exp(−k·d) with default k = {0.0002, 0.0017, 0.0182} per metre.
  - **Distance attenuation:** 1/max(r, r_min). The speed of sound is fixed at 340 m/s.
  - **Transmission:** the product of per-surface transmission coefficients, square-rooted when more
    than one surface is hit, so it ignores thickness.
  - **Occlusion:** "volumetric" occlusion samples points in a sphere of radius r around the source.
  - **Reverb estimation:** line fits to 10 ms-bin energy histograms from ray tracing.
  - **Parametric reverb:** a 16-delay FDN with a Hadamard matrix and a 3-band
    low-shelf/peak/high-shelf absorption filter per line. Its summed output goes through 4 series
    allpasses (225, 341, 441 and 556 samples, g = 0.5) and then per-band tone correction.
  - **Note on air absorption:** the factor exp(−k·d) is applied as a per-band EQ gain on the signal,
    i.e. as an amplitude gain [READ].
  - **Pathing:** a baked probe visibility graph, with run-time shortest paths, validation rays and
    alternate paths.
  - **HRTFs:** ships CIPIC subject 124 as the built-in default and SADIE `d1` and `h12` SOFA files.

  Steam Audio is the most complete open reference. Its scene representation is a triangle mesh with
  Embree or Radeon Rays, and its pathing is *baked*. Neither fits a voxel world that is edited every
  frame.
- **Schissler, Mehra, Manocha** (SIGGRAPH 2014). High-order edge diffraction plus diffuse reflections
  in large scenes. It reuses rays across frames (spatial and temporal coherence) and uses
  wavelength-dependent simplification plus a visibility graph for diffraction edges [SNIPPET]. The
  multi-source follow-up (Schissler & Manocha) adds listener-based backward ray tracing, source
  clustering and up to 200 sources with more than 50 reflection orders on a multi-core PC [SNIPPET].
- **UTD / BTM edge diffraction** (Tsingos et al., SIGGRAPH 2001; Svensson et al., JASA 1999)
  [RECALLED]. Both need explicit straight wedges (edge direction and wedge angle). Voxel edges are
  staircases at 10 cm. Turning them into wedges needs a geometry-extraction step that is not
  justified here. Instead I use Fresnel-number barrier formulas on the *path detour*, which only need
  path lengths (§4.4).
- **Image sources** grow exponentially with reflection order and only suit large flat reflectors
  [READ, PWC 2014 related work]. They are unsuitable for rubble-strewn voxel geometry.

### 2.3 Game practice

- **Rainbow Six Siege** (Ubisoft, audio director L.-P. Dion) [SNIPPET]:
  - Hand-placed "Propagation Nodes". Path cost combines path length, accumulated angles and a
    penalty for the destruction state of nodes, and a breach opens nodes.
  - Dion calls diffraction ("obstruction") the main innovation, and says occlusion alone would act
    like a "wall hack".
  - Ubisoft later said the system was hard to debug and planned a full rebuild [SNIPPET, PC Gamer].

  Lesson: the idea is right, but hand-placed nodes do not scale to a fully voxel-destructible world.
  Node generation must be automatic and inspectable.
- **Wwise Spatial Audio** [SNIPPET]:
  - Authored rooms and portals. Portals carry diffraction, and the bend angle is mapped to
    obstruction.
  - Transmission loss per surface. Since 2023.1 the path takes the maximum over the surfaces it
    crosses.
  - Two rooms joined by two portals give three paths: one transmission path and one diffraction path
    per portal.
  - Rooms mainly select an aux reverb bus.
- **Sound Physics Remastered** (Minecraft mod, GPL-3.0) [READ config source]:
  - Per sound: 32 "environment evaluation" rays × 4 bounces by default, and up to 16 occlusion rays.
  - Rendered through 4 OpenAL EFX aux reverb slots.

  It shows that ray-cast reverb is feasible and popular in a block world. The GPL rules out reusing
  its code.
- **Prior patent:** US 9,937,422 (Microsoft Technology Licensing, inventors Ballard and Ridihalgh,
  application 14/964390) [SNIPPET]. A related patent family covers "control of audio effects using
  volumetric data" (US 10,293,259) [SNIPPET].

### 2.4 Room-acoustics models used

- **Sabine and Eyring** [RECALLED, standard]:
  - Sabine: T60 = 0.161·V/(S·ā).
  - Eyring: T60 = 0.161·V/(−S·ln(1−ā) + 4mV).
  - Mean free path in a diffuse field: l̄ = 4V/S (Kuttruff).
  - Substituting gives **T60 = 24·ln10·l̄ / (4c·(−ln(1−ā))) = 13.82·l̄/(c·(−ln(1−ā)))**. Both
    quantities can be estimated by rays without knowing V or S, which matters because voxel rooms are
    not authored.
  - Check: 24·ln10/343 = 0.1611, matching Sabine's constant [ESTIMATE].
- **FDN reverb** (Jot & Chaigne 1991) [RECALLED]:
  - A lossless orthogonal feedback matrix plus a per-line absorption filter with gain
    −60·m_i/(T60(f)·f_s) dB, where m_i is the line length.
  - Accurate per-band control needs a graphic EQ in each line (Schlecht & Habets 2017; Välimäki &
    Liski 2017) [RECALLED].
  - Echo density is measured with the normalised echo density profile (Abel & Huang 2006) [RECALLED].
- **Perceptual tolerances** [READ in PWC 2014 and Planeverb]: 1 dB for loudness, 5% for decay time,
  and about 70 ms for latency of acoustic changes.

### 2.5 Outdoor propagation

- **ISO 9613-1 air absorption** [formula RECALLED, scope SNIPPET]. My implementation reproduces
  separately recalled ISO 9613-2 Table 2 values for 10 °C/70%, 20 °C/70%, 30 °C/70% and 15 °C/20% to
  the printed 0.1 dB/km at all 8 octave bands. Two independent recollections that agree give fair
  confidence, but it should still be checked against the standard. Values are in §3.3.
- **ISO 9613-2** [RECALLED]: barrier attenuation D_z = 10·lg(3 + (C2/λ)·C3·z·K_met), capped at 20 dB
  (single edge) or 25 dB (double edge). It also gives ground and meteorological corrections.
- **Ground impedance:** Delany–Bazley [RECALLED].
- **Wind and temperature gradients** cause refraction, upwind shadow zones and downwind enhancement
  [RECALLED]. Speed of sound: c = 331.3·√(1+T/273.15) m/s, which is 325.2 m/s at −10 °C and
  351.9 m/s at 35 °C [ESTIMATE].

### 2.6 Spatialisation

- **HRTF data and licences:**

| Dataset | Licence evidence | Use |
|---|---|---|
| CIPIC (UC Davis, 45 subjects incl. KEMAR) | "permission to reproduce and/or use … for any purpose – educational, research or commercial"; keep the copyright notice [READ, Steam Audio THIRDPARTY.md] | OK, permissive |
| SADIE (York), KU100 and KEMAR | Original set: Apache-2.0 [SNIPPET, York page]. Google's Resonance Audio repo ships `SADIE_hrtf_database/LICENSE` = Apache 2.0, with Subject_002, 48 kHz/24-bit, 256-tap HRIRs, 1555 files [READ, MEASURED]. Steam Audio ships `sadie_d1.sofa` [READ]. SADIE II licence: SOFA metadata "updated in v1.3/1.4", not read [SNIPPET] | **Recommended default** (Apache-2.0 NOTICE) |
| MIT KEMAR (Gardner & Martin 1994) | No licence text found; MIT copyright notices only [SNIPPET] | Do not ship until clarified |
| ARI (Austrian Academy of Sciences) | CC BY-SA 3.0 [SNIPPET] | Share-alike; avoid |
| HUTUBS (TU Berlin) | CC BY 4.0 [SNIPPET; source page not opened] | Verify first |
| SONICOM (extended, 300 subjects) | MIT, per a snippet of the paper [SNIPPET]; abstract read [READ] | Candidate for opt-in personal sets |

  Resonance Audio's MATLAB tools refer to SADIE subject 002. That subject 002 is the KU100 is
  [RECALLED] and has to be confirmed from the SOFA metadata.
- **Analytic heads:**
  - Brown & Duda (IEEE TSAP 6(5) 1998): Woodworth delay plus a one-pole/one-zero head-shadow filter
    whose zero moves with azimuth (α_min ≈ 0.1 at θ ≈ 150°), plus pinna echoes [SNIPPET, details
    RECALLED].
  - Romblom & Bahu (AES 2018) revised the shadow filter [SNIPPET].
  - Near-field ILD from a spherical-head model: Duda & Martens 1998 [RECALLED].
  - These models give plausible lateralisation but weak elevation and front/back cues, because they
    carry no measured pinna information.
- **Ambisonics** (Gerzon 1973 [READ citation in PDC 2018]). Binaural decoding at low orders benefits
  from magnitude-least-squares (MagLS) SH-domain HRTF filters (Schörkhuber, Zaunschirm, Höldrich
  2018) [RECALLED]. **VBAP** (Pulkki 1997) [RECALLED] covers arbitrary speaker layouts.

### 2.7 Runtime and output

- **Real-time discipline:** no allocation, locks, I/O or unbounded loops in the callback (Bencina,
  "Time waits for nothing", 2011) [RECALLED]. Steam Audio passes simulation results to rendering
  through a `triple_buffer.h` [READ file listing].
- **Loudness:**
  - EBU R128: −23 LUFS target and −1 dBTP maximum. BS.1770 gating uses −70 LUFS absolute and −10 LU
    relative thresholds [READ, Wikipedia].
  - PlayStation recommends −24 LUFS ±2 LU integrated over at least 30 minutes for console titles
    [SNIPPET, Audiokinetic].
- **`cpal` 0.18.2** (Apache-2.0, published 2026-08-16) [READ crates.io API]:
  - Linux: needs `alsa` → `alsa-sys` (pkg-config and libasound headers at build time).
  - Windows: needs `windows` 0.62 (proc-macro crates `windows-implement` and `windows-interface`,
    which pull in `syn`).
  - macOS: needs `coreaudio-rs` plus seven `objc2*` crates, `block2` and `dispatch2`.
  - Unique crate counts including cpal, from `cargo tree`: Linux 8, Windows 17, macOS 15 [MEASURED].
  - Optional features add `pipewire`, `pulseaudio`, `jack` and `asio-sys`.
- **`windows-sys` 0.61.2** with the audio, COM and threading features is 2 crates (`windows-sys`,
  `windows-link`) with no proc-macros [MEASURED, cargo tree].
- On Linux, PipeWire and PulseAudio both expose ALSA-compatible devices through plugins [RECALLED].
  `libasound.so.2` was present in this container but its development headers were not [MEASURED].

---

## 3. Quantitative analysis

### 3.0 Prototype and measurement context

- **Prototypes (scratch, not committed):**
  - `/tmp/claude-0/s/285910156668/scratchpad/proto-audio-prop/rs/`: Rust, std only, release build
    with `lto=thin`, `codegen-units=1`, baseline x86-64 target (SSE2).
  - `/tmp/claude-0/s/285910156668/scratchpad/proto-audio-prop/py/`: Python 3 + numpy analysis.
- **Command:** `OUTDIR=out ./target/release/proto_audio_prop all` (log `results_all.jsonl`), then
  `python3 -I py/fdn_analysis.py rs/out` and `python3 -I py/geq_t30.py rs/out`.
- **Machine:** the 4-core Intel Xeon @ 2.30 GHz cloud container (AVX-512, 15 GB), rustc 1.97.0, repo
  HEAD `eee00367`, run on 2026-12-15.
- **Noise caveat:** other agents were running at the same time. Single-thread timings varied about
  ±20% between runs, and 4-thread throughput varied 2× (for example 5.7 vs 11.9 M ray segments/s).
  Ranges over runs are quoted. Treat multi-thread figures as unreliable.
- **Prototype correctness checks:**
  - The two-level DDA agreed with a brute-force marching reference on 3000/3000 random rays.
  - FDN delay lengths are all prime.
  - The FDN re-rendered bit-identically.

### 3.1 Why wave solvers cannot be the base system

Real-time cell-update rate for a 20×20×10 m room, Δt at the 3D Courant limit [ESTIMATE, python
`analysis.py`]:

| Scheme | f_max | Δx | cells | updates/s needed |
|---|---|---|---|---|
| FDTD, 10 ppw | 500 Hz | 6.9 cm | 1.2·10⁷ | 1.1·10¹¹ |
| FDTD, 10 ppw | 1 kHz | 3.4 cm | 9.9·10⁷ | 1.7·10¹² |
| FDTD, 5 ppw | 1 kHz | 6.9 cm | 1.2·10⁷ | 1.1·10¹¹ |
| ARD, 2.67 ppw | 1 kHz | 12.9 cm | 1.9·10⁶ | 8.7·10⁹ (+ DCT and interface cost) |
| FDTD, 10 ppw | 20 kHz | 0.2 cm | 7.9·10¹¹ | 2.8·10¹⁷ |

- **Measured:** a 7-point SLF FDTD (f32, 192³) runs at **0.77–0.97·10⁹ cell-updates/s on one
  thread** and 2.4–4.5·10⁹ on 4 threads [MEASURED, noisy].
- Even 500 Hz full-room FDTD needs about 25–45× all four cores, depending on which 4-thread run is
  used.
- A Planeverb-sized 2D tick costs about 2.1·10⁶ updates ((25/0.356)² cells × 1443.75 × 0.30 s)
  [ESTIMATE]. That is trivial.
- A listener-centred **3D** 275 Hz box of 24×24×12 m costs 7.7·10⁷ updates per tick, or 0.77·10⁹/s at
  10 Hz. That is about one core [ESTIMATE]. It is feasible only on the high tier and only gives
  information below about 275 Hz.

### 3.2 Air absorption (ISO 9613-1 formula, dB/km, octave bands 63 Hz – 8 kHz) [ESTIMATE from formula]

| Conditions | 63 | 125 | 250 | 500 | 1k | 2k | 4k | 8k |
|---|---|---|---|---|---|---|---|---|
| 20 °C, 50% | 0.12 | 0.45 | 1.32 | 2.73 | 4.67 | 9.86 | 29.4 | 103.9 |
| 20 °C, 70% | 0.09 | 0.34 | 1.13 | 2.80 | 4.98 | 9.02 | 22.9 | 76.6 |
| 10 °C, 70% | 0.12 | 0.41 | 1.04 | 1.93 | 3.66 | 9.66 | 32.8 | 116.9 |
| 15 °C, 20% | 0.27 | 0.65 | 1.22 | 2.70 | 8.17 | 28.2 | 88.8 | 201.8 |

- At 20 °C and 50% RH, air absorption removes 6 dB at 8 kHz after **57 m**, at 4 kHz after 202 m, and
  at 1 kHz after 1.29 km [ESTIMATE]. It is the dominant "distance" cue beyond about 50 m and must be
  per-octave. A single band is not enough.
- Steam Audio's defaults correspond to 1.7, 14.8 and 158 dB/km. ISO values at the geometric band
  centres (126 Hz, 2.53 kHz, 13.3 kHz) are 0.45, 13.9 and 264 dB/km [ESTIMATE]. The mid band
  matches; three bands are too coarse for the top octave.

### 3.3 Transmission through destructible material [ESTIMATE; mass law RECALLED]

Field-incidence mass law: TL ≈ 20·lg(f·m″) − 47 dB, with m″ the mass per area. Densities are
[RECALLED].

| Wall | m″ (kg/m²) | TL 125 Hz | TL 1 kHz | TL 4 kHz |
|---|---|---|---|---|
| Wood 2 cm | 10 | 14.9 | 33.0 | 45.0 |
| Glass 6 mm | 15 | 18.5 | 36.5 | 48.6 |
| Steel 5 mm | 39 | 26.8 | 44.9 | 56.9 |
| Concrete 10 cm | 230 | 42.2 | 60.2 | 72.3 |
| Stone or brick 20 cm | 400 | 47.0 | 65.0 | 77.1 |

- These are upper bounds. Coincidence dips and flanking reduce real values, so cap TL at about 60 dB.
- **Cracks dominate.** Composite τ = p + (1−p)·τ_wall, where p is the open area fraction. With 1% open
  area, TL ≤ 20.0 dB *whatever* the wall. With 0.1%, TL ≤ 30 dB [ESTIMATE].
- Consequence for voxels: once a wall cracks, sound leaks through the cracks, not through the solid.
  The air graph (§4.3) captures holes bigger than about 10 cm. Smaller cracks have to be carried as
  **porosity** in the acoustic attribute plane. Otherwise thin cracks disappear at the 10 cm LOD and
  the wall stays falsely soundproof.

### 3.4 Diffraction magnitude [ESTIMATE, Maekawa form 10·lg(3+20N), N = 2δ/λ, RECALLED]

| Path detour δ | 125 Hz | 500 Hz | 1 kHz | 4 kHz | 8 kHz |
|---|---|---|---|---|---|
| 0.05 m | 5.7 dB | 7.7 | 9.5 | 14.2 | 17.0 |
| 0.2 m | 7.7 | 11.7 | 14.2 | 19.8 | 22.8 |
| 1.0 m | 12.5 | 17.9 | 20.8 | 26.7 | 29.7 |

- Even a 5 cm detour (a debris lump) gives a 5–17 dB low-pass tilt. This is the main cue that a sound
  is "around the corner".
- The barrier term depends on the detour δ = L − d, not on L. A small relative error in L therefore
  becomes a larger relative error ε in δ, and the level error is 10·lg((3+20N(1+ε))/(3+20N)).
  - In the §3.6 scenes the direct distance is d = 6.4 m.
  - Wall end: the +1.3% length error is a +3.5% detour error (δ = 3.92 m). That costs at most 0.14 dB
    of extra barrier loss (63–125 Hz; higher bands sit at the 20 dB cap), plus 0.11 dB of spreading.
  - Small hole: the +2.2% length error is a +14.3% detour error (δ = 1.18 m). That costs 0.44–0.58 dB
    of barrier loss in uncapped bands, plus 0.19 dB of spreading [ESTIMATE].
  - The worst case, about 0.77 dB, is below the 1 dB loudness tolerance of §2.4 but is not negligible.
    Test T7 must check it against a reference.

### 3.5 Reverb estimation from voxel rays [MEASURED]

Setup:

- 10×8×4 m box at 10 cm voxels with 20 cm walls; listener at (3.1, 2.7, 1.7) m.
- Estimator: N listener rays × 4 Lambertian bounces, Eyring from l̄ and ā. The first segment is
  excluded from l̄. Escaping rays count as α = 1.
- Truth: a 20 000-ray energy-decay simulation with the same geometry and reflection law, T30 fit.
- 60 trials per N.

| Case | Sabine | Eyring | Ray-decay truth | Estimator @ N=1024 (bias, rel. SD) | rel. SD @ 64 / 256 / 4096 |
|---|---|---|---|---|---|
| uniform α=0.10 | 1.695 s | 1.609 | 1.647 | 1.656 (+0.5%, 1.1%) | 4.4% / 2.2% / 0.6% |
| uniform α=0.30 | 0.565 | 0.475 | 0.511 | 0.489 (−4.2%, 1.1%) | 4.4% / 2.2% / 0.6% |
| floor 0.6, ceiling 0.3, walls 0.05 | 0.651 | 0.562 | 0.578 | 0.553 (−4.2%, 1.7%) | 7.1% / 3.1% / 0.8% |
| walls 0.05 + 2×2 m hole to outside | 2.712 | 2.626 | 2.704 | 2.900 (+7.2%, 2.8%) | 10% / 6.3% / 1.5% |

- Measured mean free path: 4.31–4.33 m against the analytic 4V/S = 4.21 m (+2.8%, because only 4
  bounces are traced from one point).
- **Cost:** 0.288–0.294 µs per ray segment on one thread, in a 51.2×51.2×12.8 m multi-storey building
  with doors, stair holes and rubble. That is 33.5 M voxels in 4.2 MB of occupancy, using a two-level
  (4³-block and voxel) DDA [MEASURED].
- 1024 × 4 segments = 1.2 ms per update, which is 1.2% of a core at 10 Hz.
- **Volume** from 4π/3·E[r³] of first-hit distances: at N=1024 it gives 320.5 m³ against the true
  320 m³, with 4.3% SD. In a corner position the SD rises to 10.7%. The 1σ error in 10·lg V is 0.18 dB
  from the central position and 0.44 dB from the corner [MEASURED, numpy]. This is valid for star-shaped spaces only. Non-convex spaces are underestimated,
  which is the same limitation as the l̄ estimate.

### 3.6 Air graph and diffracted paths [MEASURED]

Two analytic test scenes at 12.8×12.8×3.2 m: a wall end with two vertical edges, and a 0.4×0.4 m hole
in a 20 cm wall.

| Scene | True geodesic | Graph (centroids) | + greedy LOS pull | + 4 relaxation passes | LOS queries |
|---|---|---|---|---|---|
| Wall end | 10.322 m | 15.692 (+52%) | 11.261 (+9.1%) | 10.460 (+1.3%) | 215 |
| Small hole | 7.579 m | 10.978 (+45%) | 7.748 (+2.2%) | 7.748 (+2.2%) | 209 |

The raw graph is useless for delay and attenuation (+45–52%). String pulling is mandatory. Relaxation
does not improve the hole case, because the vertex cannot slide along the aperture edge with a
straight-line search. That is a known limitation. Here it is worth 0.19 dB of spreading loss, 0.49 ms
of delay and up to 0.58 dB of barrier loss (§3.4).

On the 51.2×51.2×12.8 m building (0.8 m cells, 10 cm voxels):

| Quantity | Value |
|---|---|
| Nodes, edges | 65 537 nodes, 168 267 edges |
| Full build | 0.54–0.70 s, single thread (one-time; parallel per cell) |
| Rebuild one 8³ cell after an edit | 6.9–10.3 µs |
| Listener Dijkstra (all nodes) | 5.0–6.3 ms |
| String pull of 32 random sources (2 relax passes, mean 44 path nodes) | 2.3–2.9 ms, 14 916 LOS queries |

- Memory [ESTIMATE]: 12 B centroid + about 2.6 edges × 2 × 8 B ≈ 54 B per node, about 3.5 MB.
  Dijkstra arrays add 0.5 MB.
- The prototype also keeps a `u16` label per voxel (67 MB) for convenience. A production version keeps
  labels per cell only.
- Dijkstra scales roughly linearly with node count. A 100×100×40 m domain (781 k cells) would take
  about 75 ms [ESTIMATE], so the domain must be bounded or hierarchical (§4.3).
- 26-neighbour grid paths would still carry up to 12.8% length error in 3D, and 8-neighbour paths
  8.2% in 2D [ESTIMATE, exhaustive search]. Finer graph connectivity does not remove the need for LOS
  straightening.

### 3.7 Late-reverb FDN accuracy and cost [MEASURED]

- **Common configuration:** 16 lines, prime delays 557–2341 samples (11.6–48.8 ms, sum 20 158),
  Hadamard/4 matrix, 4 input allpasses. T30 per octave from octave-filtered Schroeder curves, −5 to
  −35 dB fit.
- **(A) 3 bands, first-order shelves** at 500 Hz and 2.83 kHz (hall target 2.5 / 2.0 / 1.0 s):
  - Octave errors: −1.2% at 125 Hz, −4.7% at 250 Hz, −6% at 1 kHz, **−23.5% at 2 kHz, +20.7% at
    4 kHz**, +4.6% at 8 kHz.
  - Room target 0.6 / 0.5 / 0.35 s: −14% at 2 kHz and +10% at 4 kHz.
  - Cost: 55 ns per sample (0.27% of a core).
- **(B) 10 peaking bells, no shelves:** 63 Hz T30 came out **4× to 175× too long**. A bell has 0 dB
  gain at DC, so the loop gain at DC is exactly 1 and the near-DC mode never decays. f32 and f64
  direct forms and an f32 SVF all behaved the same, so this is structural, not rounding.
- **(C) Recommended: low shelf at 44 Hz, 8 bells at 62.5 Hz–8 kHz (Q = 0.7), high shelf at
  11.3 kHz.** Gains are least-squares fitted to the target dB at 20 Hz, the 10 band centres and
  20 kHz. Octave T30 errors (63 Hz…8 kHz):

| Target | Errors per octave (63 Hz … 8 kHz) | Max abs error |
|---|---|---|
| Hall | +1.7, +0.6, +0.4, +1.4, +1.8, +1.2, +8.3, +0.6% | 8.3% |
| Stone hall (3.2–0.5 s) | +0.7, −0.2, +0.5, +0.1, +0.1, +0.3, +4.0, +10.1% | 10.1% |
| Room | +14.3, 0.0, +1.7, −4.2, +6.4, −4.1, +1.9, +2.7% | 14.3% |

- In (C), the 8% and 10% outliers sit where the target halves within one octave. An octave T30 is
  then pulled toward the longer decay inside the band. The room's 63 Hz value rests on only about 19
  modes in that octave.
- (C) cost: 235–262 ns per sample, i.e. 1.1–1.3% of a core per FDN instance (f32 DF-II-T; f64 costs
  2.1×).
- Echo density (NED ≥ 0.9) is reached at 70–75 ms with the allpasses and 115 ms without them. That is
  slow for small rooms (see R4).

### 3.8 Per-voice rendering cost [MEASURED, ns per voice per output sample, 256-frame blocks]

The front end is a 4-point cubic-Lagrange fractional delay (Doppler and propagation delay), 3
biquads and a gain ramp.

| Chain | Baseline x86-64 | `target-cpu=native` | Voices per 10% of a core |
|---|---|---|---|
| Front end only | 12.8–15.0 | 11.7–11.9 | ~150 |
| + HRTF FIR 64 taps × 2 ears | 24.8–24.9 | 23.3–23.7 | 84 |
| + FIR 64 during HRIR crossfade (2 FIR pairs) | 36.2–37.3 | 34.3 | 56 |
| + FIR 128 / crossfading | 33.0–42.9 / 53.2–70.0 | 31 / 48 | 30 (crossfading) |
| + FIR 256 / crossfading | 51.3–53.3 / 88.4–89.1 | 44 / 73 | 23 (crossfading) |
| + ambisonic encode, order 1 / order 3 | 13.7–14.2 / 19.8–20.8 | – / 19.0–19.6 | 100 (order 3) |

- A scalar-order FIR reduction is 2.4–3× slower (59 ns and 99 ns for 64 and 128 taps). Use 8
  independent accumulators, which lets LLVM vectorise without fast-math [MEASURED].
- One 3rd-order ambisonic-to-binaural decoder (2 ears × 16 SH channels × 256 taps = 8192 MAC per
  sample) costs about 2.9% of a core in the time domain [ESTIMATE from the measured 13.4 GMAC/s of the
  FIR-256 row].
- **HRIR truncation** (SADIE subject 002, 0° and 90° azimuth, minimum-phase via cepstrum; max |dB
  error| over 100 Hz–16 kHz):

| Taps | 32 | 48 | 64 | 96 | 128 |
|---|---|---|---|---|---|
| Max error (dB) | 1.4–5.7 | 0.9–1.6 | 0.7–1.3 | 0.5–1.2 | 0.32–0.41 |

  - The raw HRIRs are 256 taps.
  - The 90° pair has a 30-sample onset difference and a broadband cross-correlation lag of 39 samples
    (812 µs) [MEASURED]. The ITD must be a separate fractional delay.
- **Cubic-Lagrange Doppler interpolation** at fractional position 0.5 loses −0.53 dB at 10 kHz,
  −2.53 dB at 15 kHz and −8.4 dB at 20 kHz [MEASURED, numpy]. The loss varies with the fractional
  position, so a moving source gets modulated high-frequency loss (R5).
- **Approach-speed headroom:** at 50 m/s approach, content at 20 kHz moves to 23.4 kHz, still below
  Nyquist. At 100 m/s it reaches 28.2 kHz and aliases [ESTIMATE].

### 3.9 Budget derivation (per tier, §1 table) [ESTIMATE from §3.5–3.8 single-thread figures]

All terms use the slowest measured value of each range. Percentages are of one core at 48 kHz.

**Render:**

| Term | Low | Mid | High |
|---|---|---|---|
| L0 voices | 24 × 37 ns (HRTF-64, crossfading) = 4.3% | 32 × 70 ns (HRTF-128, crossfading) = 10.8% | 64 × 70 ns = 21.5% |
| L1 voices | 64 × 14 ns (ambisonic O1) = 4.3% | 128 × 20.7 ns (ambisonic O3) = 12.7% | 256 × 20.7 ns = 25.4% |
| FDNs at 262 ns each | 2 = 2.5% | 3 = 3.8% | 4 = 5.0% |
| Ambisonic decoder, ER taps, limiter | 1.5% | 2.9% + 1.5% | 2.9% + 2.0% |
| **Computed total** | **12.6%** | **31.7%** | **56.8%** |
| **Budget with 1.5× margin** | **19%** | **48%** | **85%** |

**Propagation (Dijkstra 6.3 ms, listener rays 1.2 ms, string pulling about 0.09 ms per source):**

| Term | Low @ 10 Hz | Mid @ 20 Hz | High @ 30 Hz |
|---|---|---|---|
| Dijkstra | 6.3% | 12.6% | 18.9% |
| Listener rays | 1.2% | 2.4% | 3.6% |
| String pulling | 32 sources, 2.9 ms → 2.9% | 64 sources → 11.6% | 128 sources → 34.8% |
| ER, transmission and reverb-zone rays | 0.5% | about 1% | about 1.7% |
| **Computed total** | **10.9%** | **27.6%** | **59%** |

- The high-tier figures assume the same 65 k-node domain. A larger domain scales the Dijkstra term
  roughly linearly.
- If the mid or high totals are too high, the first lever is to re-pull only paths whose node chain
  changed, rather than every source every tick.
- These are figures from this 2.3 GHz Xeon. Benchmark B-AUDIO-1 (§6) must re-measure on representative
  4-core and 6-core desktop parts before the tier numbers become acceptance criteria.

---

## 4. Recommended design

### 4.1 Acoustic geometry (no copy of the world)

- **Read the engine's LOD-2 occupancy (10 cm) through the read-only snapshot interface of report 01**,
  with its epoch-versioned bricks and `u64` per 4³ block. The audio worker traverses it with the same
  hierarchical masks.
- **Acoustic reduction rule (requirement on report 01's LOD builder).** A 10 cm voxel is *acoustically
  solid* if its 4³ children block at least one axis completely, meaning no fully empty child column
  along that axis. Majority voting would erase 2.5 cm sheet metal and glass. Rods and rubble with
  through-gaps stay open. The rule must be decided together with the voxel-representation owner, with
  a test that a 1-voxel (2.5 cm) wall stays sound-tight at LOD 2.
- **Acoustic attribute plane, one entry per 20 cm brick** (about 4 B):
  - dominant acoustic material class (8 bits);
  - porosity, the open-column fraction (4 bits);
  - mass per area along each axis (3 × 6-bit log scale).
- **Material table:** per material, density, octave-band absorption α(f) (8 bands), a scattering
  coefficient, and an optional TL override. Values must come from published tables with citations.
  None are invented here.

### 4.2 Update loop and latency

- The propagation job runs on the engine job system at 10 / 20 / 30 Hz (low / mid / high tier) on
  the latest snapshot.
- It produces a `PropagationFrame`: per-source path parameters, listener reverb zones and
  early-reflection patches. The frame is published through a triple buffer.
- The audio thread reads the newest frame at a render-quantum boundary and interpolates parameters
  per sample over 20–50 ms. One-pole smoothing applies to gains and filter targets. Delays are never
  slewed when the path topology switches (R1).
- End-to-end parameter latency is one tick plus smoothing, about 60–130 ms. That matches Planeverb's
  roughly 100 ms against the 70 ms threshold. Raise the tick rate if tests show lag.
- **Determinism boundary.** Audio results never feed simulation. NPC hearing that affects gameplay
  must run its *own* deterministic query (for example a Dijkstra on the simulation thread with fixed
  ordering), not read the asynchronous audio output.

### 4.3 Air graph and pathing

- **Nodes:** the 6-connected air components inside each 0.8 m cell (8³ LOD-2 voxels, aligned to half
  chunks). Each node stores a centroid. **Edges** join components of face-adjacent cells that share
  air across the face. The edge also stores the open face area, which drives the aperture term.
- **Incremental update.** Engine edit events supply a dirty-brick list. The cells touching those
  bricks are re-labelled (about 10 µs each [MEASURED]), and their edges are rebuilt. A 2 m³ blast
  touches about 30 cells, so about 0.3 ms.
- **Search:**
  - Each tick, run one Dijkstra rooted at the listener's node, using integer millimetre weights and
    tie-breaks by node index. This gives a path length to every node at once.
  - Bound it to a listener-centred domain (low tier: 48×48×24 m).
  - Beyond that, use a 1.6 m chunk-level graph with 8× fewer nodes, and fall back to straight-line
    outdoor propagation with heightmap occlusion.
- **Per audible source:**
  - Reconstruct the parent chain, then do greedy LOS string pulling plus 2–4 relaxation passes on the
    fine grid.
  - Output: path length L, the polyline vertices (diffraction points), the apparent direction (first
    segment from the listener), and the minimum aperture area.
  - Keep the best two topologically distinct paths for sources in the top-priority set. This gives
    smooth transitions and models a source heard through two doors.
- **Direct-through-solid path.** A DDA ray from source to listener accumulates, per material, the
  traversed thickness × density, giving m″. Mass-law TL per octave is capped at 60 dB. Porosity gives
  composite τ (§3.3).

### 4.4 Path attenuation model (per octave, 8 bands, computed as one AVX `f32x8`)

- **Diffracted path:** g = spreading(L) · air(L, T, RH) · Π_vertices barrier(δ_v, λ) · aperture(A_min, λ).
  - spreading(L) = 1/max(L, r_src), the same law as Steam Audio [READ].
  - air comes from ISO 9613-1 using world temperature and humidity.
  - barrier is the ISO 9613-2 form 10·lg(3+20·N) per vertex, with a local detour δ_v. It is capped at
    20 dB for one edge and 25 dB for multiple edges [RECALLED].
  - aperture applies when a hole is smaller than the wavelength. The model is to be fitted against
    BTM or wave references in test T7.
- **Transmitted path:** g_t = spreading(|S−L|) · air · τ(f).
- **Combination and direction:** total energy is g_d² + g_t². Direction is the energy-weighted path
  directions. Both paths are rendered as separate taps only when their delays differ by more than
  1 ms.
- **Rendering of the 8-band gains:** fit them each tick with 3 biquads (low shelf at 250 Hz, peak at
  1 kHz, high shelf at 4 kHz) by least squares in dB, on the worker thread. Filters are SVF
  (trapezoidal) form because it behaves better under coefficient modulation [RECALLED]. Test T6 checks
  the fit error.

### 4.5 Early reflections

- Take the listener rays (§4.6) and keep the first-order hit points.
- Cluster them by direction (for example 12 cones) into reflector patches. Each patch keeps mean
  position, normal, area weight and material.
- Per high-priority source, check LOS source→patch and patch→listener (≤ 12 rays). That gives:
  - delay = (|S−P| + |P−L|)/c;
  - gain from spreading, a Lambert/specular mix and the patch absorption;
  - direction = P − L.
- Render the taps as a 12-tap delay with a one-pole tone filter per tap, ambisonic-encoded at order 3,
  shared by all sources of the zone.
- Updates follow destruction immediately. Delays are crossfaded, never slewed.

### 4.6 Reverberation zones

- **Listener zone** each tick:
  - 1024 rays (low tier 512) × 4 diffuse bounces → l̄, ā per octave, V via 4π/3·E[r³], and the escape
    fraction.
  - Per-octave T60 = 13.82·l̄/(c·(−ln(1−ā(f)) + m(f)·l̄)). Here m(f) = α(f)/4.343 is the ISO 9613-1
    air attenuation α (dB/m) as an energy coefficient in 1/m. This is Eyring's 4mV term rewritten with
    S = 4V/l̄; for V = 320 m³, S = 304 m², ā = 0.1, m = 0.001 it gives 1.548 s against 1.547 s from
    the V/S form [ESTIMATE].
  - Reverberant level ∝ 4/A with A = (4V/l̄)·(−ln(1−ā)).
  - Smoothing: exponential, τ = 0.3–0.5 s, which brings jitter below 1% and so below the 5% JND.
- **Source zones.** For sources whose path crosses an aperture smaller than about 2 m², trace 256 rays
  from the source at 2–5 Hz. Cluster sources into at most 2 (low tier) or 3 (high tier) extra FDN
  instances when their octave T60s agree within 10%. Spatialise the FDN output at the aperture
  direction. This is Wwise's "room reverb heard through the portal", derived automatically.
- **Outdoor:** if the escape fraction is above about 0.6, skip the FDN. Ray hits beyond 17 m (more
  than 50 ms of delay) become discrete echo taps, such as slap-back from cliffs.
- **Coefficient updates:** the FDN GEQ is recomputed from smoothed targets at 10–30 Hz. A change above
  15% in any band (a wall vanished) triggers a 300 ms crossfade to a fresh FDN instance instead of
  coefficient slewing.

### 4.7 Spatialisation

- **Headphones:**
  - L0 voices: min-phase HRIR (64 or 128 taps) + a fractional ITD delay. Directions are interpolated
    by crossfading two HRIR sets over one quantum, at most once per quantum.
  - L1 voices and all ER and reverb: 3rd-order ambisonics with a MagLS-designed SH→binaural decoder
    built from the same HRTF.
  - Near-field (< 1 m) ILD correction from a spherical-head model.
- **HRTF assets:**
  - The default SADIE KU100 is converted offline from SOFA to an engine binary format by a tool, with
    the Apache-2.0 NOTICE. CIPIC is the alternative.
  - Players may load personal SOFA files through the converter, so there is no HDF5 or netCDF
    dependency at runtime.
  - The data-free fallback is Brown–Duda.
- **Speakers:** VBAP for L0 voices on 2.0, 5.1 and 7.1 layouts; an AllRAD-style decoder for the
  ambisonic bed.
- **Doppler and propagation delay:** each voice has a delay line equal to path length / c. Use a
  16-tap windowed-sinc polyphase interpolator for L0 voices and cubic Lagrange for L1. Relative
  approach speed is clamped so that the pitch ratio stays ≤ 1.15. Supersonic projectiles are a
  synthesis-model problem.
- **Distant events:** impulsive events farther than about 230 m are *scheduled* with their arrival
  delay (an explosion 1 km away arrives 2.9 s later) instead of using a 2.9 s delay line. Per-voice
  rings are 2¹⁵ samples, which is 128 KiB per voice.

### 4.8 Runtime and OS layer

- **Threads:**
  - The OS callback thread renders directly: 48 kHz f32 internal, 128-frame quantum, running N quanta
    per device callback with a small FIFO when the device period is not a multiple of 128.
  - The game thread sends commands through SPSC ring buffers of fixed-size messages.
  - Propagation and synthesis-parameter jobs feed triple buffers.
  - Voices, delay lines and FDNs come from preallocated pools sized per tier.
  - Denormals: set FTZ/DAZ on the audio thread (x86 MXCSR; Rust's `_mm_setcsr` is deprecated in
    favour of inline asm [RECALLED]). Also add anti-denormal offsets in recursive filters. Test T12
    checks both.
- **Voice LOD:**
  - Audibility = source loudness × path gain × importance. The top-K voices are L0, the next are L1,
    the rest are virtual.
  - Hysteresis of 2 dB and 10–20 ms promotion fades.
- **Master bus:**
  - A dynamic-range ("HDR") mixer stage.
  - A true-peak limiter: 2 ms lookahead, 4× oversampled peak detector, 50–200 ms release, −1 dBTP
    ceiling.
  - A BS.1770 meter (offline in tests, optional live on a monitor thread).
- **Output backends** (crate `vox_audio_out`, trait `AudioOutput`):
  - `Null` and `WavFile`: the deterministic offline renderer, which runs propagation synchronously at
    tick boundaries. Used by CI.
  - `Alsa`: `dlopen` of `libasound.so.2` with function pointers, so there is no build-time
    dependency.
  - `Wasapi`: event-driven shared mode through `windows-sys`.
  - `CoreAudio`: an AUHAL / default-output AudioUnit through FFI.
  - `Cpal`: only behind a cargo feature, for bring-up.
  - Each backend is an `unsafe`-delimited module with `// SAFETY:` comments, per AGENTS rule 7.
  - Rough sizes: 400–1200 lines each [ESTIMATE, not measured].
  - Output resampling (for devices at 44.1 kHz) is an in-house polyphase SRC with a passband and
    stopband test.

### 4.9 Optional high-tier research: live low-frequency wave correction

- A listener-centred 3D grid (24×24×12 m, Δx = 0.36 m, 275 Hz) re-simulated at 5–10 Hz. It costs
  about one core [ESTIMATE §3.1].
- It would supply obstruction and reverb loudness below 275 Hz and calibrate the geometric
  diffraction model.
- Gate it behind benchmark B-AUDIO-3, and only after patent review (Planeverb IP note).

---

## 5. Quality risks and mitigations

| # | Risk: how it could still sound cheap or synthetic | Mitigation | Verified by |
|---|---|---|---|
| R1 | **Pops and pitch glitches when the path topology switches** (door opens, wall breaks): delay jumps, or slewed delays produce a chirp | Keep two paths; crossfade separate delay taps over 30–80 ms; never slew delay for topology changes; one-pole on gains | T5 |
| R2 | **Zipper noise** from block-rate gain and filter steps | Per-sample linear ramps; SVF filters for modulated EQ; parameter smoothing | T4 |
| R3 | **Metallic or fluttery FDN tail**: mutually prime but few delays, Hadamard periodicities | 16 lines, primes, input diffusers; optional slow (< 1 Hz, ±0.3 ms) delay modulation on 4 lines; human A/B listening | T2, T3, listening |
| R4 | **Grainy early tail in small rooms**: measured NED reaches 0.9 only at 70–75 ms | Scale FDN delays with l̄ (small rooms get short lines); ER taps fill 0–80 ms; add allpass stages; test NED against a mixing-time target that scales with room size | T3 |
| R5 | **Doppler high-frequency warble** from cubic Lagrange (−0.5 dB at 10 kHz, −8 dB at 20 kHz, varying with fractional position) | 16-tap windowed sinc for L0; clamp ratio; measure the modulation sidebands | T8 |
| R6 | **Reverb jitter or "breathing"** from stochastic ray estimates | 1024 rays (1.1% SD) + τ = 0.4 s smoothing; deterministic per-tick seeds; crossfade on large changes | T1 |
| R7 | **Over-quiet "wall hack" or over-leaky walls**: thin walls erased by LOD, cracks ignored | Acoustic reduction rule (§4.1); porosity plane; composite TL; test that a 2.5 cm wall at LOD 2 blocks | T6 |
| R8 | **Generic-HRTF front/back confusion and in-head localisation** | High-quality KU100 set, ER directionality, reverb; optional personal SOFA; never claim quality without a listening panel | T9, listening |
| R9 | **Stair-step spectra** from 3-band models (Steam Audio's 8–22 kHz band) | 8-octave computation and smooth 3-biquad fitted rendering | T6 |
| R10 | **Limiter pumping or distortion** masking a bad mix | HDR mix stage so the limiter rarely engages; meter gain reduction in tests | T11 |
| R11 | **Repetition**: identical propagation colouring for every event in the same spot | Propagation varies with exact positions (continuous δ, ER delays). Variation of the source itself belongs to the synthesis report | Listening |
| R12 | **Clicks at voice start, stop or virtualisation** | Mandatory 5–20 ms fades; reject zero-length envelopes | T4 |
| R13 | **Denormal CPU spikes** in silent tails, giving dropouts | FTZ/DAZ + offsets | T12 |
| R14 | **Patent exposure** (§1) | Counsel review before building §4.3 and §4.9 | Process |

---

## 6. Tests (objective, automated; plus required human listening)

All tests use the deterministic offline renderer and write `.wav` files under `docs/audio/` for review.

- **T1 Reverb estimator.**
  - Analytic boxes (uniform α 0.05–0.5, mixed α, one opening) against Eyring and against a
    20 000-ray decay reference.
  - Pass: bias within ±8% per octave and SD ≤ 2% at production ray counts.
  - Also: V-estimate error ≤ 5% for star-shaped rooms.
- **T2 FDN T60.**
  - Render IRs for 10 target sets, including steep tilts.
  - Pass: octave T30 error ≤ 10% (63 Hz ≤ 15%) and no band with more than 2× error.
  - A dedicated DC/near-DC check: energy below 30 Hz must decay at the 31.25 Hz band target. This
    catches the bells-only bug.
- **T3 Echo density and colouration.**
  - NED ≥ 0.9 by max(25 ms, 2·√V ms) when ER taps are included.
  - Spectral flatness of the 0.2–1.0 s tail within 3 dB in 1/3-octave bands after T60 compensation.
- **T4 Click and zipper detector.**
  - Sweep every parameter with steps (gain ±20 dB, EQ, path switch) on a 1 kHz sine and on noise.
  - Pass: no sample-to-sample jump above 4× the local RMS slope, and energy above 16 kHz from
    modulation ≤ −60 dB relative to the signal.
- **T5 Path switching.**
  - Scripted door opening and wall breach.
  - Pass: no discontinuity per T4; the output's instantaneous-frequency deviation stays ≤ 1% outside
    intended Doppler.
- **T6 Propagation physics.**
  - (a) Wall-end and hole scenes: path length within 3% of analytic, and the resulting per-octave
    spreading plus barrier level within 1 dB of the analytic-path level.
  - (b) A thin-wall LOD test: a 2.5 cm wall gives no air edge.
  - (c) Composite TL matches the formula within 0.5 dB.
  - (d) The 3-biquad fit of the 8-band gains is within 1.5 dB at octave centres for mass-law, ISO-air
    and barrier curves.
- **T7 Diffraction reference.**
  - Thin screen and wedge against a BTM implementation in the test crate (offline, f64).
  - Pass: octave levels within 3 dB for detours of 0.05–2 m. Tune the aperture term here.
- **T8 Doppler.**
  - A source at 10–50 m/s passing by.
  - Pass: measured pitch ratio within 0.2% of c/(c−v_r); interpolation sidebands ≤ −70 dB for L0.
- **T9 HRTF pipeline.**
  - Min-phase truncation error ≤ 1.5 dB (64 taps) and ≤ 0.5 dB (128 taps) on *all* directions.
  - ITD against Woodworth within 50 µs at 0–90° azimuth.
  - No crossfade discontinuity per T4.
- **T10 Air absorption.** The ISO 9613-1 implementation must reproduce the standard's table at
  documented T/RH points to ±0.1 dB/km. Get the table from the standard, not from memory.
- **T11 Loudness and limiter.**
  - An independent BS.1770-4 meter checks EBU Tech 3341 conformance signals.
  - Pass: limiter output true peak ≤ −1.0 dBTP on 10 min of worst-case material; a −6 dBFS sine
    below threshold is bit-identical (limiter transparent when idle).
- **T12 Real-time safety.**
  - A counting global allocator with a thread-local "in-callback" flag must report 0 allocations.
  - Callback time p99.9 ≤ 50% of the quantum at tier voice counts.
  - Subnormal scan of all filter states after 60 s of silence.
- **T13 Determinism.** Two offline renders of a 60 s scripted destruction scene are bit-identical.
  Hash the WAV.
- **Benchmarks:**
  - B-AUDIO-1: per-voice chain and FDN on target desktop CPUs.
  - B-AUDIO-2: air-graph build, edit and Dijkstra on report-01 world sizes.
  - B-AUDIO-3: live LF wave correction.
- **Human pass (required by rule 9).** Blind A/B of committed WAVs against reference recordings in
  similar spaces, rated by at least 3 listeners. Agents report only the objective results.

---

## 7. References

Tags: READ / SNIPPET / RECALLED as defined above.

1. Raghuvanshi, Narain, Lin. "Efficient and Accurate Sound Propagation Using Adaptive Rectangular Decomposition." IEEE TVCG 15(5), 2009. https://www.microsoft.com/en-us/research/wp-content/uploads/2016/10/8.pdf [READ]
2. Raghuvanshi, Snyder. "Parametric Wave Field Coding for Precomputed Sound Propagation." ACM TOG 33(4), 2014. https://www.microsoft.com/en-us/research/wp-content/uploads/2016/07/ParametricWaveField.pdf [READ]
3. Raghuvanshi, Snyder. "Parametric Directional Coding for Precomputed Sound Propagation." ACM TOG 37(4), 2018. https://www.microsoft.com/en-us/research/wp-content/uploads/2018/10/paramd.pdf [READ]
4. Rosen, Godin, Raghuvanshi. "Interactive Sound Propagation for Dynamic Scenes Using 2D Wave Simulation." CGF 39(8), SCA 2020. https://www.microsoft.com/en-us/research/uploads/prod/2020/08/Planeverb_CameraReady_wFonts.pdf [READ]; code https://github.com/GPUVerb/Planeverb [READ README]
5. Microsoft Project Acoustics docs https://learn.microsoft.com/en-us/gaming/acoustics/what-is-acoustics and PA 3.0 note https://developer.microsoft.com/en-us/games/articles/2022/08/project-acoustics-30-is-now-available/ [SNIPPET]
6. Valve Steam Audio source, Apache-2.0: https://github.com/ValveSoftware/steam-audio. Files read: `core/src/core/{bands,air_absorption,distance_attenuation,direct_simulator,reverb_estimator,energy_field,reverb_effect,hrtf_map}.cpp`, `path_finder.h`, `propagation_medium.h`, `core/THIRDPARTY.md` [READ]
7. Google Resonance Audio, Apache-2.0: https://github.com/resonance-audio/resonance-audio. `third_party/SADIE_hrtf_database/LICENSE`, Subject_002 WAVs [READ]
8. Schissler, Mehra, Manocha. "High-Order Diffraction and Diffuse Reflections for Interactive Sound Propagation in Large Environments." ACM TOG 33(4), 2014. https://gamma.cs.unc.edu/HIGHDIFF/ [SNIPPET]
9. Schissler, Manocha. "Interactive Sound Propagation and Rendering for Large Multi-Source Scenes." ACM TOG. https://gamma.cs.unc.edu/MULTISOURCE/paper.pdf [SNIPPET]
10. Dion. "Game Design Deep Dive: Dynamic audio in destructible levels in Rainbow Six Siege." https://www.gamedeveloper.com/design/game-design-deep-dive-dynamic-audio-in-destructible-levels-in-i-rainbow-six-siege-i- [SNIPPET]; PC Gamer on the rebuild https://www.pcgamer.com/ubisoft-will-rebuild-how-sound-works-in-rainbow-six-siege [SNIPPET]
11. Audiokinetic. Rooms and portals: https://www.audiokinetic.com/en/blog/rooms-and-portals-with-wwise-spatial-audio; transmission loss: https://www.audiokinetic.com/en/blog/transmission-loss-practical-application-in-unreal/ [SNIPPET]
12. Sound Physics Remastered (GPL-3.0): https://github.com/henkelmax/sound-physics-remastered. `SoundPhysicsConfig.java`, `SoundPhysics.java` [READ]
13. US 9,937,422 B2, "Voxel-based, real-time acoustic adjustment" (Microsoft Technology Licensing). https://patents.google.com/patent/US9937422 [SNIPPET]; US 10,293,259 https://patents.google.com/patent/US10293259 [SNIPPET]
14. SADIE database pages: https://www.york.ac.uk/sadie-project/database.html and https://www.york.ac.uk/sadie-project/database_old.html [SNIPPET]
15. CIPIC HRTF database, licence text as reproduced in ref. 6 `core/THIRDPARTY.md` [READ]; Algazi et al., WASPAA 2001 https://www.ece.ucdavis.edu/cipic/wp-content/uploads/sites/12/2015/04/cipic_WASSAP_2001_143.pdf [SNIPPET]
16. MIT KEMAR documentation https://sound.media.mit.edu/resources/KEMAR/hrtfdoc.txt [SNIPPET; no licence found]
17. ARI HRTF database https://projects.ari.oeaw.ac.at/research/experimental_audiology/hrtf/database/hrtfItEARI.html [SNIPPET]
18. Extended SONICOM HRTF dataset, arXiv:2507.05053 https://arxiv.org/abs/2507.05053 [READ abstract; licence SNIPPET]
19. Brown, Duda. "A Structural Model for Binaural Sound Synthesis." IEEE TSAP 6(5):476–488, 1998. https://dblp.uni-trier.de/rec/journals/taslp/BrownD98.html [SNIPPET]; Romblom & Bahu, AES 2018 https://www.aes.org/e-lib/browse.cfm?elib=19696 [SNIPPET]
20. EBU R 128 summary https://en.wikipedia.org/wiki/EBU_R_128 [READ]; ITU-R BS.1770-5 https://www.itu.int/dms_pubrec/itu-r/rec/bs/R-REC-BS.1770-5-202311-I!!MSW-E.docx [SNIPPET]
21. Audiokinetic, "Mastering a game with Wwise, part 1" (PlayStation −24 LUFS) https://audiokinetic.com/en/mastering-a-game-with-wwise-part1 [SNIPPET]
22. `cpal` https://crates.io/crates/cpal and `windows-sys` https://crates.io/crates/windows-sys (crates.io API, `cargo tree`) [READ, MEASURED]
23. ISO 9613-1:1993 scope https://www.iso.org/standard/17426.html [SNIPPET]; formula and ISO 9613-2 tables [RECALLED, see T10]
24. Brungart et al. "The interaction between head-tracker latency, source duration, and response time in the localization of virtual sound sources." ICAD 2004 (cited in ref. 4) [READ citation]
25. Jot, Chaigne. "Digital delay networks for designing artificial reverberators." AES 90th Conv., 1991 [RECALLED]
26. Schlecht, Habets. "Accurate reverberation time control in feedback delay networks." DAFx 2017 [RECALLED]; Välimäki, Liski. "Accurate cascade graphic equalizer." IEEE SPL 24(2), 2017 [RECALLED]
27. Abel, Huang. "A simple, robust measure of reverberation echo density." AES 121st Conv., 2006 [RECALLED]
28. Tsingos, Funkhouser, Ngan, Carlbom. "Modeling acoustics in virtual environments using the uniform theory of diffraction." SIGGRAPH 2001 [RECALLED]; Svensson, Fred, Vanderkooy. "An analytic secondary source model of edge diffraction impulse responses." JASA 106(5), 1999 [RECALLED]
29. Kuttruff. *Room Acoustics* (mean free path, Eyring) [RECALLED]; Maekawa. "Noise reduction by screens." Applied Acoustics 1, 1968 [RECALLED]; Delany, Bazley. Applied Acoustics 3, 1970 [RECALLED]
30. Pulkki. "Virtual sound source positioning using vector base amplitude panning." JAES 45(6), 1997 [RECALLED]; Schörkhuber, Zaunschirm, Höldrich. "Binaural rendering of Ambisonic signals via magnitude least squares." DAGA 2018 [RECALLED]
31. Duda, Martens. "Range dependence of the response of a spherical head model." JASA 104(5), 1998 [RECALLED]; Kulkarni, Isabelle, Colburn. "Sensitivity of human subjects to head-related transfer-function phase spectra." JASA 105(5), 1999 [RECALLED]
32. Bencina. "Real-time audio programming 101: time waits for nothing." 2011 http://www.rossbencina.com/code/real-time-audio-programming-101-time-waits-for-nothing [RECALLED]
33. Amanatides, Woo. "A fast voxel traversal algorithm for ray tracing." Eurographics 1987 [RECALLED]; Checchi, "Minecraft visibility / cave culling" (per-chunk face connectivity by flood fill), 2014 https://tomcc.github.io/2014/08/31/visibility-1.html [RECALLED]
34. Report 01, `docs/research/01-voxel-representation.md` (2.5 cm voxels, 8³ bricks with `u64` per 4³ block, 64³ chunks, LOD clipmaps) [READ]
