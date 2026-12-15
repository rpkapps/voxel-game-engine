# Critique: audio realism, and the final audio architecture recommendation

Phase-1 cross-critique of reports 08 (synthesis), 09 (propagation and runtime) and 10 (audio QA).
Date: 2026-12-15. Repo HEAD while writing: `21501fd` (report 10 has 16 uncommitted lines in the
working tree; I read the working-tree version).

Role: audio realism critic and final recommender. The question I was asked to attack is the owner's
standing requirement (AGENTS.md rule 9): sounds must be high quality and must **not** sound like
cheap procedural audio or AI-generated SFX. For each part of the proposed design I ask where it
would still sound cheap, plinky, metallic, gamey, repetitive or "synthetic", which claims are
unsupported, and which costs are underestimated. The last part (§8) is the final architecture.

**Evidence legend** (same as reports 01–10):

- **[READ]**: I read the source in this session (full text, or the part cited).
- **[SNIPPET]**: I saw only a search-engine snippet, an abstract, or another report's summary.
- **[RECALLED]**: from memory, not verified here. Check it before it drives a decision.
- **[MEASURED]**: produced by my throwaway prototypes (§2) on this machine.
- **[DERIVED]**: analytic derivation, shown and checked numerically.
- **[ESTIMATE]**: arithmetic from stated assumptions, with the derivation shown.
- **[ASSUMPTION]**: a value chosen by judgement that must be calibrated before it gates anything.

**Rule 9 applies to this report too.** I cannot listen. Nothing here says that anything "sounds
good" or "sounds bad". Where I say a design *risks* sounding synthetic, I name the physical
mechanism and the measurement that shows it. The final judges are the human listening tests of §8.10.

---

## 1. Verdict and final recommendation

### 1.1 Verdict on reports 08–10

The three reports are careful. They fix real defects: raw-impulse excitation, aliasing, the
compact-dipole click formula, energy non-conservation, Rayleigh damping, Sabine-only reverb
checks, and bad meters. Those fixes stand. But measured against the owner's bar, **the design as
written would still risk sounding like a "physics demo"**: clean, tonal and sparse, where real
destruction is dull, crunchy, dense and heavy. Five problems explain most of that risk. All five are
backed by new measurements or derivations in §2–§3.

1. **The contact model is wrong for brittle and metal corners at game speeds.** Report 08 uses
   elastic Hertz contact with a guessed corner radius of 1–5 mm. For a 10 cm concrete chunk landing
   on a corner at 1–6 m/s, that model's peak contact pressure is **3.5–7.2 GPa**. Concrete crushes at
   about 0.03 GPa. First yield in a steel–steel sphere contact starts at **4.7 mm/s** for mild steel
   [DERIVED]. Real contacts at game speeds are elastic-plastic or crushing. For the concrete chunk,
   with limiting pressures of 0.1–1 GPa, that lengthens the contact by 1.2–3.6×, drops the
   restitution to 0.08–0.54, and narrows the force bandwidth by 1.3–4.3× (Proto B, §2.3). The
   elastic model also has no "crunch": the non-elastic micro-fracture noise that is most of what
   heavy rubble sounds like.
2. **Damping is free-free, but most sounding bodies in a game are not free.** Report 08's granite
   slab rings for 0.96 s at 452 Hz. A floor or wall embedded in a structure loses energy into the
   connected structure. A widely used building-acoustics model for in-situ heavy elements
   (η_tot = 0.01 + 1/√f, [RECALLED, EN 12354-1]) gives **0.085 s** at the same frequency, which is
   11× shorter. Banks with free-free damping on floors and walls make the world ring like bells or
   ceramic tiles.
3. **The "shared receiving-surface bank" for the static world is undefined and unaffordable.** A
   15 cm concrete slab of 3×2.5 m has **456 modes below 20 kHz** (plate theory). A building has
   hundreds of such regions with no natural boundaries. Proto C shows that from about 4 modes per
   auditory band (ERB) upward, a statistical renderer driven by the *local* point mobility matches
   the modal band energy. Over 1.6–12.7 kHz the median error is −1.2…+1.0 dB and the 10–90 % spread
   over drive points stays within −4.3…+2.4 dB. Explicit modes are needed only below about 1.4 kHz
   (27 modes for that slab).
4. **Fresh debris cannot get exact modal banks during a collapse, and the cheap proxy is biased.**
   Exact voxel FEM per fragment took **0.02–0.6 s** for fragments of ≤ 266 voxels, **1–4.6 s** for
   500–800 voxels, and **15–31 s** for 1400–1900 voxels (one core, scipy sparse; Proto A, §2.2).
   Report 03's building collapse makes 0.9 k–57.8 k fragments, so exact banks for all of them would
   take hours. The inertia-matched box proxy over-estimates f₁ by a median **+17 %** (up to +60 %).
   Its first ten modes are off by a median **272 cents**, and it has only **74 %** of the true mode
   count. The real collapse will be heard through proxies, so the proxy is what must be good.
5. **A collapse is an ensemble, not a list of voices.** Rigid-fragment impacts alone are about
   0.3–14 k events/s, and granular rubble adds up to about 7.5·10⁵ grain impacts/s [ESTIMATE, §5].
   Report 08's budget (1000 events/s, 4096 modes) covers a small fraction of that. Without a
   designed **ensemble renderer** (sparse heavy-tailed grains turning into dense band noise, with
   physically derived low frequencies), the result is either a voice-stealing stutter or a
   "noise wash". Both are classic tells of cheap procedural audio.

Two further gaps would also sound synthetic:

- **Thin structures below the voxel size.** At 2.5 cm voxels, a 6 mm window or a 1 mm steel sheet
  is a 2.5 cm slab. Bending frequency scales with thickness, so it rings about 4–25× too high and
  carries 4–25× the mass.
- **No physical "non-modal residual".** Missing pieces include chatter and rocking, rattling of
  loose parts, air squeezed out under falling slabs, crackle, and the ambient floor that makes
  silence plausible. Lloyd, Raghuvanshi and Govindaraju (I3D 2011) shipped modal synthesis in
  *Crackdown 2* only by **adding a residual fitted from recordings**. With it, "the synthesized
  sounds in most cases are indistinguishable from recorded clips" [SNIPPET]. We need physical
  equivalents of that residual.

Report 09's propagation design is sound. It needs four amendments:

- source clustering for collapse-scale source counts;
- richer early reflections and distant echoes for *impulsive* events;
- a ground-reflection tap outdoors;
- two-sided radiation from struck walls and floors.

Report 10's QA layers are sound, with three problems:

- RealImpact contains **no stone, concrete, brick, soil, sand, water, fire or wind**: its
  materials are ceramic, glass, wood, plastic, iron, polycarbonate and steel [READ];
- its "synthetic ≤ 30" pass mark has no calibration;
- some of its metric windows (6.0–7.5 LU per speed doubling) are derived from elastic Hertz only.

The owner's question, "does it sound like real sound or not", needs a direct test: a blind
**real-vs-synthetic forced choice** with a pre-registered pass criterion (§8.10).

### 1.2 Final recommendation (summary; details in §8)

1. **Source synthesis: "physics plus physical residual" per event type** (§8.2).
   - **Impacts:** elastic-plastic contact whose effective yield pressure is fitted to measured
     restitution e(v). For brittle pairs, add a stochastic **micro-fracture crackle process** fed
     by the crush energy. Add the sphere-filtered rigid-body click (report 08), the air-squeeze
     monopole for large flat contacts, and chatter from physics time-of-impact (TOI) events.
   - **Bodies (four renderers):**
     - free fragments and props: exact FEM bank, coarse FEM, or bias-corrected proxy, with modal
       density filled in;
     - thin panels (windows, doors, sheet metal): explicit plate modes using the material's
       **nominal sheet thickness**;
     - static world surfaces: **local point mobility from the voxel thickness under the contact**,
       explicit low modes plus a statistical high band, and **in-situ total loss factors**;
     - whole structures: optional low modes from the structural solver's stiffness model.
   - **Granular, rain, cosmetic debris and fracture dust:** a deterministic **ensemble renderer**
     driven by mass flux and size distributions.
   - **Water:** bubbles from entrainment criteria, with coupled bubble clouds for low frequencies.
   - **Fire:** heat-release low frequencies plus a moisture-driven pop process. An optional
     recorded high-frequency texture is the one place where recordings are the stated fallback.
   - **Wind:** Strouhal tones and Helmholtz cavities at real geometry (broken walls whistle), plus
     foliage collision events.
   - **Explosions:** a Friedlander source. The environment (echo, reverb, debris) carries most of
     the realism.
2. **Propagation:** report 09 as written, plus the four amendments above (§8.4).
3. **Runtime and mixer:** report 09's own lock-free mixer, with these additions (§8.5):
   - **Constant-latency scheduling**: every event plays at its physics timestamp plus a fixed
     latency, so bounce rhythms are exact.
   - **Deterministic LOD**: decisions depend on the event stream and the tier, never on measured
     CPU time.
   - Internal units in pascals (Pa).
   - A Frostbite-style **HDR loudness window** [SNIPPET].
   - A −1 dBTP true-peak limiter.
4. **LOD and voice budget:** three render tiers per event (full, reduced, ensemble), with fixed
   per-tier budgets (§8.6).
5. **OS output:** report 09's own thin backends behind a trait (dlopen ALSA, WASAPI through
   `windows-sys`, CoreAudio FFI), plus WAV and null backends for CI. `cpal` stays an optional,
   feature-gated bring-up backend (§8.7).
6. **QA:** keep report 10's L1/L2/L3 layers. Add these gates (§8.9):
   - a contact-regime check;
   - per-event white-box loudness slopes;
   - in-situ decay ranges from our own measurements;
   - ensemble onset-rate fidelity;
   - deterministic LOD;
   - constant-latency timing;
   - QA of imported assets.
7. **Listening:** a blind real-vs-synthetic 2AFC test against **our own calibrated recordings** is
   the owner-facing gate. Pass only if the one-sided 95 % upper bound on accuracy is ≤ 0.65 (with
   200 trials per category, that means ≤ 118 correct, 59 %). MUSHRA-lite and ABX are used for
   regressions and thresholds (§8.10).
8. **A recording programme is a hard dependency.** Humans must record and calibrate reference
   material for stone, concrete, brick, soil, sand, water and fire. These are reference and
   fitting data, not runtime assets (§8.10.3).
9. **Developer recordings are first-class but optional** (§7):
   - Use them for voices, creatures, music, UI, firearms, engines and machinery, and as an
     optional fire or ambience texture.
   - There are four binding modes: Replace, Layer, Fit (offline modal plus residual analysis) and
     Grain.
   - Every mode stays driven by the physics event and goes through the same propagation.
   - CI renders every scene with **zero** samples, so the engine never depends on them.
10. **Phased plan** with verifiable milestones: §8.11.

---

## 2. New measurements and derivations

### 2.1 Prototypes and machine

- **Location (throwaway, not committed):** `/tmp/claude-0/s/285910156668/scratchpad/proto-audio-critic/`.
  - `py/frag_modes.py`: Proto A, fragment modal cost and proxy error.
  - `py/contact_plastic.py` and `py/phi_at.py`: Proto B, elastic-plastic contact.
  - `py/sea_vs_modal.py`: Proto C, statistical versus modal slab response.
  - Outputs are in `out/*.jsonl`.
- **Tools:** Python 3.13 with numpy 2.5.5 and scipy 1.18.1, in a scratch venv. scipy is used only
  as a stand-in for a good sparse eigensolver. It is not a proposed dependency.
- **Machine:** the 4-core Xeon cloud VM (AVX-512, 15 GB). All timings were taken with
  `OPENBLAS_NUM_THREADS=1`, on one thread, while other agents' jobs were running. They are valid
  only for relative comparison (AGENTS.md §3).
- **Reproduce:**
  ```
  cd /tmp/claude-0/s/285910156668/scratchpad/proto-audio-critic
  export OPENBLAS_NUM_THREADS=1
  for c in "6 11 10" "8 12 40" "10 13 150"; do set -- $c; \
    venv/bin/python -I py/frag_modes.py $1 $2 $3 > out/frag_seeds$3.jsonl; done
  venv/bin/python -I py/contact_plastic.py > out/contact_plastic.jsonl
  venv/bin/python -I py/phi_at.py
  venv/bin/python -I py/sea_vs_modal.py > out/sea_vs_modal.jsonl
  ```

### 2.2 Proto A: modal analysis of fresh debris, exact versus cheap [MEASURED]

**Setup.**

- Granite as in report 08: E = 50 GPa, ν = 0.25, ρ = 2700 kg/m³, c_s = 2722 m/s.
- 2.5 cm voxels, the size used by reports 01 and 03.
- Incompatible-mode hex8 elements, one per voxel. The element routine is copied verbatim from
  report 08's `voxfem.py`.
- Fragments are Voronoi cells of a 60 cm block (10, 40 or 150 seeds), cropped to the largest
  6-connected component. That gives 24 fragments of 71–1941 voxels.
- **Exact solve:** sparse assembly, then scipy `eigsh` in shift-invert mode (SuperLU + ARPACK),
  for all modes below 20 kHz. Eigenvalues only.
- **Coarse solve:** the same FEM at 5 cm. An element is solid if at least 4 of its 8 children are.
- **Box proxies:** a box with the fragment's second moments (inertia-matched), or the same box
  scaled to the fragment's volume. Each is solved by FEM with at least 4 elements on the shortest
  side, and then scaled.
- **Error metrics:**
  - f₁ error;
  - the median |log₂ ratio| of the first 10 rank-matched modes, in cents;
  - mode count relative to the exact solve.

| Fragment class (count) | Voxels | Modes < 20 kHz | f₁ (kHz) | Exact solve, 1 thread | Coarse 5 cm solve |
|---|---|---|---|---|---|
| ≤ 300 voxels (15) | 71–266 | 19–52 (median 25) | 3.8–8.4 | 0.02–0.6 s (median 0.1) | ≤ 0.03 s |
| 300–1000 (4) | 512–812 | 81–98 | 3.8–4.5 | 1.0–4.6 s | 0.10–0.31 s |
| > 1000 (5) | 1407–1941 | 182–211 | 1.2–2.3 | 15.2–31.3 s | 0.9–2.1 s |

The exact-solve time scales as about DOF^2.56 over this range.

| Method vs exact | f₁ error: median (min…max) | First-10-mode error, median (range) | Mode count vs exact |
|---|---|---|---|
| Coarse 5 cm FEM, small fragments | −10 % (−38…+25 %) | 145 cents (38–604) | 79 % |
| Coarse 5 cm FEM, fragments > 300 voxels | −5 % (−8…+2 %) | 74–127 cents (300–1000 voxels); 26–102 cents (> 1000) | 90 % |
| Inertia-matched box | **+17 %** (−0.6…+60 %) | **272 cents** (108–510) | **74 %** (59–96 %) |
| Volume-matched box | +23 % (−1…+67 %) | 343 cents (101–645) | 70 % |
| Inertia box after dividing out its median bias (1.171) | 0 % (−15…+37 %), \|p90\| 26 % | – | – |

**What this means.**

- **Report 08's "compact rubble up to 2 voxels" case cannot occur.** Report 03 sets a fragment-size
  floor of 4³ voxels (10 cm). Everything smaller becomes granular cells or cosmetic dust. Every
  rigid fragment the physics can produce has audible modes. Here f₁ is 1.2–8.4 kHz, with 19–211
  modes below 20 kHz.
- **Box proxies are biased high.** Irregular fragments have thin wedges and protrusions, so their
  modes are lower than a box's. A box proxy makes rubble sound smaller and more sparse. Two fixes
  correct the bias in distribution, though not per fragment:
  - divide out the measured bias;
  - fill the missing modal density with report 08's continuum.
- **Exact solves are cheap only for small fragments.** Report 03's building collapse gives these
  totals [ESTIMATE]:
  - 7.2 k fragments with a mean edge of 30 cm (≈ 1728 voxels, the > 1000 class at a median of
    24 s): **48 core-hours**;
  - 57.8 k fragments with a mean edge of 15 cm (≈ 216 voxels, a median of 0.1 s): **1.6
    core-hours**.

  A Rust solver ten times faster would still need 4.8 h and 10 min. The collapse itself lasts
  seconds, and fragments make most of their sound while falling. **What players hear in a
  collapse is the proxy.**
- **The coarse 5 cm solve is a good refinement for large fragments.** It runs about 10–21× faster
  than the exact solve, with a first-10-mode error of 26–127 cents. It is poor for small fragments,
  where coarsening destroys the shape.
- **Limitations:**
  - Voronoi cells are rounder than real impact fragments, which are power-law sized, anisotropic
    and splintered. Real fragments are likely to make proxies look *worse* (not measured).
  - The "exact" reference is itself one element per voxel. Report 08's T2 (higher-mode accuracy)
    is still open.
  - Only eigenvalues were solved. Mode shapes, surface gains and the radiation solve add more time.

### 2.3 Proto B: Hertz versus elastic-plastic contact [MEASURED, DERIVED]

**Model.** A sphere or corner (mass m, effective radius R) strikes a massive target with effective
modulus E*.

- **Loading** follows Hertz until the peak pressure p₀ = (2E*/π)·√(δ/R) reaches a limiting
  pressure p_y. After that, F = F_y + π·p_y·R·(δ − δ_y). This follows the form of Thornton's (1997)
  elastic–perfectly-plastic model as I recall it [RECALLED; only the paper's bibliographic record
  was seen, SNIPPET].
- **Unloading** is Hertzian with an enlarged radius R_p = 4E*·a_max³/(3F_max), where
  a_max² = R·δ_max. This is my self-consistent reconstruction, **not** Thornton's exact R_p
  expression [DERIVED].
- The integrator is RK4 with dt = τ_Hertz/4000. With p_y = ∞, the model reproduces report 08's
  Hertz duration (93.1 µs at 0.5 m/s and 70.5 µs at 2 m/s for the 1 cm granite sphere).

**Results.** τ is the contact duration, e the restitution, and f₋₁₀ the −10 dB point of |F̂(f)|/J.

| Case | v (m/s) | Hertz p₀ (GPa) | p_y (GPa) | τ (µs) | e | f₋₁₀ (kHz) |
|---|---|---|---|---|---|---|
| 10 cm concrete cube on a corner (m = 2.4 kg, R = 3 mm) on concrete | 1 | 3.49 | ∞ / 1 / 0.3 / 0.1 | 1088 / 1304 / 1881 / 2884 | 1 / 0.54 / 0.26 / 0.13 | 1.07 / 0.83 / 0.55 / 0.35 |
| same | 3 | 5.42 | ∞ / 1 / 0.3 / 0.1 | 874 / 1178 / 1777 / 2794 | 1 / 0.41 / 0.19 / 0.10 | 1.34 / 0.90 / 0.57 / 0.36 |
| same | 6 | 7.15 | ∞ / 1 / 0.3 / 0.1 | 761 / 1116 / 1724 / 2748 | 1 / 0.35 / 0.16 / 0.08 | 1.53 / 0.94 / 0.59 / 0.36 |
| 1 cm granite sphere on granite (report 08's striker) | 2 | 1.18 | ∞ / 0.6 | 70.5 / 75.0 | 1 / 0.76 | 16.5 / 14.8 |
| same | 6 | 1.82 | ∞ / 0.6 | 56.6 / 65.6 | 1 / 0.59 | 20.7 / 16.5 |
| 1 cm steel ball on mild steel, p_y ≈ 3Y = 0.75 GPa [RECALLED] | 1 | 3.41 | ∞ / 0.75 | 70.7 / 90.6 | 1 / 0.46 | 16.5 / 11.7 |

**Yield velocity, from the Hertz equations [DERIVED].**

- First yield occurs at p₀ = 1.6·Y [RECALLED, Johnson 1985]. Then ρ·v_y² / Y = (π⁴/40)·1.6⁵·(Y/E*)⁴
  = **25.5·(Y/E*)⁴**. This matches the constant of about 26 that I recall from Johnson's *Contact
  Mechanics*.
- The yield velocity does not depend on sphere size. Results:

  | Pair | v_y |
  |---|---|
  | Mild steel (Y = 250 MPa) | 4.7 mm/s |
  | Hard steel (Y = 1 GPa) | 0.15 m/s |
  | Concrete, with f_c = 30 MPa standing in for Y | 2.1 mm/s |
  | Granite, with f_c ≈ 200 MPa [RECALLED] | 0.077 m/s |
- A literature survey of normal-collision experiments [READ, arXiv 1204.0001] summarises Lifshitz
  & Kolsky (1964): 12.7 mm steel balls on a mild-steel block. Their restitution "showed to be
  constant for velocities less than 0.3 m/s where the material started to yield", and declined at
  higher speeds.
- **Game impacts are therefore elastic-plastic, not elastic.**

**What this means.**

- **Heavy brittle chunks.** Their smooth macro contact lasts about 1–3 ms. It drives the chunk's own
  modes (4–10 kHz) at only **−38 to −81 dB re J** (`py/phi_at.py`). Without micro-fracture
  physics, a 10 cm concrete chunk is a dull thump plus the floor's response.

  Real chunks also "clack" and "crunch". That comes from asperity crushing and micro-cracking:
  short, strength-limited force spikes. Report 08's way of getting brightness is to pick a small
  R_eff. That brightens the sound only by implying a contact pressure 100× above the material's
  strength. **The physics of the high-frequency content is missing, not mis-tuned.**
- **The physics restitution must match the audio contact model.** Report 03's `PhysMaterial` has a
  constant `restitution: f32`. The audio contact model gives e(v) falling with speed. The two must
  share **one e(v) table per material pair**, fitted to measurements.
- **The plastic steel restitution (0.46 at 1 m/s) is probably too low.** It comes from a constant
  p_y with no work hardening. This is exactly why p_y must be an *effective* value fitted to
  measured e(v), not a handbook number.
- **Report 10's gate L1 is miscalibrated for plastic contact.** L1 requires 6.0–7.5 LU per
  doubling of speed. With plasticity, J = (1 + e)·m·v grows more slowly than v:
  - concrete with p_y = 0.3 GPa, 1→3 m/s: **5.75 dB per doubling** at low frequency;
  - the granite sphere with p_y = 0.6 GPa, 0.5→6 m/s: **5.48 dB per doubling**.

  The gate must compare against the white-box prediction for each event (§8.9).

### 2.4 Proto C: statistical versus modal response of a large slab [MEASURED, DERIVED]

**Setup.**

- A simply supported Kirchhoff plate of concrete, 3 × 2.5 × 0.15 m (E = 30 GPa, ν = 0.2,
  ρ = 2400 kg/m³).
- It has **456 modes below 20 kHz**. The analytic modal density n = (A/2)·√(ρh/D) predicts 480.
- The same smooth force spectrum drives both renderings. It is a Gaussian low-pass,
  exp(−½·(f·τ/0.55)²) with τ = 300 µs, standing in for Φ:
  - **Modal:** band energy Σ φ_k(x₀)²·|F̂(f_k)|²/2, with mass-normalised modes.
  - **Statistical:** 2·∫|F̂|²·Re(Y∞) df, with the infinite-plate point mobility
    Y∞ = 1/(8·√(D·ρh)) [RECALLED, Cremer–Heckl].
- The two are equal in expectation over drive points. The mean modal mobility is
  n/(4M) = 1/(8·√(ρhD)) [DERIVED].
- The test is the spread over 400 random drive points, in 1/3-octave bands:

| Band (Hz) | Modes in band | Modes per ERB | 10 % / median / 90 % of 10·lg(E_modal / E_stat) (dB) |
|---|---|---|---|
| 250 | 1 | 0.9 | −20.0 / −4.0 / +3.3 |
| 500 | 2 | 1.4 | −13.5 / −1.2 / +1.7 |
| 794 | 5 | 3.0 | −5.9 / +0.9 / +2.9 |
| 1000 | 5 | 2.9 | −5.6 / −0.5 / +1.7 |
| 1587 | 8 | 4.3 | −4.3 / −0.3 / +1.9 |
| 2000 | 10 | 5.2 | −3.9 / +0.1 / +1.7 |
| 4000 | 20 | 9.9 | −2.1 / 0.0 / +1.4 |
| 10079 | 53 | 25 | −3.4 / −0.5 / +1.7 |

ERB is the Glasberg–Moore bandwidth, 24.7·(4.37·f_kHz + 1) Hz [READ, Wikipedia].

**What this means.**

- From about 4 modes per ERB upward, a statistical rendering that knows only the **local**
  thickness, material and loss factor gets the injected band energy right:
  - In the 1.6–12.7 kHz bands (4–32 modes per ERB), the median error is −1.2…+1.0 dB and the
    10–90 % range stays within −4.3…+2.4 dB.
  - At 0.8–1.3 kHz (about 3 modes per ERB), the 10 % point falls to −5.6…−6.9 dB.
  - The 16 kHz band reads −1.7 dB median. There the steep force spectrum makes the band integral
    sensitive to exact mode positions.
  - The mean over drive points is within ±1.4 dB in every band with 5 or more modes.
- It needs no region FEM, no boundary conditions and no mode storage.
- Explicit modes matter below that crossover, where single partials are resolvable. For this slab
  that is about 27 modes below 1.4 kHz.
- **Unknown:** the crossover where listeners stop hearing a difference. It is an [ASSUMPTION] to
  calibrate by ABX (4 modes per ERB is my starting value).

---

## 3. Where the proposed design would still sound cheap or synthetic

The list is ranked by my judgement of audible severity. Each row names the mechanism, the evidence,
and the fix that §8 adopts.

| # | Tell | Mechanism in 08/09/10 | Evidence | Fix (§8) |
|---|---|---|---|---|
| S1 | **"Ceramic" stone and concrete: tonal, ringing ticks** | Elastic Hertz at voxel corners (p₀ 3.5–7.2 GPa vs ~0.03 GPa strength); free-free η = 0.005; no crackle | §2.3; §2.2 (fragments have audible modes) | Elastic-plastic contact fitted to e(v); micro-fracture crackle; in-situ η for world surfaces; support damping for resting bodies |
| S2 | **Bell-like floors and walls** | Free-free slab bank (T60 0.96 s at 452 Hz) used as a "receiving surface" | Free slab vs in-situ: 0.97 s vs 0.085 s at 452 Hz; 0.22 s vs 0.034 s at 2 kHz [ESTIMATE from RECALLED η_tot] | Local-mobility statistical surface + explicit low modes + in-situ η_tot (measured) |
| S3 | **Sterile single events** | One impact = one pulse into one bank. Missing: rocking and chatter, loose-part rattle, dust, secondary debris, air squeeze | Lloyd et al. 2011 needed a recorded residual for indistinguishability [SNIPPET]; TLOU2 glass is 5 designed layers (impact, crack, thump, debris, pane size) [SNIPPET] | Physical residual layers per event class (§8.2), each tied to a physics quantity |
| S4 | **Collapse "noise wash" or voice-stealing stutter** | 1000 events/s and a 4096-mode budget vs 10³–10⁴ rigid events/s plus about 10⁵–10⁶ grain events/s | §5 | Three render tiers; heavy-tailed sparse-to-dense ensemble renderer; floor and ground low frequencies from heavy contacts |
| S5 | **No weight: thin, small-sounding destruction** | Fragments' modes are 1–8 kHz, and the box proxy is biased up by 17 %. Low-frequency sources are not modelled: ms-long heavy contacts, floor low modes, air squeeze, ground | §2.2, §2.3 | Bias-corrected proxies; structure low modes; air-squeeze monopole; ground response; optional LFE |
| S6 | **Glass and sheet metal sound like thick blocks** | 2.5 cm voxels quantise thickness; f_bend ∝ h | Physics fact; 08's pane prototype used 1 cm voxels | "Sheet" materials carry a nominal thickness h_nom for acoustics *and* mass (cross-domain contract) |
| S7 | **Cartoon water ("bloop"), noise fire, whoosh wind** | Not prototyped. Independent Minnaert bubbles lack cloud low frequencies; fire and wind fall back to filtered noise | Xue et al. 2023: coupled bubbles give "fuller low-frequency content" [SNIPPET]; Chadwick & James 2011 used recorded texture for fire high frequencies [SNIPPET] | Entrainment-driven bubbles + coupled cloud low frequencies; event-based fire pops; geometric wind tones; optional recorded fire texture layer |
| S8 | **Sameness across a level** | All concrete of a size class maps to one canonical proxy; one η table; one surface profile per material | Proxy residual spread −15…+37 % (§2.2) | Per-fragment perturbation drawn from the *measured* proxy-error distribution; per-voxel material variants (porosity, moisture); D_shape gate |
| S9 | **Placeless or vacuum-like** | Dry sources; digital silence between events; no outdoor ground reflection; few early reflections for impulses | 09 §4.5 (6–12 taps); Battlefield 6 forum posts complain that distant sounds lack echo [SNIPPET, anecdotal] | Far-field ambience from world state; ground tap; per-impulse ER and echo taps; noise floor from the propagated outdoor field |
| S10 | **Mix: pumping, or inaudible detail** | Physical level range of about 100 dB (footstep ~50 dB SPL, collapse ~120 dB SPL) squeezed into a device | Plank render peaks at +2.3 dBFS (08); Frostbite HDR [SNIPPET] | HDR window with slow release; limiter rarely engaged; gain-reduction gate |
| S11 | **Timing grid** | 60 Hz physics, 30 Hz granular CA, 15 Hz fire, variable audio queue latency | 03 §6.1 tick rates | TOI timestamps; Poisson placement inside CA ticks; constant-latency scheduling |
| S12 | **AI-like smear** | Not applicable: no AI is used. Our band-limited contacts keep transients sharp. The risk is the *opposite* (S1–S3) | 10 §2.1 | Keep onset gates (O1, O2) |

### 3.1 S1 in detail: why "Hertz always" is not enough

Report 08 correctly bans raw impulses. Its fix assumes elastic contact everywhere, and its own
example shows the problem. It describes R_eff = 1–5 mm as "low-risk" because τ ∝ R^(−1/5). That is
true for duration but not for *regime*. Small R means huge pressure, so the contact crushes.
Real contacts of brittle materials at game speeds involve three things:

- local crushing, which gives a longer contact and low restitution;
- many micro-fractures, which give broadband crackle. Its statistics are heavy-tailed, as in
  crackling noise (Sethna, Dahmen & Myers, Nature 2001 [SNIPPET]) and acoustic-emission
  amplitude distributions in concrete, where the Gutenberg–Richter b-value varies with damage and
  specimen size [SNIPPET];
- chipping, which creates small debris.

**This is the "clack" and "crunch" of masonry. An elastic modal model cannot produce it at any
R_eff.** For metals, plasticity mainly lowers restitution and shortens bandwidth. Ringing remains
correct because metal η is tiny.

### 3.2 S2 in detail: free-free versus in situ

- A floor slab in a building loses vibration energy through its joints to walls and columns.
  Building-acoustics practice models this with a total loss factor much larger than the material
  value.
- The EN 12354-1 form I recall, η_tot = 0.01 + 1/√f for heavy in-situ elements [RECALLED], gives
  0.057 at 452 Hz and 0.032 at 2 kHz. Granite's material η is 0.005.
- Measurement literature agrees on the direction:
  - structural reverberation time falls with frequency [SNIPPET, Chalmers thesis];
  - at low frequency, floor damping depends mostly on boundary conditions [SNIPPET, IOA paper].
- **Decision:** the exact formula must not be shipped from memory. η_tot(f) per construction class
  comes from our own in-situ tap measurements (§8.10.3). Until then, the engine uses the recalled
  form only as a labelled placeholder, and the QA decay gate uses the *measured* values.

Resting fragments have the same problem. A block lying on rubble leaks energy through its contact
patches (support damping). A block in flight is truly free-free, so report 08's banks are right for
debris in the air and wrong for debris at rest.

### 3.3 S3 in detail: the physical residual

What a recording contains that a modal render lacks, with the physical model adopted in §8.2:

| Residual | Physics source | Model |
|---|---|---|
| Rocking and chatter after landing | Several corners touching within 10–200 ms | Physics TOI events per corner, deduplicated per body pair, never merged across corners |
| Rattle of loose parts | Contacts between fragments resting on fragments | Low-threshold micro-impact events from contact velocity jitter, with hysteresis |
| Air squeeze ("whump") of a falling slab or door | Air volume pushed out of the closing gap | Monopole p = ρ·Q̇/(4πr) with Q = A·dh/dt [RECALLED standard monopole; applying it here is an untested PROPOSAL], band-limited |
| Crunch and crackle | Crushing and micro-fracture | Stochastic process with energy taken from the contact's crush energy (§8.2) |
| Dust and chips | Fracture and contact debris below the fragment floor | Ensemble renderer (cosmetic debris statistics from the CPU spawn record) |
| Scrape onset and stop | Stick-slip and transitions | Report 08's surface profile plus stick-slip for metal and wood |
| Ambient floor | Outdoor sound field leaking indoors | Far-field ambience sources plus the propagation transmission path |

---

## 4. Unsupported, inconsistent or outdated claims in reports 08–10

| Claim | Where | Problem | Evidence | Disposition |
|---|---|---|---|---|
| "Compact rubble up to 2 voxels has no audible modes, so debris drives shared receiving banks" | 08 §1, §4.7 | Report 03's fragment floor is 4³ voxels; rigid rubble of 1–2 voxels does not exist | 03 §6.5 [READ]; Proto A: fragments of 71–266 voxels have f₁ 3.8–8.4 kHz | Replace with §8.3 |
| "R_eff guess is low-risk since τ ∝ R^(−1/5)" | 08 §3.5, §4.4 | Ignores contact pressure and regime | Proto B: p₀ 3.5–7.2 GPa | Elastic-plastic + crackle |
| Hertz spectrum Φ(f·τ) is universal | 08 §3.5 | True only for elastic contact | Proto B: plastic pulses differ in shape and duration | Keep Φ only for the elastic branch |
| RealImpact gate for granite and concrete | 08 T15; 10 §2.4, §4.4 | RealImpact has no stone, concrete or brick (materials: ceramic, glass, wood, plastic, iron, polycarbonate, steel; objects on a thread mesh) | RealImpact paper [READ] | Own recordings (§8.10.3) |
| Shared receiving-surface banks for world surfaces | 08 §4.7 | Region and boundary undefined; about 456 modes for one 3 × 2.5 m slab; ignores in-situ damping | Proto C; §3.2 | Local-mobility statistical surface |
| Banks take "seconds per object" | 08 §4.2 | Large fragments take 15–31 s (eigenvalues only, scipy, one thread); collapse totals are hours | Proto A | Proxy-first, async refinement by priority |
| 1000 events/s costs 2–4 % of a core | 08 §4.7 | Correct arithmetic, wrong scale for a collapse | §5 | Ensemble renderer |
| Default cap of 4096 active modes | 08 §4.7 | Fine per tier, but needs a defined rule for *which* modes, plus an ensemble tier | §5 | §8.6 |
| "Velocity slope 6.0–7.5 LU per doubling" | 10 §3.3, gate L1 | Derived from elastic Hertz; plastic contacts give about 5.5–5.8 dB at low frequency | Proto B | Per-event white-box prediction |
| Gate S3 corpus = "renders validated by T15/L3" | 10 §4.2 | Circular: renders validate renders | – | Corpus = calibrated recordings |
| "Median synthetic rating ≤ 30" | 10 §4.4 | No anchor calibration and no statistical basis | – | Real-vs-synthetic 2AFC equivalence gate (§8.10) |
| Per-source string pulling for every audible source | 09 §4.3 | 0.09 ms per source × hundreds of collapse sources | 09 §3.9 | Cluster by air-graph node (§8.4) |
| 6–12 early-reflection taps for all sources | 09 §4.5 | Impulsive events need more, plus distant discrete echoes | Design argument; BF6 player feedback [SNIPPET, anecdotal] | Per-impulse taps (§8.4) |
| Listening-set README object sizes | `docs/audio/prototype-08-modal/README.md` | Said 12×6×6, 40×5×1 and 20×20×3 cm; the true sizes are 24×12×12, 80×10×2 and 60×60×6 cm, as report 08 §1 notes | README [READ] | **Resolved** in commit 5763374, after this critique flagged it (sizes corrected, caveats added) |
| Peak-normalised listening copies | same | Each file is normalised to −3 dBTP, so loudness and velocity cannot be judged | README [READ]; 5763374 now states this caveat | Ship loudness-matched and calibrated sets as well (still open) |

---

## 5. Underestimated costs

All figures are [ESTIMATE] unless tagged. The assumptions are stated so they can be re-run.

| Cost | Reports' figure | Derivation here | Consequence |
|---|---|---|---|
| Exact banks for collapse debris | "seconds per object" | Proto A × report 03 fragment counts: 48 core-h (30 cm mean) or 1.6 core-h (15 cm mean); a 10× faster solver is still 4.8 h or 10 min | Proxy-first; exact only for persistent, unbaked or hero bodies |
| Rigid impact event rate in a full building collapse | 1000/s budget | N fragments × k impacts each / T: 7.2 k × 3–10 / 5–10 s = **2.2–14.4 k/s**; 0.9 k × 3–10 / 5–10 s = 0.27–1.8 k/s | Tier C ensemble mandatory |
| Granular rubble events | Not budgeted | Assume 30 % of 468 t becomes granular over 5 s = 28 t/s; at 37.5 g per 2.5 cm concrete grain, **≈ 7.5·10⁵ grain impacts/s** | Statistical only; never per grain |
| Rain | Not budgeted | 10 mm/h of 2 mm drops = 663 drops/m²/s; within 10 m of the listener **2.1·10⁵ drops/s**, within 20 m 8.3·10⁵ | Explicit drops only for the nearest surfaces; the rest statistical |
| Contact-event extraction | Not budgeted | A pile of 7.2 k bodies with about 3 manifolds each = 21.6 k manifolds/tick × 60 Hz = 1.3 M/s; at about 20 ns per manifold check, 2.6 % of a core | Keep on the physics side as a compact typed event stream |
| Voices in a collapse | 4096 modes | 5 k events/s × 0.15 s mean life = 750 concurrent voices × about 30 modes = 22.5 k modes; at 0.3 ns/mode-sample (08's SSE2–AVX2 range) = 0.32 core | Tiered: about 32–128 full voices; the rest reduced or ensemble |
| Propagation for collapse sources | 32–128 pathed sources | 750 sources × 0.09 ms string pull = 68 ms per tick | Cluster by air-graph node; pull at most N clusters per tick; cache unchanged chains |
| Air-graph rebuild after a whole-building collapse | 7–10 µs per cell | 11.2 × 10 × 11.2 m / 0.8 m cells ≈ 2450 cells × 10 µs = 25 ms, spread over ticks | Fine on a worker; no change |
| Fragment bank memory | Not budgeted | 64 modes × 32 surface points × f16 gains = 4 KB, plus about 1 KB of f, η and directivity → about 5 KB per fragment; 7.2 k fragments = 36 MB, 57.8 k = 290 MB | Banks only for *active* (moving) fragments; settled rubble bakes into the world (03 §6.1 step 8) and uses the surface model; LRU cap of 32 MB |

---

## 6. What shipped games do, and what we can learn without authored assets

| Game or engine | What it does | Evidence | What we can legitimately take |
|---|---|---|---|
| Battlefield (Frostbite, DICE) | **HDR audio**: loudness at the listener sets a sliding window over a roughly 130 dB range; quieter sounds are scaled or culled | Clerwall, GDC 2009; Möllerstedt & Strandberg slides [SNIPPET]. Wwise commentary: HDR is essentially a dynamic-range compressor driven by the loudest sounds [SNIPPET] | Physically calibrated levels plus a deterministic HDR window (§8.5) |
| Battlefield 6 (2025) | "New systems to handle destruction sounds … how we scale and collapse many instances of destruction sounds in quick succession"; bi-directional raycasts for obstruction and occlusion; early and late reflections; heavy field recording ("easier to record reality than to try and replicate reality") | A Sound Effect interview, 2026 [SNIPPET]; GDC 2026 session "The Acoustics of Battlefield 6" [SNIPPET]; TechRadar interview [SNIPPET] | Instance collapsing becomes our ensemble tier. Bi-directional rays validate 09's dual-path design. Their recording-first stance is why we budget a recording programme for *reference*, not runtime |
| The Last of Us Part II | Glass breaks assembled from layers (impact, crack, "thump", debris, a pane-size layer); ambience designed around open vs enclosed spaces, with reverb carrying the contrast | GameSpot interviews with J. Garcia [SNIPPET]; A Sound Effect interview [SNIPPET] | The layer *taxonomy* is a checklist of physical stages our models must produce (§8.2: glass) |
| The Last of Us (2013) | Environmental audio technology talk (GDC 2014, "Aural Immersion") | GDC Vault listing [SNIPPET]; content not read | Nothing claimed beyond the existence of the talk |
| Red Dead Redemption 2 | Dense, reactive ambience; techniques extended from GTA V | Yahoo/press snippets [SNIPPET]. A snippet about "hundreds of overlapping emitters per area" may concern a different game; not attributed | Ambience as many spatial point sources, not a stereo bed, which our far-field ambience model follows (§8.2). Animal and bird content needs recordings |
| Rainbow Six Siege | Propagation graph; diffraction ("obstruction") rather than occlusion; destruction opens nodes | Report 09 [SNIPPET] | Already in 09 (automatic air graph) |
| Teardown | Per-*material* sample sets: 7 materials, impact and break sounds in 3 sizes with variations; looping squeaks for metal and wood joints; triggered from physics events. Reviewers: recordings "don't dazzle in raw fidelity" | Composer's project page and reviews [SNIPPET] | Even the closest voxel game is sample-based per material and size class. Our physical approach must beat that bar; its blind spots (sameness, size quantisation) are our S6 and S8 |
| Crackdown 2 (Microsoft Research) | Modal model fitted from a recording, plus a recorded residual; variations synthesised on the fly; "in most cases indistinguishable from recorded clips" | Lloyd, Raghuvanshi & Govindaraju, I3D 2011 [SNIPPET] | Our *Fit* binding mode (§7) and the physical residual layers (§3.3) |
| Academic: filter-based modal synthesis | For the analysed materials, modal synthesis matched recordings "without perceptual compromises" | Pauletto & Barahona, SMC 2019 [SNIPPET] | Modal synthesis is viable for clearly modal objects. It says nothing about crunch, textures or scenes |

**Summary.** Shipped titles with excellent destruction audio are recording-based. Their quality
comes from four things:

- layered, physically staged events;
- instance aggregation in dense moments;
- strong environment rendering (reflections, reverb, distance);
- careful dynamic mixing.

Everything except the recordings themselves can be built physically. Recordings remain the
cheapest way to *validate* our models.

---

## 7. Developer-supplied recordings: where they are needed, and the API

### 7.1 Where recordings are needed or strongly advised

Rule 9: support recordings, never depend on them.

| Content | Why physics alone falls short | Default with zero samples |
|---|---|---|
| Voices, creatures, animals, birds, insects | No physical model in scope | Silence. The game must supply them |
| Music, UI, dialogue | Authored by nature | Silence |
| Firearms (mechanics, tails), engines, vehicles, machinery | Complex internal mechanisms. Out of scope for physical models at the quality bar | A Friedlander muzzle blast and a physical environment response. The mechanics are absent |
| Fire, high-frequency texture | Turbulent combustion noise is hard to synthesise; Chadwick & James 2011 used recorded texture [SNIPPET] | Physical low frequencies + pop process + spectrally shaped turbulence (highest risk, S7) |
| Distant world beds (a city, a forest with fauna) | Fauna and human activity are not simulated | Physical far-field ambience (wind, water, rain, foliage) |
| Hero or scripted moments | Artistic intent | Physical render |

### 7.2 Binding modes

Every mode is driven by the same physics event and goes through the same propagation.

1. **Replace.** Recorded clips replace a physical layer for an event class (for example "metal
   door impact"). Selection uses event parameters: velocity layer from v_n or J, size class from
   mass, material pair, contact feature.
   - Round-robin without repeats inside a window, using the deterministic RNG keyed by event id.
   - Level follows J: 20·lg(J/J_ref), clamped to the clip's recorded range.
   - A **contact retarget filter** |Φ(f·τ_sim)| / |Φ(f·τ_clip)| adapts the clip's brightness to the
     simulated contact, using the τ recorded in the clip metadata.
   - Pitch scaling ∝ L_ref/L only for size classes the clip declares, at most ±1 octave.
2. **Layer.** The clip is added to the physical render, for example as a custom residual
   ("rattle of this crate").
3. **Fit (offline).** The tool `vox-audio-fit` analyses one or more dry, calibrated recordings
   into modes (f, η, gain from per-partial tracking, report 10 §3.5) plus a residual band-envelope
   model.
   - At run time it is synthesised like any physical bank. Variation comes from physics, and no
     clip is ever repeated.
   - This is the Crackdown 2 method [SNIPPET], and it is our preferred way to use developer
     recordings of solid objects.
4. **Grain.** A continuous recording (scrape, pour, fire, rain) is segmented offline into grains.
   Physics triggers the grains (rate from the event stream, level from energy), after Picard,
   Tsingos & Faure 2009 [SNIPPET].

### 7.3 API sketch (Rust)

```rust
pub struct AudioEvent {                 // produced from physics, deterministic, timestamped
    pub id: EventId, pub kind: EventKind, pub t: SimTime /* tick + TOI fraction */,
    pub pos: Vec3, pub normal: Vec3, pub v_n: f32, pub v_t: f32, pub impulse: f32,
    pub mass: [f32; 2], pub mat: [MaterialId; 2], pub feature: ContactFeature,
    pub body: [Option<BodyId>; 2], pub crush_energy: f32, pub local_thickness: f32,
}
pub enum LayerSource { Physical(PhysLayer), Clips(ClipSetId), Fitted(BankId), Grains(GrainSetId) }
pub struct Layer {
    pub source: LayerSource,
    pub mode: BindMode,                 // Replace(PhysLayer) | Add
    pub gain: CurveDb,                  // declarative f(J, v_n, mass), default = physical
    pub retarget_contact: bool,         // apply |Phi(f tau_sim)| / |Phi(f tau_clip)|
    pub select: Selector,               // velocity/size/material/feature axes, no-repeat window
}
pub struct ClipMeta {                   // mandatory, checked at import
    pub calib_pa_at_1m: Option<f32>,    // None => "uncalibrated", only allowed in Add mode
    pub dry: bool,                      // wet clips get direct path only (no double reverb)
    pub tau_us: Option<f32>, pub size_m: Option<f32>, pub v_n: Option<f32>,
    pub sample_rate: u32, pub license: String,
}
audio.bind(EventClass::impact(Material::METAL_SHEET, 0.5..3.0 /* m */), [layer_a, layer_b]);
```

**Rules.**

- **No bypass of time or space.** Clips start at the event's scheduled sample (§8.5) and go
  through the event's propagation voice.
- **Import QA.** Imported audio passes the same gates as synthesis: true peak, clicks, DC,
  sample-rate conversion quality, loop seams, and calibration metadata. Gates P1–P3, C1–C3, D1
  and A1 of report 10, plus metadata completeness.
- **Zero-sample CI.** Every reference scene is rendered with no clips loaded, and must pass all
  objective gates. That is how "the engine must not *depend* on authored audio" is enforced.
- **Inspection.** Bindings are data (hot-reloadable) and dump as JSON.
- **No AI.** The importer records provenance. AI-generated clips are banned by policy (rule 9).
  The engine cannot detect them, so this is a human review item on every content pull request.

---

## 8. Final audio architecture recommendation

### 8.1 Event pipeline and contracts with physics (report 03)

**Physics emits typed events into a lock-free per-tick buffer:**

- **impact:** TOI fraction, v_n, v_t, J, masses, materials, contact feature, local surface
  thickness from a DDA under the contact, crush energy;
- **contact-persist:** for sliding and rolling, with slip speed and normal force;
- **fracture:** bond-damage energy released, crack length, spawned fragments, dust mass;
- **granular flux:** per active 10 cm cell, mass moved and drop height;
- **fluid entrainment:** height-field curvature and velocity events, pour volume flux;
- **combustion:** heat-release rate per burning cluster, moisture state.

**Rules:**

- one impact event per body pair per manifold per TOI;
- corners that touch at different TOIs produce separate events (chatter);
- resting contacts need a hysteresis threshold before they emit micro-impacts.

**Shared tables:**

- e(v) per material pair, used by both the physics solver and audio;
- material acoustic data: η(f), p_y_eff, crackle energy fraction, sheet thickness h_nom, in-situ
  η_tot(f) per construction class.

**Determinism.** Audio never feeds back into simulation (09 §4.2). The audio render is a pure
function of the event stream, the listener path and the tier configuration.

### 8.2 Source synthesis models per event type

| Event type | Core model | Physical residual layers | Main parameters (source) | Recordings role |
|---|---|---|---|---|
| Impact, hard–hard (stone, concrete, brick, metal, glass) | Elastic-plastic contact (Thornton-type loading, Hertz unloading), 16× oversampling + FIR (08); two-way coupled if E_vib/KE > 2 % (08) | Sphere-filtered rigid click (08); **micro-fracture crackle** for brittle pairs; chatter from TOI events | p_y_eff fitted to measured e(v); crackle energy fraction ε_AE [ASSUMPTION, fit to recordings] | Fitting and validation |
| Impact, soft or plastic (wood across grain, dirt, sand, rubber) | Elastic-plastic or viscoplastic contact; ground as a damped low-frequency response (08 §4.4) | Grain spray for loose soil; air squeeze for flat landings | Soil modulus and flow resistivity tables (10 §3.10) | Validation |
| Body response, free fragment or prop | Modal bank: exact FEM (≤ 300 voxels, async), coarse 5 cm FEM (large fragments, async), **bias-corrected box proxy** at once | Continuum fills the proxy's mode deficit; per-fragment perturbation from the measured proxy-error spread | Proto A bias 1.171, 74 % mode count (to be re-measured on real fracture patterns) | Fit mode for hero props |
| Body response, thin panel (window, door, sheet metal, plank) | Explicit plate modes from the detected panel extent and **nominal sheet thickness h_nom**, BEM or analytic radiation | Rattle against the frame (micro-impacts) | h_nom, η(f) | Fit mode |
| Body response, static world surface | **Local mobility** (plate 1/(8√(Dρh)) with h from the DDA thickness; half-space for terrain [RECALLED, Miller–Pursey]); explicit low modes below the crossover; statistical bands above; radiation on **both faces** | – | Crossover at 4 modes/ERB [ASSUMPTION, start value]; in-situ η_tot(f) measured | Validation (in-situ taps) |
| Structure low modes (optional, phase A5) | Lanczos on the structural solver's (03) stiffness K and mass M, lowest 10–30 modes, async after edits | Excited by heavy-contact low-frequency force | 03 RBSM model | – |
| Rolling, sliding, scraping | 08 §4.6 surface-profile excitation; stick-slip oscillator for metal and wood squeal | Micro-impacts on corners while tumbling | Roughness spectra per material [ASSUMPTION, fit] | Grain mode for scrapes |
| Fracture and structural creak | Crack transient on the parent bank (08) + crackle process with rate ∝ d(damage)/dt from 03's L2 solver (creaking before collapse) | Dust and chips through the ensemble | Released strain energy per bond | Validation |
| Collapse debris and granular flow | **Ensemble renderer** (§8.6, tier C): Poisson events from mass flux and size distribution (heavy-tailed), sparse grains turning into dense band noise, driving surface statistical banks | Pile damping (08) | Grain size, drop height, flux | Validation (rubble pours) |
| Water | Minnaert bubbles from entrainment criteria on the height field (Moss et al. 2010 [SNIPPET]); drop impacts (Pumphrey 1989, 08); coupled bubble-cloud low frequencies (Xue et al. 2023 [SNIPPET]) | Statistical bubble renderer above about 10³ bubbles/s | Size population (Langlois 2016, 08) | Validation |
| Rain | Drop impacts on the nearest surfaces (explicit) plus statistical rain per surface class (§5 counts) | Rain on water uses bubbles for a fraction of drops (Pumphrey) | Rain rate, drop size distribution | Validation |
| Fire | Heat-release low frequencies (08 §4.8) + **moisture-driven pop process** per burning voxel cluster + turbulent broadband with flame-size scaling | Ember and crackle debris | Combustion rate (03 fire grid) | **Optional recorded high-frequency texture (Grain mode)** |
| Wind | Aeolian tones at thin features (St ≈ 0.2) and **Helmholtz cavities at real geometry** (broken walls and windows whistle); foliage leaf-collision events with rate from wind speed | Gust modulation from a turbulence spectrum | World wind field | Validation |
| Explosions | Friedlander source with scaled-distance P_s, t* (charts to be sourced, 08), band-limited shock | Ground coupling; window rattles via panel banks; debris; **echo and reverb tails** (§8.4) | Charge mass, distance | Validation |
| Footsteps | Heel and toe contact with sole compliance into the surface model; granular crunch on loose ground | Cloth and gear are not physical | Gait from animation | Gear and cloth via Layer |
| Ambience floor | Far-field sources from world state at coarse LOD (wind over terrain and vegetation, water bodies, rain), encoded in the ambisonic bed | – | Weather, terrain | Fauna and human beds (optional) |

**Glass break checklist** (from the TLOU2 layer taxonomy [SNIPPET]). Each stage must exist
physically:

1. impact into the pane bank;
2. crack transient;
3. low-frequency "thump" from whole-pane motion and air pumping;
4. shard cascade through the ensemble renderer (shards are below the fragment floor);
5. pane-size dependence through panel modes and h_nom.

### 8.3 Body-model hierarchy and its budget

1. **At fracture time (the same tick):** assign a proxy class from sorted principal second moments
   (aspect bins). Use its canonical bank (exact scaling, 08 §4.2), divided by the measured bias,
   with deterministic per-fragment perturbation and continuum fill.
2. **Async refinement**, by a priority queue (loudness at listener × expected lifetime):
   - fragments ≤ 300 voxels: exact 2.5 cm FEM (≤ 0.6 s here);
   - fragments of 300–2000 voxels: coarse 5 cm FEM (≤ 2.1 s here), then exact only if the
     fragment persists unbaked for longer than about 10 s.
3. **Switching banks.** A refined bank replaces the proxy only at the fragment's **next** event, so
   a ringing voice never changes bank. The 08 §4.2 crossfade then applies only to stolen voices.
4. **Settled rubble** bakes into the world (03) and uses the world-surface model. Its bank is freed.
5. **Background FEM budget per tier** (§8.6). The eigensolver is a Rust sparse shift-invert
   LOBPCG or Lanczos with a supernodal Cholesky. That is new code. Benchmark B-AUD-FEM must
   show it within 2× of the scipy times above before the tier budgets are final.

### 8.4 Propagation model

Adopt report 09 (§4.1–§4.9) with these amendments:

1. **Source clustering.**
   - Sources sharing an air-graph node (0.8 m cell) and a material class share one path and one
     spatial voice. Synthesis voices sum into the cluster bus.
   - String-pull at most N clusters per tick (§8.6), with cached chains re-pulled only on change.
   - Lower-priority clusters use their nearest pulled cluster's path with an exact-distance
     correction.
   - This is Tsingos et al. 2004-style clustering (08 [SNIPPET]).
2. **Impulsive early reflections.**
   - For events whose crest factor or onset ratio marks them impulsive (impacts above a loudness
     threshold, explosions, gunfire), compute 16–32 reflection taps from reflector patches.
   - Add discrete echoes from large surfaces with delays of 50 ms to 1 s, outdoors as well.
   - Non-impulsive sources keep 09's 6–12 shared taps.
3. **Ground reflection.** One extra delayed tap per L0 voice outdoors, with a spherical-wave
   reflection coefficient from the Delany–Bazley ground impedance (10 §3.10 table) [RECALLED
   model].
4. **Two-sided radiation.** Struck world surfaces emit from both faces: two emitters at the
   DDA-measured faces. Each goes through its own path, so an impact upstairs is heard downstairs
   as radiation from the ceiling.
5. **Event-time geometry.** A sound triggered by destruction samples the propagation state at its
   scheduled time. Edits that change topology near audible sources trigger an immediate re-path
   of those sources on the worker, within the same tick, instead of waiting for the next
   10–30 Hz tick.

Report 09's patent flag (US 9,937,422) still applies to the air-graph pathing. Counsel review
remains a gate before implementing step 1.

### 8.5 Runtime and mixer

- **Threads.** The real-time callback renders resonators, the ensemble tier, spatialisation, the
  FDNs and the master bus. Workers do excitation (contact pulses, FIR), proxy assignment, FEM,
  propagation and cluster updates. All handoffs are SPSC rings and triple buffers (09 §4.8).
- **Constant-latency scheduling.** Each event plays at
  `onset = t_event·fs + L_sched`, with L_sched = 1 physics tick + 1 render quantum. At 60 Hz
  and 128 frames that is about 19.3 ms.
  - Sub-sample TOI timing is preserved, so bounce intervals and pour rhythms are exact.
  - Late events (over-budget ticks) are not jittered. They are dropped from tier A to tier C,
    which keeps their timing.
  - Total latency to the ear is about 25–40 ms with device buffers. That is inside EBU R37
    (+40/−60 ms) and BT.1359 detectability (45 ms audio lead, 125 ms lag) [READ in 10].
- **Deterministic LOD.** Tier assignment, voice stealing and mode truncation depend only on the
  event stream, listener state and tier configuration, never on measured CPU time. Real-time
  overload protection is a separate emergency path (a fade to silence on deadline miss) that is
  logged as a defect. This keeps offline QA renders identical to what players hear.
- **Units and levels.**
  - Internal pressure in Pa at the listener; f32 with headroom.
  - **HDR window:** the window top follows the loudest active cluster's loudness, with a
    fast-attack, 1–3 s release [ASSUMPTION], over a 50 dB window [ASSUMPTION]. Sources below the
    window floor go to tier C or are culled.
  - Then a −1 dBTP true-peak limiter (09; target −1.3 dBTP on its own 4× detector per 10 §3.2).
- **Low frequencies.** Physical content below 40 Hz is kept and routed to the LFE or sub output
  where it exists. An optional, clearly labelled "low-frequency enhancement" output stage is an
  opt-in artistic setting and is off in QA renders.

### 8.6 LOD and voice budget per tier

All figures are [ESTIMATE / ASSUMPTION], to be confirmed by benchmarks B-AUDIO-1 to B-AUDIO-3
(09) and B-AUD-FEM.

| Item | Low (4 cores) | Mid (6–8) | High (12+) | Derivation |
|---|---|---|---|---|
| Tier A full voices (contact + bank + click + crackle) | 32 | 64 | 128 | Loudest by predicted loudness at the listener |
| Active mode cap | 4096 | 10 k | 24 k | At 1.0 / 0.5 / 0.4 ns per mode-sample: 19.7 % / 24 % / 46 % of a core |
| Tier B reduced voices (≤ 16 modes + continuum) | 128 | 256 | 512 | Inside the mode cap |
| Tier C ensemble clusters | 8 | 16 | 32 | About 0.3 % of a core each (10 octave noise bands + sparse grains) [ESTIMATE, not measured] |
| Excitation workers | 3 % | 5 % | 8 % | About 10⁵ flops/event (08) × tier A+B event rate |
| Render (HRTF, ambisonics, FDN, limiter; 09 budget) | 19 % | 48 % | 85 % | 09 §3.9 |
| Propagation (09 computed) with ≤ 32 / 64 / 128 pulled clusters | 10.9 % | 27.6 % | 59 % | 09 §3.9 |
| Async FEM (background, idle priority) | 10 % | 25 % | 100 % | §8.3 |
| **Total** | **≈ 65 % of one core** | **≈ 1.35 cores** | **≈ 3.1 cores** | Must be agreed with the physics budget (03 P6) |

**Mode truncation per voice** follows 08: drop modes 60 dB below the strongest, and cap by
priority. With the surface model, the receiving-surface cost is about 27 explicit modes plus about
12 bands per active surface cluster, not hundreds of modes.

### 8.7 OS output

Adopt report 09 §4.8 unchanged, with one ordering change: bring-up follows the plan below so that
listening can start early.

- **Backends:** `WavFile`/`Null` for CI (first); `cpal` behind a feature flag for early listening
  on developer machines (needs ALSA headers on Linux, 09 [MEASURED]); then the native thin
  backends:
  - dlopen `libasound.so.2` on Linux, which reaches PipeWire and PulseAudio through their ALSA
    plugins;
  - WASAPI event-driven shared mode through `windows-sys`;
  - CoreAudio AUHAL.
- Each backend is a delimited `unsafe` module (rule 7).
- An in-house polyphase SRC handles 44.1 kHz devices (09).
- A Windows low-latency shared mode (IAudioClient3) is optional [RECALLED].

### 8.8 Memory and latency budget

| Item | Low tier | Basis |
|---|---|---|
| Voice delay rings | 32 tier A × 128 KiB = 4 MiB | 09 §4.7: 2¹⁵ samples f32 |
| FDNs | 2 × 80 KB | 09: 20 158 samples |
| Fragment banks (active only, LRU) | ≤ 32 MB | §5 |
| Canonical proxy banks | about 8 MB (200 classes × 40 KB) [ESTIMATE] | §8.3 |
| HRTF set | about 2 MB (≈ 2000 directions × 2 ears × 128 taps × 4 B) [ESTIMATE] | 09 |
| Event and ensemble buffers | ≤ 4 MB | Fixed pools |
| **Total** | **≈ 50 MB** (sum of the rows); budget 64 MB with about 25 % headroom | Fixed pools, no allocation in the callback |

Latency from event to ear is about 25–40 ms, with constant scheduling (§8.5).

### 8.9 Objective QA gates

Adopt report 10 §4.2 (P1–P3, D1–D2, N1, C1–C3, Z1–Z2, A1–A3, L2–L3, T1–T3, S1–S2, O1–O2, R1–R2,
V1–V2, E1–E4, X1–X2), with the changes below. New gates have IDs prefixed G.

| ID | Gate | Pass | Basis |
|---|---|---|---|
| L1′ (replaces L1) | Event M_max vs the white-box prediction from logged J, τ and bank energy | Within ±1.5 dB per event; slope vs speed within ±1 dB/doubling of the white-box slope | §2.3: plastic contacts give 5.5–5.8 dB/doubling |
| S3′ (replaces S3) | Feature distributions (onset centroid, band T30, flatness) vs the **recorded** corpus per material class | Within the recorded 5–95 % range ± 20 % [ASSUMPTION] | §4: no circular corpus |
| G-CONTACT | Contact regime: if the elastic p₀ exceeds p_y_eff, the plastic branch must be used (L1 log) | 0 violations | §2.3 |
| G-EV | Restitution used by audio equals the physics e(v) table entry | Identical f32 value | §2.3 |
| G-INSITU | World-surface decay (per-band η from per-partial or band T30) vs measured in-situ η_tot(f) of its construction class | ±20 % [ASSUMPTION] until ABX-calibrated | §3.2 |
| G-PROXY | Proxy f₁ bias and mode-count deficit corrected: median f₁ ratio of corrected proxy vs exact over the B-AUD-FEM fragment set | 1.00 ± 0.03 median; mode-count ratio ≥ 0.95 after fill | §2.2 |
| G-ENS | Ensemble tier: rendered onset rate (sparse regime) vs logged event rate; band-energy envelope vs predicted | Rate ±10 %; band energy ±1.5 dB | §8.6 |
| G-LOD-DET | Real-time-path tier decisions vs offline-render decisions for the same event stream | Identical | §8.5 |
| G-SCHED | Onset sample − (t_event·fs + L_sched) | 0 samples, or ≤ 1 sample when sub-sample interpolated | §8.5 |
| G-BOUNCE | Bounce-sequence interval ratios vs e(v) of the material pair (drop test scenes) | ±2 % | Physics consistency |
| G-ZERO | All reference scenes with zero loaded clips | Pass every other gate | §7 |
| G-IMPORT | Imported clips: P1–P3, C1–C3, D1, A1 + required metadata | 0 failures | §7 |
| G-BUDGET | p99.9 callback time at tier voice counts on the reference low-tier CPU | ≤ 50 % of the quantum (09 T12) | 09 |

### 8.10 Listening-review protocol

Rule 9 requires human review. These tests are the milestone gates; agents only prepare the stimuli
and analyse the results.

#### 8.10.1 Owner gate: blind real-vs-synthetic 2AFC

- **Stimuli.** Each trial pairs one **real recording** and one **synthetic render** of the *same
  event class and conditions*: same material, size class, drop height, distance and room type.
  Both come from our own recording programme (§8.10.3).
  - Loudness-matched on M_max; same playback chain; order randomised.
  - Categories: single impacts per material; impact sequences (10 hits); debris pours; collapse
    excerpts; water; fire; wind; room versions.
- **Question.** "Which one is the real recording?" plus a 1–5 confidence rating.
- **Panel.**
  - At least 8 listeners, including at least 3 audio professionals (game audio, film post or
    recording engineers).
  - Closed-back reference headphones with the model logged, plus one session on calibrated
    speakers.
  - Sessions of at most 30 minutes.
- **Pass, per category, pre-registered.** The one-sided 95 % Clopper–Pearson upper bound on
  pooled accuracy must be ≤ 0.65 [DERIVED with scipy]:

  | Trials per category | Maximum correct to pass |
  |---|---|
  | 160 | 93 (58.1 %) |
  | 200 | **118 (59.0 %)** |
  | 320 | 193 (60.3 %) |

  For comparison, a plain "fail if better than chance" test at α = 0.05 with 200 trials fails at
  ≥ 113 correct, and has 86 % power to detect a true accuracy of 0.60.
- **Correlated trials.** Report listener-level bootstrap intervals as well. A category also fails
  if any expert listener alone scores ≥ 12/16 on it (p = 0.038, binomial).
- **Meaning.** Passing shows that the listeners could not reliably tell our sound from reality at
  this sample size. It is the most direct form of the owner's requirement.

#### 8.10.2 Supporting tests (from report 10, kept)

- **MUSHRA-lite** for regressions and impairments (10 §4.4). The hidden reference is a recording
  of the same object or event class. Anchors are the 3.5 kHz low-pass and the naive-procedural
  anchor. Add a licensed **commercial library SFX** foil as the "shipping-game" bar; rule 9 allows
  recorded samples.
  - Pass: no significant regression.
  - "How synthetic" rating not significantly worse than the library foil. This replaces the
    uncalibrated "≤ 30".
- **ABX set K** calibrates every [ASSUMPTION] threshold (10 §4.4), including the new ones:
  statistical crossover (modes per ERB), η_tot tolerance, D_shape, ensemble density switch and HDR
  window.
- **Material identification** confusion matrix: at least 80 % for stone, concrete, wood, metal,
  glass, dirt (10).
- **Scene plausibility** (60 s scenes): absolute category rating 1–5 with recorded scene foils.
  Pass: mean opinion score not lower than the foils' by more than 0.5 [ASSUMPTION].
- **Results** are committed as JSONL with stimuli hashes. Rendered WAVs go under `docs/audio/`
  with stems and READMEs (rule 9).

#### 8.10.3 Recording programme (hard dependency, done by humans)

- **Why.** RealImpact covers none of our structural materials [READ]. η, e(v), p_y_eff, crackle
  energy, in-situ η_tot and every scene foil must come from somewhere.
- **Equipment:**
  - a class 1 or 2 measurement microphone and a 94 dB calibrator;
  - a 24-bit/96 kHz recorder;
  - steel balls of known mass and drop heights from 0.05 to 2 m;
  - optionally an impact hammer and an accelerometer.
- **Protocols:**
  1. Free-free resonance: blocks and planks on foam or thread, ball drops, mic at 1 m.
  2. Drop tests of chunks onto slabs and ground. Restitution comes from bounce intervals.
  3. In-situ taps on real floors and walls, for η_tot(f).
  4. Gravel and sand pours at measured flux.
  5. Water drops, pours and a stream.
  6. A wood fire of known mass and moisture.
  7. Wind at a fence and in trees, with an anemometer.
  8. Demolition and rubble excerpts where they can be recorded safely, or licensed.
- **Metadata:** distance, angle, temperature, humidity, materials, and SPL calibration. The
  licence is project-owned (CC0 preferred).
- **Use:** parameter fitting (offline) and listening foils. Never a runtime dependency.

### 8.11 Phased implementation plan

| Phase | Scope | Verifiable milestone (all objective gates via CI; listening as stated) |
|---|---|---|
| A0 Decisions (now) | ADRs: synthesis architecture (this report), propagation (09 + amendments), QA (10 + §8.9). Cross-domain contracts: shared e(v), sheet h_nom, event schema with 03. Start the recording programme. Add loudness-matched and calibrated copies of the 08 listening set | ADRs merged; event schema reviewed by the physics owner; first 30 calibrated recordings with metadata in a `refs/` store |
| A1 Offline core | `audio-qa` crate (10) with analytic vectors; `qa-render` harness with event log; resonator kernel (SoA, FTZ/DAZ); contact generator (elastic + plastic, 16× OS + FIR); sphere click; WAV backend | Gates P, D, C, Z, A, T1, O1, G-CONTACT and X1 green; 6 materials × 3 speeds rendered; **2AFC on single impacts** vs own recordings (first data, not yet a pass gate) |
| A2 Bodies and surfaces | Fragment proxy classes + bias data; Rust sparse eigensolver (B-AUD-FEM); coarse/exact async pipeline; world-surface local mobility + statistical bands; panel detection + h_nom; crackle process fitted to recordings | G-PROXY, G-INSITU and G-EV green; B-AUD-FEM within 2× of scipy; **2AFC pass on single impacts and 10-hit sequences** for stone, concrete, wood, metal, glass |
| A3 Collapse | Event extraction from 03 rigid bodies, granular flux, cosmetic spawn records; tier A/B/C LOD; ensemble renderer; deterministic voice budget; constant-latency scheduler | G-ENS, G-LOD-DET, G-SCHED and G-BOUNCE green; a scripted 60 s collapse renders deterministically and within the §8.6 low-tier budget on the reference machine; **2AFC on collapse excerpts** vs recorded demolition foils |
| A4 Space and runtime | 09 propagation + amendments (clusters, impulsive ER, ground tap, two-sided radiation); HDR + limiter; HRTF and ambisonics; cpal bring-up, then native backends | 09 T1–T13 green; G-BUDGET on a low-tier PC; propagation update after an edit ≤ 1 tick for audible sources; **MUSHRA-lite room set** (stone room, hall, outdoors) |
| A5 Continuous and environmental | Scrape, roll, stick-slip; water (bubbles, drops, rain); wind (tones, cavities, foliage); fire; explosions; footsteps; far-field ambience; structure low modes | Per-class 2AFC vs recordings: impacts and contact pass; water, wind and fire **reported** (these may need the optional texture layer); zero-sample CI green |
| A6 Developer layer and calibration | Clip import + QA; Replace, Layer, Fit and Grain modes; `vox-audio-fit`; ABX recalibration of all [ASSUMPTION] thresholds; hero-bank refinement | G-IMPORT and G-ZERO green; Fit-mode bank of a recorded object passes 2AFC against its own recording; thresholds versioned |

---

## 9. Remaining quality risks

| Risk | Why it could still sound synthetic | Mitigation | Owner |
|---|---|---|---|
| Crackle model reads as "added noise" | Energy fraction and event statistics are unknown | Fit to recordings; 2AFC on impacts; ABX on crackle level | Synthesis |
| Proxy bias differs for real fracture patterns | Voronoi cells are rounder than real fragments | Re-measure G-PROXY on 03's actual fracture output | Synthesis + physics |
| Statistical surface sounds "hissy" at low event rates | Band noise without modal structure | Explicit modes below the crossover; ABX on the crossover | Synthesis |
| HDR window pumps | Window motion is audible | Slow release, gain-reduction logging, ABX | Runtime |
| Fire and water stay below the 2AFC bar | Turbulent and two-phase sources are the hardest physically | Optional recorded texture layer (Grain mode); report honestly | Synthesis |
| Physics does not resolve chatter (soft contacts at "contact hertz 30", 4 substeps) | Rocking impacts merge or smear | G-BOUNCE; a physics benchmark for TOI event timing (cross-domain) | Physics |
| Generic-HRTF externalisation | In-head localisation | 09 R8; speaker session in listening tests | Propagation |
| Patent exposure on air-graph pathing | Legal, not sonic | Counsel review (09) | Owner |
| Recording programme slips | Without references, no gate can pass | Treat as a phase-A0 dependency; license foils if needed | Owner |

## 10. Proposed tests

1. **B-AUD-FEM.** Rust sparse eigensolver vs scipy on the Proto A fragment set, plus 03's real
   fracture output. Report time vs DOF, and accuracy vs a 2× refined mesh.
2. **T-PROXY.** G-PROXY over at least 1000 fragments from 03's fracture generator: distribution of
   f₁ ratio, first-10-mode cents and mode count, before and after bias and density correction.
3. **T-CONTACT.** Elastic-plastic generator vs analytic limits:
   - p_y → ∞ reproduces Hertz τ within 0.5 %;
   - energy balance (KE_in − KE_out = plastic work) within 0.1 %;
   - e(v) fitted to recorded drop tests within ±0.03.
4. **T-SURF.** Statistical vs modal slab (Proto C) in Rust: band energy median within ±1.5 dB above
   the crossover. Two-face emission is energy-consistent.
5. **T-INSITU.** Recorded in-situ taps vs the model's η_tot(f) per construction class (G-INSITU).
6. **T-ENS.** Ensemble renderer vs explicit per-event rendering at 100–2000 events/s:
   - loudness difference < 0.5 LU (08 T17);
   - band energy within ±1.5 dB;
   - sparse-regime onset rate within ±10 %.
7. **T-SCHED.** Constant-latency scheduler: onsets exact under random worker delays up to 1 tick;
   real-time vs offline tier decisions identical.
8. **T-COLLAPSE.** Scripted 60 s building collapse: CPU per tier, voices per tier, determinism hash,
   and a listening set.
9. **T-2AFC.** The §8.10.1 protocol, run per phase.
10. **T-SHEET.** Panels with h_nom vs the 2.5 cm-voxel default: f₁ ratio equals h_nom/h_voxel
    (plate theory) within 2 %.

---

## 11. References

Tags as in the legend. Report-internal references are to `docs/research/`.

1. Report 08, `docs/research/08-audio-synthesis.md` [READ]
2. Report 09, `docs/research/09-audio-propagation.md` [READ]
3. Report 10, `docs/research/10-audio-quality-assurance.md` [READ; working tree at review time, since committed]
4. Report 03, `docs/research/03-physics-destruction.md` §1, §2, §6 [READ]
5. `docs/audio/prototype-08-modal/README.md` [READ, before and after commit 5763374]
6. Clarke et al., "RealImpact: A Dataset of Impact Sound Fields for Real Objects", CVPR 2023, https://arxiv.org/abs/2306.09944 (PDF via export.arxiv.org) [READ: materials, setup]
7. "Normal Collisions of Spheres: A Literature Survey on Available Experiments", https://arxiv.org/abs/1204.0001 [READ: Thornton–Ning parametrisation, Lifshitz & Kolsky 1964 summary]
8. Thornton, C. "Coefficient of Restitution for Collinear Collisions of Elastic-Perfectly Plastic Spheres", J. Appl. Mech. 64(2):383–386, 1997, https://doi.org/10.1115/1.2787319 [SNIPPET: bibliographic; model details RECALLED]
9. Johnson, K. L. *Contact Mechanics*, Cambridge University Press, 1985 (yield at p₀ = 1.6Y; v_y constant ≈ 26) [RECALLED; the constant re-derived here]
10. Equivalent rectangular bandwidth, https://en.wikipedia.org/wiki/Equivalent_rectangular_bandwidth [READ]
11. Cremer, Heckl, Petersson, *Structure-Borne Sound* (infinite-plate mobility 1/(8√(Dρh))) [RECALLED; equality with mean modal mobility DERIVED here]
12. EN 12354-1 (in-situ total loss factor η_tot = 0.01 + 1/√f for heavy elements) [RECALLED, not verified; search found no confirming source]
13. Chalmers master's theses on structural reverberation time in concrete floors, https://odr.chalmers.se/ [SNIPPET]; Institute of Acoustics papers on floor loss factors, https://www.ioa.org.uk/ [SNIPPET]
14. Lloyd, Raghuvanshi, Govindaraju, "Sound Synthesis for Impact Sounds in Video Games", I3D 2011, https://www.microsoft.com/en-us/research/?p=309038 [SNIPPET]
15. Pauletto & Barahona, "Perceptual Evaluation of Modal Synthesis for Impact-Based Sounds", SMC 2019, https://www.smc2019.uma.es/articles/P1/P1_05_SMC2019_paper.pdf [SNIPPET]
16. Picard, Tsingos, Faure, "Retargetting Example Sounds to Interactive Physics-Driven Animations", AES 35th Conf., 2009, https://hal-univ-tlse3.archives-ouvertes.fr/INRIA/inria-00394469v2 [SNIPPET]
17. Sethna, Dahmen, Myers, "Crackling Noise", Nature 410:242–250, 2001, https://arxiv.org/abs/cond-mat/0102091 [SNIPPET]
18. Acoustic-emission b-value in concrete (Carpinteri et al.; Sagar 2018), https://staff.polito.it/alberto.carpinteri/papers/CARPINTERI_2009_N.521_CSF.pdf [SNIPPET]
19. Moss, Yeh, Hong, Lin, Manocha, "Sounding Liquids", ACM TOG 29(3), 2010, https://gamma.cs.unc.edu/SoundingLiquids/ [SNIPPET; host blocked]
20. Xue, Aronson, Wang, Langlois, James, "Improved Water Sound Synthesis using Coupled Bubbles", ACM TOG 42(4), 2023, https://graphics.stanford.edu/papers/coupledbubbles/ [SNIPPET]
21. Chadwick & James, "Animating Fire with Sound", SIGGRAPH 2011, https://doi.org/10.1145/2010324.1964979 [SNIPPET, via 08]
22. Clerwall, "How High Dynamic Range Audio Makes Battlefield: Bad Company Go BOOM", GDC 2009, https://www.ea.com/frostbite/news/how-hdr-audio-makes-battlefield-bad-company-go-boom [SNIPPET]; "Finding your way with HDR audio in Wwise", https://designingsound.org/2013/06/finding-your-way-with-high-dynamic-range-audio-in-wwise/ [SNIPPET]
23. A Sound Effect, Battlefield 6 audio interview, https://www.asoundeffect.com/battlefield-6-game-audio/ [SNIPPET]; GDC 2026 "The Acoustics of Battlefield 6", https://schedule.gdconf.com/session/the-acoustics-of-battlefield-6/914997 [SNIPPET]; TechRadar, https://www.techradar.com/gaming/we-go-to-great-lengths-to-record-real-sounds-battlefield-6-team-reveals-they-shot-up-cars-and-destroyed-shipping-containers-to-capture-authentic-audio [SNIPPET]; EA forum posts on BF6 distant audio, https://forums.ea.com/ [SNIPPET, anecdotal]
24. GameSpot, "The Last Of Us Part 2 Sound Designer Explains How They Made Breaking Glass Sound So Good", https://www.gamespot.com/articles/the-last-of-us-part-2-sound-designer-explains-how-/1100-6479127/ [SNIPPET]; A Sound Effect TLOU2 interview, https://asoundeffect.com/the-last-of-us-part-ii-sound/ [SNIPPET]
25. GDC Vault, "Aural Immersion: Audio Technology in The Last of Us", 2014, https://www.gdcvault.com/play/1020444/Aural-Immersion-Audio-Technology-in [SNIPPET: listing only]
26. Red Dead Redemption 2 audio press coverage, https://news.yahoo.com/music-red-dead-redemption-2-050000775.html [SNIPPET]
27. Teardown audio: Tonalitet project page, https://www.tonalitet.com/project/teardown/ [SNIPPET]; reviews, https://www.pcgamer.com/teardown-review [SNIPPET]
28. Tsingos, Gallo, Drettakis 2004, perceptual audio rendering of complex virtual environments, https://doi.org/10.1145/1015706.1015710 [SNIPPET, via 08]
29. US 9,937,422 B2, https://patents.google.com/patent/US9937422 [SNIPPET, via 09]
30. Miller & Pursey 1954, radiation from a point source on an elastic half-space [RECALLED]
31. Delany & Bazley 1970, https://doi.org/10.1016/0003-682X(70)90031-9 [RECALLED, via 10]
32. ITU-R BS.1534 (MUSHRA), EBU R37, ITU-R BT.1359 [READ in report 10 via Wikipedia]
33. Microsoft IAudioClient3 low-latency shared mode [RECALLED]
