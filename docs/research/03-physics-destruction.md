# 03: Physics and structural destruction

Phase-1 research report, physics and destruction domain. Date: 2026-12-15.
Scope: rigid bodies made of voxels, connectivity after edits, structural integrity and progressive
collapse, material-specific fracture, granular matter, water, fire and smoke, conservation
accounting, determinism, CPU/GPU partitioning and frame-time stability under extreme destruction,
persistent rubble and additive construction.

This report builds on report 01 (2.5 cm voxels; 8³ bricks whose 512-bit occupancy mask is stored
as eight `u64` words, one per 4³ block ("N2 layout"); 64³ chunks; sparse simulation planes;
per-fragment local SBTs; mass-conserving fragment bake "N3"; bit-parallel connectivity "N8").

**Evidence legend** (same as report 01):

- **[READ]**: I read the source in this session (full text, the cited part, or the code).
- **[SNIPPET]**: I saw only a search-engine snippet or an abstract excerpt.
- **[RECALLED]**: from memory. Not verified here; check before it drives a decision.
- **[MEASURED]**: produced by the throwaway prototype of §4.1 on this machine.
- **[ESTIMATE]**: derived arithmetic, with the derivation shown.

---

## 1. Summary and recommendation

**Recommendation: one CPU-authoritative, deterministic simulation built on a single shared graph,
the brick-component graph (BCG). All GPU physics is cosmetic.**

1. **Authority.** All gameplay-relevant physics state lives on the CPU in integer form or in f32
   with fixed evaluation order. This covers voxels, fragments, bonds, fluid volume, heat and fuel.
   The GPU only runs cosmetic layers: spray, dust, smoke detail and small debris. The reasons:
   - cross-vendor GPU float results are not reproducible;
   - readback adds 1–3 frames of latency;
   - on LOW-tier GPUs, rendering already uses the whole frame.
2. **BCG.** The graph has two parts:
   - *Nodes* are the 6-connected components of each 8³ brick (20 cm), labelled bit-parallel.
   - *Edges* are face contacts between nodes. Bond area = `popcount(faceA & faceB)` × (2.5 cm)².

   Connectivity, structural analysis, mass properties, fracture localisation and wake-ups all
   use this one graph. Measured on a 12.5 M-voxel concrete building:
   - labelling: 0.6 µs per brick;
   - full-graph connectivity BFS: **2.3–4.0 ms**, against **215–382 ms** for a scalar voxel BFS
     (≈ 65–95× faster when compared within the same run);
   - detached-fragment voxel counts are identical to the voxel BFS [MEASURED, §4.2].
3. **Structural integrity uses a layered model, cheapest layer first:**
   - **L0** connectivity (detached parts fall);
   - **L1** a max-flow "neck" check (capacity = strength × bond area);
   - **L2/L3** a 6-DOF rigid-body-spring model (RBSM) on the BCG with tension, compression and
     shear limits per material.

   Facts that shape this design:
   - **Bending tension dominates.** Self-weight crushing of concrete needs 1.27 km of height,
     while a 20 cm unreinforced concrete slab can cantilever only 2.9 m [ESTIMATE, §2]. Scalar
     "load-flow" and "span count" heuristics therefore miss the main real failure mode.
   - **RBSM accuracy.** It reproduces Euler–Bernoulli cantilever root stress within −7.5…+6%
     [MEASURED].
   - **Global solve cost.** A 20 cm global solve needs ~800 block-Jacobi PCG iterations, or ~200
     with a two-level preconditioner, on a 27.6 k-node building: **seconds** of single-core time
     in the f64 prototype [MEASURED].
   - **Coarse graphs miss peaks.** 40 cm / 80 cm node graphs underestimate peak tension by
     55% / 77% [MEASURED].
   - **Frozen-boundary local solves miss peaks too.** They underestimate peak tension by 28–56%
     unless the region covers a large part of the structure (−8% at 6 m radius)
     [MEASURED, §4.3].

   **Consequence:** L2/L3 runs as a *continuous, warm-started, time-sliced background solve per
   structure* (the NVIDIA Blast pattern [READ]) with a better multilevel solver (benchmark
   B-ST-1). Its latency, about 0.3–2 s, appears in game as "creaking before collapse". L0/L1 give
   the instant responses.
4. **Rigid bodies.**
   - **Solver:** substepped soft-constraint impulse solver ("Soft Step"/TGS-Soft), as adopted by
     Box2D v3, Rapier and Avian [READ/SNIPPET]. Not XPBD (friction and energy problems reported,
     plus a patent concern [READ]) and not plain PGS.
   - **Collision:** voxel point-shell (Boeing VPS lineage) against brick-mask occupancy, with
     smooth normals from the occupancy gradient.
   - **CCD:** speculative contacts.
   - **Islands:** built deterministically with union-find, with sleeping.
5. **Fracture is material-specific and voxel-native.**
   - It runs only inside bonds that L1–L3 (or an impact) declare failed.
   - Brittle materials use impact-aligned Voronoi cells with power-law sizes; glass uses radial
     and concentric cells; wood uses an anisotropic grain metric that produces splinters.
   - Metals form plastic hinges in the bond graph rather than fragments.
   - A global fragment budget sets the fragment-size LOD.
6. **Granular matter: integer cellular automaton on 10 cm cells**, which are exactly one N2 4³
   block: solid fraction = `popcount(u64)`. A rest-angle rule gives slopes. DEM and MPM are too
   expensive to be authoritative at this scale (§4.6). MPM stays an optional HIGH-tier cosmetic
   effect.
7. **Water: integer virtual-pipe height field (2.5D)** for lakes, rivers and floods, plus an
   integer 3D cellular automaton for falling and enclosed water.
   - Measured **8–11 ns per column-step** on one core.
   - Volume is **exactly** conserved, and the state hash is identical across runs [MEASURED].
   - Splash particles are cosmetic but carry ledgered volume (idea N7).
8. **Fire and smoke.** Each voxel has combustion state (fuel, temperature) in a simulation plane.
   A coarse 40 cm Eulerian air grid carries temperature, smoke and O₂ on the CPU at 10–20 Hz;
   high-resolution smoke is GPU-cosmetic.
9. **Conservation.**
   - **Mass:** an exact integer per-material ledger across the world, fragments, fluids,
     particles and combustion products.
   - **Energy:** a ledger with stated tolerances (§6.6).
10. **Determinism.** Integer arithmetic for every grid simulation. f32 with strict discipline for
    rigid bodies and RBSM: no FMA contraction, own transcendental functions, fixed reduction
    trees, and work partitioning defined by the data, not by the threads. Jolt reports ≈ 8% cost
    for cross-platform determinism [READ].
11. **Frame-time stability.** Every subsystem has a per-tier core-ms budget and a latency class
    (immediate, 1-frame, async). Under overload the engine degrades fidelity: larger fragments,
    coarser fluid columns, longer structural latency. It never lets the frame time slip.
12. **Persistence.** Settled fragments bake into static voxels using report 01's mass-conserving
    N3. Baked rubble gets a "loose" flag: no tensile bonds, and the granular CA may move it. One
    mechanism therefore covers rubble persistence, granular piles and rebuilding.

**Against the reference engine (yoshie3000) [READ].** Its physics has these gaps:

- **Collisions.** It has no body–body collision. Each body uses ≤ 96 sample contacts against the
  world, normals come from 6 probes, and the solver runs 3 iterations.
- **Non-determinism.** Work is time-sliced by wall clock (`std::chrono` budgets), and
  `std::async` analysis jobs finish at unpredictable times. Fire iterates an `unordered_map`
  while drawing random numbers.
- **Write-back.** Each voxel is splatted at 8 sub-positions into empty cells, which is not
  mass-conserving.
- **Structure.** Structural logic is a tree-specific bending test plus a timber footing
  heuristic.

Every one of these gaps is addressed above.

---

## 2. Requirements derived from the goals

| # | Requirement | Derivation / source |
|---|---|---|
| P1 | Voxel masses are small and exact. | m_v = ρ·(0.025 m)³ = ρ·1.5625e-5 m³: concrete (2400) 37.5 g, pine (500) 7.8 g, steel (7850) 123 g, water 15.6 g [ESTIMATE; densities are assumptions]. |
| P2 | Structures are large. | The measured test building (3 storeys, 11.2 × 10 × 11.2 m, 20 cm walls and slabs) has **12,487,008 voxels = 468 t** and 27,648 non-empty bricks [MEASURED]. A city block is 10–100× that. |
| P3 | Bending/tension must be modelled; scalar load flow is not enough. | Cantilever of thickness h under self-weight: σ_max = 3ρgL²/h, so L_crit = √(f_t·h / 3ρg). For concrete with f_t = 3 MPa (Wikipedia: 2–5 MPa [READ]): **1.03 m at h = 1 voxel, 2.91 m at h = 20 cm**. Root shear for L = 4 m is only ρgL = 94 kPa. A shear/compression-only model never fails it, but bending does (5.2 MPa measured, §4.3). |
| P4 | Compression failure matters only under concentrated or dynamic load. | Self-weight crush height H = f_c/ρg = 30 MPa / (2400·9.81) = **1,274 m** [ESTIMATE]. One voxel face carries 18.75 kN (1.9 t) in compression and 1.9 kN in tension. A 468 t building "held by one voxel" (the Teardown criticism, §3.2) fails by ≈ 250× in any strength model. |
| P5 | Extreme destruction creates 10³–10⁵ potential fragments. | Fully fracturing the 12.49 M-voxel building with a mean fragment edge of 15 / 30 / 60 cm gives 12.49 M / (6³ / 12³ / 24³) = **57.8 k / 7.2 k / 0.9 k** fragments [ESTIMATE]. Fragment count must be budget-controlled (fragment LOD). |
| P6 | Physics frame budget (an assumption; to be agreed with the other domains). | At 60 Hz: LOW ≈ 8 core-ms per frame (2 workers × 4 ms), MID ≈ 16, HIGH ≈ 40 (10 workers). The main-thread synchronous part is ≤ 1 ms. |
| P7 | Determinism is a hard rule. | AGENTS.md rule 4 requires bit-reproducibility on the same build/platform. Cross-platform determinism is a stretch goal, needed for lockstep multiplayer. Teardown's multiplayer relies on determinism because voxel deltas are too large to send [SNIPPET]. |
| P8 | Mass conservation within stated tolerance. | Goal text. Voxels, fluids and granular matter use integer units (tolerance 0). Energy uses a ledger with bounded numerical gain (§6.6). |
| P9 | Simulation locality and LOD. | Water, granular and fire are only active near the camera and near events. Everything else sleeps. A 1 km² lake at 10 cm columns is 10⁸ columns ≈ 1 s per step at the measured 10 ns (§4.4), so a dense global update is impossible. |
| P10 | Machine-readable inspection. | Every solver emits JSON statistics: iterations, residuals, failed bonds, ledger deltas. Each optimisation has a simple reference implementation (rule 3). |
| P11 | Audio coupling. | Audio synthesis (report 09) needs contact impulses, relative speed, material pairs, contact patch size, fracture energy, splash volume and combustion rate, as typed events from physics. |
| P12 | Navigation coupling. | NPC navigation through destroyed areas needs "settled" events and dirty regions after collapse and bake. |

---

## 3. Survey of approaches

### 3.1 Reference engine (yoshie3000/voxel-engine) [READ]

`src/game/Destruction.{h,cpp}`, `Fire.{h,cpp}` and `docs/ARCHITECTURE.md` were read and not
executed. Their main mechanisms:

**Cut and analyse.** A cut removes voxels inside a sphere, filtered by a material class. A
background `std::async` job then flood-fills from the shell of the cut:

- it walks depth-first, preferring downward steps;
- reaching stone or soil counts as "anchored";
- a flood that grows past a cap (250 k voxels for timber) is also treated as anchored.

**Structural tests.**

- *Trees:* a bending check on the thinnest cut layer. It compares weight × lever arm against
  K × H × Z, where Z is the section modulus computed from the remaining voxels and K = 9 is a
  tuned constant. A failing tree is then simulated as a hinge about the edge of the remaining
  wood.
- *Built timber:* it falls if its centre of mass lies outside the footing AABB plus 2.5 voxels,
  unless its surface is mostly gripped by its surroundings.

**Rigid bodies.**

- The inertia tensor comes from the voxels.
- Contacts use ≤ 96 sample points on the exposed wood, tested against world occupancy. The normal
  comes from 6 occupancy probes.
- The solver runs 3 sequential-impulse iterations with friction μ = 0.7 and ad-hoc damping.
- There is no body–body collision.
- A body comes to rest after 0.5–1 s, or after a 6–14 s timeout.

**Write-back.** A body is written back by splatting 8 sub-samples per voxel into empty cells.
Work per frame is limited by a **2.5 ms wall-clock budget** in `update()`, so results depend on
timing.

**Fire.** Fire works on 4³-voxel cells stored in an `unordered_map`. It spreads with fixed
direction probabilities and drops ash.

The design is pragmatic and was never measured on real hardware. None of it is deterministic or
conservative.

### 3.2 Shipped games

- **Teardown (Tuxedo Labs).**
  - Objects are voxel volumes on regular grids, simulated by a custom engine. Multiplayer sync
    relies on determinism [SNIPPET: 80.lv interviews].
  - Reviews note that structural stability was historically absent: a building stays up if one
    voxel touches the ground [SNIPPET: PC Gamer]. A structural-integrity prototype was shown
    publicly, with no published algorithm [SNIPPET: 80.lv].
  - I could not read Gustafsson's blog (host blocked). Details of Teardown's collision and solver
    are therefore unverified.
- **Red Faction: Guerrilla (Geo-Mod 2.0).** Pre-broken meshes linked into a stress-based collapse
  model. "Large buildings with few supports must collapse" was a design requirement
  [SNIPPET: GDC 2009 write-up, Red Faction wiki].
- **Noita.**
  - Pixel cellular automaton in 64×64 chunks, each with a dirty rectangle. Chunks are updated in
    a checkerboard pattern for multithreading.
  - Rigid bodies use Box2D, with pixel clusters triangulated into polygons
    [SNIPPET: 80.lv, GDC 2019 talk page].
- **7 Days to Die.** Per-block "max load" and mass. The allowed unsupported run is
  ⌊max_load/mass⌋ blocks, e.g. brick 65/13 = 5 [SNIPPET: fandom wiki]. This is a pure span-count
  heuristic, independent of thickness (contrast P3).
- **Space Engineers.** Community posts state that grids have no stress model; SE2 proposals ask
  for one [SNIPPET].
- **Far Cry 2.** Grid-based fire: cells have hit points and damage their neighbours, with
  per-material lifetimes tuned for fun over realism [SNIPPET].
- **Breath of the Wild** "chemistry engine" (GDC 2017): rule-based element interactions
  [RECALLED].
- **NVIDIA Blast** (READ: `NvBlastExtStressSolver.{h,cpp}` in NVIDIA-Omniverse/PhysX).
  - A support graph of chunks and bonds.
  - A `ConjugateGradientImpulseSolver` computes 6-DOF (linear + angular) bond impulses, with
    `maxSolverIterationsPerFrame` (default 25), warm start and optional graph reduction.
  - Bond stresses: normal (compression/tension) = linear impulse · n / area; shear from the
    tangential part; bending and twist are converted with a 2/nodeDist factor and added in.
  - Each mode has elastic and fatal pressure limits in pascals.

  Blast is the closest published analogue of the L2 design here.
- **Digital Molecular Matter** (Parker & O'Brien 2009): corotational tetrahedral FEM with
  fracture, shipped on Xbox 360/PS3 [SNIPPET].

### 3.3 Rigid-body solvers and engines

| Solver | Key property | Evidence |
|---|---|---|
| PGS / sequential impulses (Catto 2005) | Velocity-level, warm-started. Weak at high mass ratios; needs many iterations for stacks. | [RECALLED] |
| TGS-Soft / "Soft Step" | Substeps, soft constraints (spring-damper in the bias), "relax" pass. Box2D v3's solver, born from Solver2D. Handles "higher mass ratios, longer chains, larger stacks" than v2.4. | [SNIPPET: Box2D v3.0 release post]; Solver2D implements Jacobi, PGS, PGS_NGS(_Block), PGS_Soft, TGS_Soft, TGS_Sticky, TGS_NGS, XPBD and SoftStep side by side [READ: `src/solvers.h`] |
| Small Steps (Macklin et al. 2019) | n substeps × 1 iteration beats 1 step × n iterations for stiff systems. | [SNIPPET: abstract, DOI 10.1145/3309486.3340247] |
| XPBD (Macklin 2016; Müller et al. 2020 for rigid bodies) | Position-level, compliance-based, quasi-explicit, works on the latest constraint directions. | [SNIPPET: SCA 2020 abstract] |
| Avian (Bevy) | Switched from XPBD to TGS-Soft. Reasons: position-level overlap resolution is energetic, friction is less robust, results are order-sensitive, and there is an NVIDIA patent concern. Cites Solver2D: "TGS Soft surpasses almost every other solver in nearly all tests". | [READ: issue #346] |
| Rapier | Moved to a TGS-Soft-like solver; v0.29 removed the legacy PGS solver. Cross-platform determinism via `enhanced-determinism` (no SIMD, own math). Has a `Voxels` shape with neighbour-state flags against internal edges (parry). | [READ: CHANGELOGs; SNIPPET: determinism docs] |
| Jolt | Islands rebuilt every step (lock-free, O(N)). A large-island splitter uses greedy colouring of constraint batches (Chen et al.). Linear-cast CCD. Sleeping via bounding-sphere tracking. Cross-platform determinism costs ≈ 8% and needs `-ffp-contract=off`, consistent FTZ/DAZ and own trig functions. | [READ: Docs/Architecture.md] |
| VBD / AVBD (Chen et al. 2024; Giles, Diaz, Yuksel 2025) | Vertex-level Gauss-Seidel on the variational implicit Euler form. AVBD adds augmented-Lagrangian stiffness ramping for rigid contacts and joints. Claims "millions of objects in real time" on GPU. | [READ: VBD abstract; SNIPPET: AVBD] |

**Conclusion.** Use TGS-Soft with 4 substeps at 60 Hz, 1 solve and 1 relax iteration per
substep, and warm start. AVBD is the candidate for GPU cosmetic debris (§6.7).

### 3.4 Collision for voxel bodies

- **Voxmap–PointShell (McNeely, Puterbaugh, Troy 1999).** Static objects are voxmaps; the moving
  object is a shell of surface points; there is a short-range force field. It ran at 1 kHz for
  haptics [SNIPPET]. This maps directly onto our data: surface voxels of body A are tested
  against body B's occupancy (an O(1) query, 19–25 ns measured in report 01).
- **SDF sampling** (e.g. Macklin et al. 2020, local optimisation for SDF contact) [RECALLED].
  Needs a distance field per body. That is cheap for fragments (computed once) but expensive to
  maintain for the edited world.
- **Particle/sphere sets** (GPU Gems 3 ch. 29 rigid bodies as particles; FleX unified
  particles) [RECALLED]. Uniform, GPU-friendly, but contacts are bumpy at 2.5 cm.
- **parry `Voxels`**: a voxel shape with per-voxel neighbour flags so contacts at boundaries
  between adjacent voxels do not catch on internal edges, plus sparse storage [READ: CHANGELOG].
  Too general and too dependency-heavy for us, but its internal-edge rule is worth copying.

### 3.5 Connectivity after edits

Fully dynamic connectivity has polylogarithmic amortised bounds (Holm, de Lichtenberg, Thorup
2001) [RECALLED], but the constants are poor. In practice, games flood-fill from the cut surface
(the reference engine, Teardown-style splitting).

Our approach is a bounded multi-source BFS on the BCG, launched from the nodes adjacent to
removed bonds. Each search stops at an anchor, at a node already proven anchored this tick, or at
a budget. Brick-level graphs make each search 50–500× smaller than voxel searches (§4.2).

### 3.6 Structural integrity models

| Model | Captures | Misses | Cost class |
|---|---|---|---|
| Connectivity only (Teardown historically) | Free-floating parts | All strength | O(component) |
| Span count / stability (7DtD; Minecraft-style leaf decay [RECALLED]) | Overhang length | Thickness, load, moments | O(edit region) |
| Heuristic bending at a cut (reference engine) | Trees, single sections | Redundant structures | O(section) |
| Max-flow / min-cut with bond capacities [design here] | "Thin neck" overloads, compression/shear paths | Moments and tension: a cantilever passes at any length (P3) | Push-relabel, ms for 10⁴ nodes [ESTIMATE] |
| Rigid-block equilibrium LP (Whiting et al. 2009, masonry) | Compression-only interfaces, friction; lower-bound limit analysis | Elasticity; it is an LP per query | LP per structure |
| RBSM / bond graph (Kawai 1978 [RECALLED]; Blast [READ]) | Normal, shear, bending and torsion per bond; redundancy | Sub-brick stress concentrations | Sparse SPD solve, 6 DOF per node |
| Lattice / peridynamic springs (Levine et al. 2014) | Brittle crack paths; hundreds of springs per mass | Cost at our scale | Explicit, small dt |
| Corotational FEM (DMM) | Continuum accuracy | Cost; meshing voxels | Implicit solve per step |

### 3.7 Fracture

- **Prefracture** (Voronoi pieces authored offline) is standard, but not possible for an edited
  voxel world.
- **Müller, Chentanez, Kim 2013 (VACD).** Runtime fracture by aligning generic fracture patterns
  at the impact point; > 30 fps in large scenes [SNIPPET].
- **Breaking Good (Sellán et al. 2023).** Precomputed "fracture modes"; impacts are projected
  onto them [READ: abstract arXiv 2111.05249].
- **Meshless fracture** (Pauly 2005) and **brittle fracture by FEM** (O'Brien & Hodgins 1999):
  offline-class methods [SNIPPET / RECALLED].
- **Fragment sizes.** Brittle impact fragmentation follows heavy-tailed (power-law / Weibull /
  Grady–Mott) cumulative distributions [RECALLED, check before tuning].

Voxels make the geometry part of fracture trivial: a fracture pattern is just a labelling of
voxels into cells.

### 3.8 Granular matter

| Method | Notes | Evidence |
|---|---|---|
| Cellular automaton (falling sand, Noita) | O(active cells), integer, exactly conservative, but no momentum | [SNIPPET] |
| DEM (Cundall & Strack 1979) | Accurate. Needs dt ≈ 0.1·√(m/k) for stiff grains, i.e. tens of substeps. 1 m³ at 2.5 cm grains = 64 k particles × 20 substeps × ~150 ns ≈ 190 ms per frame | [RECALLED] / [ESTIMATE] |
| MPM sand (Klár et al. 2016, Drucker–Prager) | Continuum elastoplasticity | [SNIPPET] |
| MLS-MPM (Hu et al. 2018) | About 2× faster than prior MPM, adds two-way rigid coupling | [SNIPPET] |
| Real-time MPM (arXiv 2111.00699) | **1.33 M particles at 68.5 fps on 4× V100** | [READ: abstract] |
| GPU implicit MPM (Gao et al. 2018) | 4.2 M particles at 10.5 s per frame | [SNIPPET] |
| Hybrid Grains (Yue et al. 2018) | MPM–DEM coupling; 88% fewer grains, 6.84× speedup over pure DEM | [SNIPPET] |
| PBD granular (FleX, 2014) | GPU, unconditionally stable, approximate friction | [RECALLED] |

### 3.9 Fluids

- **Cellular automaton (Minecraft, Noita).** Cheap and conservative, but no pressure or momentum.
- **Virtual pipes / shallow water** (O'Brien & Hodgins 1995 [RECALLED]; Mei, Decaudin, Hu 2007
  [SNIPPET]). Height-field columns exchange flux through virtual pipes, which gives hydrostatic
  equalisation and waves on GPU or CPU.
- **Restricted tall-cell grid** (Chentanez & Müller 2011). 3D cells near the surface, tall cells
  below, multigrid Poisson; real-time at large scale on GPU. The authors note divergence is not
  removed completely [SNIPPET].
- **FLIP/APIC** (Zhu & Bridson 2005; Jiang et al. 2015) [RECALLED]. High quality, but volume
  drifts and it needs a pressure solve.
- **SPH / PBF** (Koschier et al. 2019 tutorial [READ: abstract]; Macklin & Müller 2013
  [RECALLED]). Particles conserve mass trivially, but volume is compressible at about the 1%
  level, and neighbour search is expensive.

### 3.10 Fire and smoke

- Stable Fluids (Stam 1999), visual smoke with vorticity confinement (Fedkiw, Stam, Jensen 2001)
  and fire with a blue-core reaction front (Nguyen, Fedkiw, Jensen 2002) [RECALLED].
- Games use cellular propagation: Far Cry 2 [SNIPPET]; the reference engine on 4³ cells [READ].
- Physically, wood chars at roughly 0.6–0.8 mm/min [RECALLED; Eurocode-5-type values], so one
  2.5 cm voxel layer takes ≈ 30–40 min. Gameplay needs an explicit, ledgered time scale (§6.5).

### 3.11 Determinism

- **Jolt** [READ]: same binary → deterministic. Cross-platform determinism costs ≈ 8% and needs
  precise FP, no contraction, consistent FTZ/DAZ and its own trig. Broadphase query order and
  callbacks are not deterministic and must be sorted.
- **Rapier**: locally deterministic; `enhanced-determinism` gives cross-platform determinism
  without SIMD [SNIPPET].
- **Box2D v3**: lists cross-platform determinism as a feature [READ: README].
- **Rust**: rustc does not contract a·b+c into FMA unless `mul_add` is written [RECALLED].
  Basic IEEE ops and `sqrt` are correctly rounded. `sin`/`exp`/`powf` go to platform libm and
  are *not* reproducible across platforms [RECALLED].

---

## 4. Quantitative comparison

### 4.1 Method

**Prototype.** Throwaway, about 1,090 lines of Rust with no dependencies, at
`/tmp/claude-0/s/285910156668/scratchpad/proto-physics/`. It is not in the repository.

**Build and run commands:**

```
RUSTFLAGS="-C target-cpu=native" cargo build --release
./target/release/proto-physics moments | cantilever | struct | local
./target/release/water
```

**Machine and conditions:** 4-core Xeon @ 2.30 GHz with AVX-512, 15 GB RAM, Rust 1.97.
Single-threaded, f64 in the structural solver. Repository HEAD was 7d4e149 at the time.

**Noise:** some runs overlapped with other jobs on the machine, so timings carry about ±30%
noise. Iteration counts, stresses and voxel counts are exact.

**Correctness checks built into the prototype:**

- On 2,000 random bricks, the bit tricks are compared against naive references: face gather,
  bit-plane moments and component partition.
- Detached voxel counts from the graph method are compared against a scalar voxel BFS.
- A cantilever is compared against beam theory.

**Scene.** A three-storey concrete building:

- 11.2 m × 11.2 m footprint, 10 m tall, on a 0.2 m foundation slab (anchored);
- 20 cm exterior walls with 1.2 m windows, 20 cm slabs, 40 cm columns on a 3.2 m grid, and a
  15 cm interior wall with a door;
- 12,487,008 voxels in 27,648 bricks.

**Scenarios:**

- **A:** 1 m-radius blast at an interior ground-floor column (20,208 voxels removed, 44 dirty
  bricks).
- **B:** all ground-floor supports under a 4.8 × 4.8 m corner removed.
- **C:** B plus full-height cuts that detach the corner.

**Material model (RBSM):**

- Nodes are rigid with 6 DOF.
- Bond tractions are t = D·δ(p) with k_n = E/h and k_s = G/h, where h = the distance between
  node centroids.
- Bond rotational stiffness K_θ = −Σ_p [r]× D [r]× a comes from the voxel-face sample points.
  This is what gives bending resistance with only one node across a slab's thickness.
- Material constants: E = 30 GPa, ν = 0.2, f_t = 3 MPa, f_c = 30 MPa, cohesion 6 MPa (assumed),
  μ = 0.6 (assumed).
- Failure criterion: Mohr–Coulomb with a tension cut-off, evaluated at every voxel-face sample
  point of a bond.

### 4.2 Connectivity [MEASURED]

| Operation | Result |
|---|---|
| Bit-parallel brick-component labelling (6-connected, dilation within mask) | 27,648 bricks in 15.5–16.8 ms = **0.56–0.61 µs/brick**; mean 21.0 dilation steps (= Manhattan diameter of a full brick; a "full brick" fast path removes them) |
| Relabel 44 dirty bricks after blast A | **0.012 ms** |
| BCG build, full, including bond integrals | 57–74 ms (unoptimised; an incremental update touches only dirty bricks: ≈ 44/27,648 × 70 ms ≈ 0.1 ms [ESTIMATE]) |
| Graph connectivity (CSR build + BFS from anchors), 27.6 k nodes / 57.7 k edges | **2.3–3.5 ms** (≈ 65–90× faster than the voxel BFS in the same run) |
| Scalar 6-connected voxel BFS, same building | **219–256 ms** (12.49 M voxels) |
| Scenario C detach | Graph: 2,817 nodes / 1,417,728 voxels (53 t) detached in 2.7–4.0 ms. Voxel BFS: the same 1,417,728 voxels in 215–382 ms |

### 4.3 Structural solve [MEASURED unless marked]

**Validation, cantilever** (a 0.2 m thick, 1 m wide slab off a rigid tower; f64 PCG to 10⁻⁸):

| L | RBSM root σ_t | Euler–Bernoulli 3ρgL²/h | EB at outer voxel centre | Fails at f_t = 3 MPa? |
|---|---|---|---|---|
| 2 m | 1.307 MPa | 1.413 | 1.236 | no |
| 3 m | 2.943 MPa | 3.178 | 2.781 | no (borderline) |
| 4 m | 5.229 MPa | 5.651 | 4.944 | **yes** |

**Building, 20 cm nodes (27,648 nodes, 57,708 bonds; one matvec = 1.3–2.3 ms):**

| Preconditioner | Iterations to 10⁻² / 10⁻³ / 10⁻⁴ | Matvecs at 10⁻² | Prototype time at 10⁻² |
|---|---|---|---|
| Block-Jacobi (6×6) | 798 / 1,510 / 2,021 | 799 | 2.1–3.3 s |
| Two-level additive (rigid modes of 8³-brick aggregates, 360 × 6 coarse DOF) | 377 / 544 / 686 | 378 | 6.3 s (dense coarse solve dominates) |
| Two-level symmetric multiplicative (ω = 0.6) | 196 / 286 / 366 | 591 | 5.0–5.7 s (dense coarse solve dominates) |

- **Scenario B:** block-Jacobi needs 1,631 iterations; two-level multiplicative needs 211.
- **Warm start** from the pre-damage solution: initial relative residual 4.9–5.4, and it saves
  only 6.6–7.6% of iterations (A: 203 → 188; B: 211 → 195; B with block-Jacobi: 1,631 → 1,524). The released support force is concentrated and has to propagate
  through the whole structure.
- **Stress results:** peak values at 10⁻² differ from those at 10⁻⁴ by < 0.2%, so a loose
  tolerance suffices for failure tests.
  - intact: max tension 1.75, compression 1.92, shear 0.58 MPa;
  - A: 1.73 / 1.90 / 0.57 MPa;
  - B: 1.80 / 3.15 / 0.92 MPa;
  - **no bond fails** in any scenario.

  Walls act as deep beams. Real unreinforced concrete is very redundant, which matters for game
  feel (§8).

**Coarser node LOD** (same physics on 40 cm and 80 cm blocks):

| Node size | Nodes | BJ iterations / time to 10⁻² | Peak tension, intact / B | Error vs 20 cm |
|---|---|---|---|---|
| 20 cm | 27,648 | 798 / 3.3 s | 1.75 / 1.80 | — |
| 40 cm | 6,824 | 444 / 0.30 s | 0.79 / 0.90 | **−55% / −50%** |
| 80 cm | 1,476 | 332 / 0.044 s | 0.40 / 0.55 | **−77% / −69%** |

**Local subdomain solve.** Nodes within radius R of the damage are free; everything outside is
frozen at the pre-damage displacement. Peak tension is compared inside R − 0.6 m:

| Case | R | Active nodes | Iterations | Local peak / global peak |
|---|---|---|---|---|
| A | 3 m | 778 | 136 | 0.52 / 1.19 (−56%) |
| A | 4.5 m | 3,559 | 760 | 0.75 / 1.44 (−48%) |
| B | 3 m | 910 | 350 | 0.85 / 1.17 (−28%) |
| B | 4.5 m | 3,897 | 755 | 0.92 / 1.65 (−44%) |
| B | 6 m | 7,020 | 963 | 1.52 / 1.65 (−8%) |

**Interpretation.**

- Both cheap LODs are **unconservative**. Coarse nodes average away stress concentrations;
  frozen boundaries are too stiff.
- Stress *magnitudes* therefore have to come from the fine graph, solved globally per connected
  structure.
- **Projected engine cost [ESTIMATE].** f32 SoA SIMD matvec at ≈ 6 ns/edge (against ≈ 25–40
  ns/edge measured in scalar f64) gives ≈ 0.35 ms per matvec on 57.7 k edges. Add a banded or
  sparse coarse solve (≈ 0.1–0.3 ms), so one two-level iteration ≈ 1.3 ms.
- **200 iterations ≈ 0.26 core-seconds per building per damage event** — far above a frame, so
  the solve must be asynchronous.
- A true multilevel AMG would typically need tens of iterations [RECALLED]. Benchmark B-ST-1
  decides between it, the two-level scheme and sparse Cholesky with rank updates.

### 4.4 Micro-benchmarks [MEASURED]

| Kernel | Result |
|---|---|
| Brick mass moments (count, Σx, Σx², Σxy … exact integers) | Naive 225–233 ns/brick; bit-plane popcount (N2 idea below) **143–166 ns/brick** (≈ 1.4–1.6×). A 10⁴-brick fragment takes ≈ 1.5 ms single-core [ESTIMATE from measured]. |
| Integer virtual-pipe water, 512² columns (10 cm), dense update | **8.3–10.7 ns per column-step** (2.2–2.8 ms per step). Volume 819,200,000 units before and after 400 steps: **exact**. Min depth 0 (no negative water). Identical state hash across runs. |

### 4.5 Structural model comparison (theory + measurements)

| Model | Detects cantilever at 4 m (P3) | Detects "one-voxel neck" (P4) | Cost per damage event (27.6 k-node building) | Deterministic | Verdict |
|---|---|---|---|---|---|
| Connectivity (L0) | no | no | 3–4 ms full; less when bounded [MEASURED] | yes (integer) | Required, instant |
| Span count (7DtD) | no (thickness-blind) | no | µs | yes | Reject |
| Max-flow neck (L1) | no (no moments) | **yes** | ms [ESTIMATE] | yes (integer capacities) | Instant pre-filter |
| RBSM 20 cm global (L2/L3) | **yes** (±7%) | yes | ≈ 0.26 core-s (engine estimate) | yes with fixed order | Required, async |
| RBSM 40/80 cm | under-predicts by 50–77% | partly | 0.04–0.3 s | yes | Only as a multigrid level |
| Frozen-boundary local RBSM | under-predicts by 8–56% | yes | scales with R | yes | Early warning only |
| Tetrahedral FEM | yes | yes | ≫ RBSM (meshing, more DOF) | possible | Reject |

### 4.6 Granular, fluid and fire options at our scale [ESTIMATE unless marked]

| Option | Cost basis | 1 m³ active | Conservation | Determinism | Use |
|---|---|---|---|---|---|
| Granular CA on 10 cm cells (count 0–64 voxels per cell) | ≈ 10–20 ns per active cell-step (by analogy with the measured 8–11 ns pipe kernel) | 1,000 cells → ≈ 15 µs | exact | integer | **Authoritative** |
| Granular CA on 2.5 cm voxels | same per cell | 64 k cells → ≈ 1 ms | exact | integer | Near-field detail only |
| DEM, 2.5 cm grains | ~150 ns × 20 substeps | ≈ 190 ms | exact mass | f32 order | Reject |
| MPM (8 particles/cell, 5 cm grid) | 1.33 M particles real-time on 4× V100 [READ] → ≈ 0.3 M per GPU | 64 k particles | exact mass, not volume | GPU float: no | HIGH-tier cosmetic only |
| Integer virtual pipes, 10 cm columns | 8–11 ns per column-step [MEASURED] | — | exact | integer | **Authoritative** water surface |
| 3D integer water CA, 10 cm | ≈ 15–30 ns per active cell | 1,000 cells | exact | integer | Falling and enclosed water |
| FLIP/APIC | particles + Poisson solve | ≈ 8 k cells × 8 particles | drifts | GPU float: no | HIGH-tier spray only |
| Fire: per-voxel fuel/T + 40 cm air grid | ≈ 50 ns per air cell-step; 64×32×64 cells = 131 k → 6.5 ms per step at 10 Hz ≈ 1.1 core-ms per frame | — | integer energy/fuel | integer / fixed-point | **Authoritative** |

### 4.7 Rigid-body throughput budget [ESTIMATE, to be replaced by B-RB-1]

Example fragment: 30 cm (12³ = 1,728 voxels), resting on one face.

| Cost item | Derivation | Time |
|---|---|---|
| Narrowphase | 144 face points at 2.5 cm, decimated 2× to 36 points; 36 × 22 ns | 0.8 µs |
| Brick midphase | — | 0.5 µs |
| Solver | 4 contacts × 4 substeps × 2 passes × 40 ns | 1.3 µs |
| Integration and broadphase | — | 0.5 µs |
| **Total, one manifold** | — | **≈ 3 µs** |
| **In a pile (≈ 3 manifolds)** | — | **≈ 7 µs** |

Active bodies per tier at that cost:

| Tier | Budget share | Core-ms per frame | Active bodies in piles |
|---|---|---|---|
| LOW | 40% of 8 | 3.2 | **~450** |
| MID | 40% of 16 | 6.4 | **~900** |
| HIGH | 40% of 40 | 16 | **~2,300** |

Sleeping bodies cost about nothing. These counts, set against P5, force **fragment LOD**: mean
fragment ≥ 30–60 cm beyond ~20 m, small pieces become granular rubble or cosmetic dust, and rest
bodies bake quickly.

---

## 5. Novel combinations and original ideas

- **N1. Brick-component graph as the universal physics substrate.** *(Combination; low risk;
  MEASURED.)*
  - Report 01's N8 bit-parallel labelling builds the nodes. Bond areas are
    `popcount(faceA & faceB)` over 64-bit face masks; the gather is a multiply trick per z-row.
  - Bond moments come from face-mask sample points.
  - Connectivity, RBSM, mass properties and wake-ups all share it.
  - Risk: bricks with many components after heavy carving. Bricks are capped at 255 components;
    the 0 such bricks in the test scene is not representative.
- **N2. Exact integer mass properties by bit-plane popcounts.** *(Novel to my knowledge; low
  risk.)*
  - First and second moments are Σ_k 2^k·popcount(occ ∧ X_k) and
    Σ_{j,k} 2^{j+k}·popcount(occ ∧ A_j ∧ B_k), giving exact integers per material.
  - ≈ 1.4–1.6× over naive [MEASURED], with no float drift when bricks are added or removed. Edits
    update the inertia incrementally by subtracting the removed brick moments.
- **N3. Layered structural integrity L0–L3 with latency classes.** *(Combination; medium risk.)*
  - L0 connectivity and L1 max-flow neck check are instant.
  - L2 is a continuous per-structure RBSM, warm-started and time-sliced. Failures can only be
    *committed* once the local residual is below 10⁻², so a partially converged iterate never
    breaks bonds on its own.
  - L3 is a background whole-structure refresh.
  - Measured basis: §4.3. Risk: latency of up to seconds on LOW for large structures.
- **N4. Impact-to-structure coupling.** *(Combination; low–medium risk.)*
  - Contact impulses from the rigid solver are injected into L2 as transient nodal loads with a
    dynamic amplification factor. This mirrors Blast's `applyImpulse`.
  - Falling debris can therefore trigger progressive collapse.
- **N5. Failure-surface-guided voxel fracture.** *(Combination; low risk.)*
  - The failed bond set defines the crack plane(s).
  - Material patterns are evaluated only in a band of ±1 brick around them, as deterministic
    seeded cell labellings: isotropic Voronoi (stone), radial/concentric (glass), and an
    anisotropic metric with ≈ 5–10× stretch along the grain (wood).
  - Smooth fracture surfaces come free from report 01's N4 SDF residual.
- **N6. Fluid and granular cells = N2 4³ blocks.** *(Novel; low risk.)*
  - A 10 cm cell's solid fraction is `popcount` of one `u64`.
  - Settling granular cells write voxels back bottom-up in a fixed in-block order.
  - The simulation grid never needs its own geometry copy.
- **N7. Ledgered cosmetic particles.** *(Novel; low risk.)*
  - Spray, dust and debris particles that leave an authoritative field "borrow" integer units
    from the ledger. They return them deterministically at a scheduled tick and cell, computed
    by the CPU from the emission state, not from GPU readback.
  - Visual freedom without a conservation leak.
- **N8. Loose-voxel rubble.** *(Combination; low risk.)* Baked rubble keeps a 1-bit "loose" flag
  per brick, with per-voxel flags in a sparse plane:
  - no tensile or shear bonds in the BCG (compression only);
  - eligible for the granular CA when disturbed;
  - rebuildable by additive construction, which clears the flag and creates bonds after a
    material-specific cure time.
- **N9. Plastic hinges for ductile metal.** *(Novel combination; medium–high risk.)*
  - A metal bond that exceeds its yield moment becomes a plastic hinge: a soft angular joint with
    accumulated plastic rotation in the TGS solver. It tears at ultimate strain.
  - The voxels are re-rasterised along the hinge at rest using the N3 bake.
  - Visible bending without FEM.
- **N10. Budget-aware fracture.** *(Combination; low risk.)* The number of seeds is
  min(physical estimate, remaining fragment budget). Excess cells merge deterministically by
  label order, and pieces below 4³ voxels become granular or cosmetic.

---

## 6. Recommended design

### 6.1 Tick structure (fixed 60 Hz simulation tick; rendering interpolates)

1. **Apply edits.** Queued `EditOp`s are applied through report 01. This yields an `EditReport`:
   exact removed/added counts and Morton-sorted dirty bricks.
2. **Update the BCG.**
   - Relabel dirty bricks (bit-parallel) and patch their incident bonds.
   - Run L0 connectivity, as bounded BFS from seeds.
   - Extract detached components as fragments: a local SBT, mass properties from N2, a
     point-shell.
3. **Structural L1 (max-flow)** on dirty structures. On failure, mark the bonds and go to step 5.
4. **Structural L2** (async job per structure, fixed iteration quota per tick) and **L3**
   (background).
   - Committed failures enter the fracture queue.
   - Impulses from step 6 of the previous tick are injected as loads.
5. **Fracture.** Pattern labelling in the failure band (N5, N10) produces `ExtractFragment` edits
   for the next tick (1-tick latency).
6. **Rigid bodies.** One pass of broadphase and narrowphase, then 4 substeps of TGS-Soft with
   1 solve + 1 relax iteration each, then speculative CCD and islands/sleep. Contact events go
   to audio.
7. **Fields.** Fluids at 30 Hz (even ticks), granular at 30 Hz (odd ticks), fire and smoke at
   15 Hz. Each uses an active-set, checkerboard-partitioned update.
8. **Settle and bake.** Sleeping bodies with low kinetic energy for 1 s bake by N3 under a
   per-tick voxel-write budget. Rubble is flagged loose (N8).
9. **Ledger check** (debug builds every tick, release builds every 60 ticks); emit JSON stats.

### 6.2 Data structures (Rust sketch)

```rust
pub struct PhysMaterial {            // per MaterialId, loaded from data (hot-reloadable)
    pub density: f32,                // kg/m^3
    pub e_mod: f32, pub g_mod: f32,  // Pa
    pub f_t: f32, pub f_c: f32, pub cohesion: f32, pub mu: f32, // Pa, Pa, Pa, -
    pub fy: f32, pub eps_u: f32,     // ductile yield / ultimate strain (0 = brittle)
    pub anisotropy: Option<Grain>,   // wood: grain axis source + along/across strength ratio
    pub pattern: FracturePattern,    // Voronoi | GlassRadial | Splinter | Ductile | Crumble
    pub restitution: f32, pub friction: f32,
    pub burn: Option<Combustion>,    // ignition_k, heat_of_combustion_j_per_kg, char_rate, product
    pub granular: Option<Granular>,  // repose_angle, cell_capacity
}
pub struct BcgNode { brick: BrickKey, comp: u8, flags: u8, mass_q: u32 /* voxel units */,
                     moments: Moments /* exact integers, N2 */, structure: StructureId }
pub struct Bond { a: NodeId, b: NodeId, axis: u8, face: u64 /* sample mask */,
                  area_q: u16, k_theta: [f32; 6], damage: u8, state: BondState }
pub struct Structure { nodes: Range, solver: RbsmState /* x, r, p, z; level data */,
                       quota: u32, last_residual: f32 }          // one per connected anchored set
pub struct Body { frag: FragmentId /* local SBT, report 01 */, pose: Iso3f, vel: [f32; 6],
                  inv_inertia_principal: [f32; 3], inertia_frame: Quatf, shell: PointShell,
                  island: u32, sleep_timer: u16 }
pub struct Ledger { per_material: BTreeMap<MaterialId, [i64; Bucket::COUNT]>, // world, fragments, fluid, particles, products
                    energy_j: EnergyLedger }
```

**Identity and ordering rules:**

- Node and bond ids are slot ids that the simulation never observes. Ordering always uses
  `(BrickKey Morton, comp)`.
- `Structure`s are processed in order of their minimum node key.

### 6.3 Rigid bodies

- **Shape.** A fragment is a local SBT (report 01 §6.10).
- **Point-shell.** Exposed voxel centres, kept at two resolutions: 2.5 cm, and 5 cm decimated by
  2³ OR. Bricks that are fully solid on the shell carry one "macro point" per exposed face
  quadrant.
- **Narrowphase.**
  1. Midphase: brick-OBB vs brick-AABB overlap; brick masks avoid empty pairs.
  2. Query points against the other body's occupancy: world SBT point query 19–25 ns
     [report 01, MEASURED].
  3. Normals come from the occupancy gradient over 3³ (the smooth normal of report 01 §6.8).
  4. Depth comes from a bit-scan along the dominant normal axis inside the brick mask.
  5. Manifolds are reduced to ≤ 4 points per contact patch: deepest point, then maximum area.
  6. Points are keyed by voxel index for warm starting.
  7. parry's internal-edge neighbour rule avoids snagging on voxel seams.
- **Solver.** TGS-Soft, 4 substeps, contact hertz ≈ 30 and damping ratio 10 as in Box2D v3
  [RECALLED: values to tune]. Large islands are coloured into constraint batches, in a fixed
  colour order.
- **CCD.** Speculative margin = |v|·dt + 1 voxel. For shards faster than half the body extent
  per substep, use a swept-sphere DDA through the brick masks.
- **Huge fragments** (scenario C: 1.4 M voxels, 53 t): only contact-region points are queried,
  limited to bricks in the overlap. Mass and inertia come from N2 sums.
- **Sleeping.** Island kinetic and potential energy change < ε for 0.5 s. Bodies are woken by
  any dirty brick overlapping their AABB.

### 6.4 Structural L1–L3

- **L1.** Integer push-relabel on the BCG:
  - sources: node weights (mass_q × g);
  - sink: anchors;
  - capacities: min(f_c·A, (c + μσ)·A) per bond.

  If the flow is less than the total weight, the bonds of the min-cut fail.
- **L2.** RBSM as prototyped, in f32 with SoA bonds. A two-level or AMG preconditioner (decided
  by B-ST-1) uses 8³-brick rigid aggregates as the coarse space.
  - Per-tick quota: LOW ≈ 1.6 core-ms total, round-robin by priority (recent damage, distance to
    camera).
  - Bonds above the elastic limit accumulate `damage` (Blast-style elastic/fatal range).
  - A bond fails when damage saturates, or σ exceeds the fatal limit while the residual is
    < 10⁻².
- **L3.** A full refresh every N seconds per loaded structure, at background priority.

### 6.5 Fracture, granular, fluids, fire

- **Fracture.**
  - The seed density follows impact energy and stress gradient. Seeds come from a deterministic
    blue-noise sequence seeded by `hash(tick, structure, bond)`.
  - Cell labelling is done per voxel by nearest seed under the material metric.
  - The fragment-size floor is 4³ voxels. Smaller cells become granular or cosmetic dust via N7.
- **Granular.**
  - 10 cm cells (N6) store voxel counts per material in u8 (0–64).
  - Rules: fall; slide diagonally when the slope exceeds the material's tan(repose); a
    Margolus/checkerboard phase order per tick.
  - Settled cells write voxels back.
- **Water.**
  - Integer virtual pipes on 10 cm columns (as measured). Solid fraction from N6. Multi-layer
    columns for caves and overhangs.
  - A 3D integer CA for free fall and enclosed spaces. Coupling rules move volume, never create
    it.
  - Far LOD: 40 cm columns.
  - Rigid buoyancy is computed from displaced cell volume.
- **Fire.**
  - Per-voxel u8 temperature and fuel live in the damage/temperature simulation plane (report 01
    §6.9).
  - Combustion releases heat_of_combustion × burned mass into the 40 cm air grid. That grid does
    semi-Lagrangian advection, buoyancy and diffusion in fixed-point, at 15 Hz.
  - Smoke mass and the char product are ledgered.
  - A per-game time-scale multiplier is stored in the ledger, since physical char rates give
    burn-through times of 30–40 minutes per voxel layer.

### 6.6 Conservation tolerances

| Quantity | Unit | Tolerance |
|---|---|---|
| Voxel mass per material | 1 voxel | **0**, exact, all buckets |
| Water and granular volume | 1/4096 of a 10 cm cell | **0** |
| Fuel → products | ledger units | **0** |
| Mechanical energy | J | No numerical gain > 1% of the system's kinetic energy per simulated second in closed test scenes (B-RB-2). Dissipation (friction, restitution, fracture, plastic) is booked into the energy ledger. |
| Heat | fixed-point J per air cell | 0 drift aside from booked sources and sinks |

### 6.7 CPU/GPU partition and per-tier budgets

| Work | Where | LOW | MID | HIGH |
|---|---|---|---|---|
| BCG, L0/L1, bake | CPU | 1.2 ms | 2.4 | 6 |
| L2/L3 structural | CPU, async | 1.6 | 3.2 | 8 |
| Rigid bodies | CPU | 3.2 | 6.4 | 16 |
| Fluids, granular, fire | CPU | 2.0 | 4.0 | 10 |
| Cosmetic debris (AVBD/particles), spray, smoke detail | GPU | minimal | moderate | MPM/FLIP hero effects |

CPU columns are core-ms per 60 Hz frame. Overload policy, applied in this order:

1. raise the fragment-size floor;
2. coarsen fluid columns;
3. stretch structural latency;
4. shrink cosmetic counts;
5. never drop a tick.

### 6.8 Interfaces

**Needs from voxel representation (report 01):**

- `VoxelQuery` (point, brick view, overlap, raycast);
- `apply(EditOp)` → `EditReport` with mass ledger and dirty bricks;
- `ExtractFragment` / `BakeFragment`;
- the simulation planes.

**Provides:**

- **Rendering:** fragment poses; fluid heights and fill (GPU upload, dirty ranges); smoke and
  temperature volumes.
- **Audio:** typed events — contact, fracture, splash, combustion.
- **Navigation:** settle and dirty-region events.
- **Inspection:** ledger and JSON stats.

---

## 7. Proposed benchmark experiments

| ID | Question | Method | Runs here? |
|---|---|---|---|
| B-ST-1 | Which solver makes L2 fast enough? | Prototype scene plus 3 worldgen buildings. Compare BJ-PCG, two-level (banded coarse), smoothed-aggregation AMG, and sparse Cholesky with rank-k downdates per broken bond. Metrics: iterations, core-ms, memory, peak-stress error vs an f64 direct reference. | cpu |
| B-ST-2 | Is the RBSM physically sound? | Analytic suite: cantilever (done, §4.3), simply supported beam, portal frame, masonry arch thrust line (compare Whiting-style LP), and a column under eccentric load. | cpu |
| B-ST-3 | Is f32 enough, and is it deterministic? | Run the RBSM in f32 and f64; compare peak-stress difference and bond-failure sets; hash state across 1–4 threads. | cpu |
| B-ST-4 | Is L1 max-flow both instant and useful? | Push-relabel timing on BCGs of 10³–10⁶ nodes. Agreement with L2 on neck and overload cases. | cpu |
| B-CONN-1 | Incremental connectivity cost under scripted demolition | Bounded BFS vs full BFS. Worst case: one large structure hanging by a thread. | cpu |
| B-RB-1 | Rigid throughput | 10²–10⁴ voxel fragments falling into a pile: µs per body-tick, contact counts, p99 tick time with 1–4 threads. Replaces §4.7. | cpu |
| B-RB-2 | Solver quality | Voxel box stacks (10–30 high), mass ratio 1:100, ramps, friction. Compare TGS-Soft vs PGS vs XPBD on energy drift, jitter and sleep time. | cpu |
| B-RB-3 | Narrowphase choice | Point-shell vs SDF sampling vs sphere sets: ns per pair, contact count, normal smoothness, penetration error. | cpu |
| B-CCD-1 | Tunnelling | 2.5 cm shards at 50–300 m/s against 1-voxel walls; count misses. | cpu |
| B-DET-1 | Determinism matrix | Same seed and input: 1/2/4 threads, debug/release, AVX2 vs AVX-512 builds on this CPU. ARM needs other hardware. | cpu (partial) |
| B-FL-1 | Fluid model | Integer pipes vs 3D integer CA vs FLIP reference: dam break, U-tube equalisation, filling a cave. Volume error, ns per cell, active-set size. | cpu |
| B-GR-1 | Granular CA | Repose angle vs material table; throughput; avalanche on a 10⁴-cell pile. | cpu |
| B-FIRE-1 | Fire | Spread rate, energy-ledger closure, air-grid cost. | cpu |
| B-FRAME-1 | Frame stability under extreme destruction | Scripted demolition of a 10-building block per tier budget; p50/p99/max physics core-ms; fragments; ledger. | cpu (physics); needs-real-gpu (full frame) |
| B-GPU-1 | Cosmetic GPU debris (AVBD) and MPM hero effects | Count at 1 ms GPU. | lavapipe-correctness-only / needs-real-gpu |

---

## 8. Risks and open questions

1. **Structural latency (high).** Measured iteration counts make L2 an asynchronous process
   lasting 0.3–2 s for building-sized structures (estimate).
   - If AMG or sparse updates (B-ST-1) do not cut this by ≥ 5×, collapses will feel delayed.
   - Mitigation: L0/L1 instant paths, priority scheduling, damage accumulation.
2. **Realism vs spectacle (high, design).** Physically parameterised concrete did not fail in
   scenarios A or B. Players expect collapses that real buildings resist.
   - Options: impact loads (N4), weaker material presets (masonry: mortar tension ≪ 1 MPa
     [RECALLED]), progressive damage.
   - Any "game multiplier" must be explicit data, not hidden constants.
3. **Coarse LOD stress error.** −50 to −77% [MEASURED]. Coarse levels may be used only inside a
   multilevel solver, never for failure tests.
4. **Point-shell contact quality.** Normal noise on voxel stair-steps and stacking stability
   with corners are unproven; B-RB-2 and B-RB-3 must settle them. A fallback is a coarse SDF per
   fragment.
5. **Cross-platform determinism** of f32 SIMD across AVX2, AVX-512 and NEON, and across rustc
   versions. Only same-build/platform determinism is mandatory (rule 4).
6. **2.5D water limits.** Communicating vessels through 3D tunnels need pressure that a CA does
   not have. Multi-layer pipes may not be enough. Is a coarse 3D pressure solve needed?
7. **Metal plasticity (N9)** is untested. Re-rasterisation creep is shared with report 01's N3.
8. **Bricks with many components** after fine carving inflate node counts. Measure them on real
   destruction snapshots.
9. **Persistence growth.** Baked rubble and loose flags add delta-layer data (report 01 §6.11).
   Is a budget needed?
10. **Unverified evidence.** Teardown internals, Red Faction's stress model, Breath of the Wild,
    and the exact Box2D/Rapier solver parameters are [SNIPPET]/[RECALLED] only. I could not
    identify a paper titled "Instant Destruction". The closest matches found are Müller et al.
    2013 and the SIGGRAPH talk "Massive Destruction in Real Time" (Müller, Chentanez, Kim,
    Galdrikian) [SNIPPET].

---

## 9. References

**Reference engine and primary code:**

1. yoshie3000/voxel-engine: `docs/ARCHITECTURE.md`, `src/game/Destruction.{h,cpp}`, `src/game/Fire.{h,cpp}`: https://github.com/yoshie3000/voxel-engine [READ]
2. NVIDIA Blast stress solver: https://github.com/NVIDIA-Omniverse/PhysX/blob/main/blast/include/extensions/stress/NvBlastExtStressSolver.h and `.../source/sdk/extensions/stress/NvBlastExtStressSolver.cpp` [READ]
3. Jolt Physics, Architecture/Determinism docs: https://github.com/jrouwe/JoltPhysics/blob/master/Docs/Architecture.md [READ]
4. Solver2D: https://github.com/erincatto/solver2d (`src/solvers.h`) [READ]; blog post https://box2d.org/posts/2024/02/solver2d/ [SNIPPET]
5. Box2D v3: https://github.com/erincatto/box2d (README) [READ]; https://box2d.org/posts/2024/08/releasing-box2d-3.0 [SNIPPET]
6. Avian solver switch, issue #346: https://github.com/Jondolf/avian/issues/346 [READ]
7. Rapier CHANGELOG: https://github.com/dimforge/rapier/blob/master/CHANGELOG.md [READ]; determinism guide https://rapier.rs/docs/user_guides/rust/determinism/ [SNIPPET]
8. parry CHANGELOG (Voxels shape): https://github.com/dimforge/parry/blob/master/CHANGELOG.md [READ]

**Papers:**

9. Macklin et al., Small Steps in Physics Simulation, SCA 2019: https://doi.org/10.1145/3309486.3340247 [SNIPPET]
10. Müller et al., Detailed Rigid Body Simulation with XPBD, CGF 2020: https://diglib.eg.org/handle/10.1111/cgf14105 [SNIPPET]
11. Macklin, Müller, Chentanez, XPBD, MIG 2016: https://doi.org/10.1145/2994258.2994272 [RECALLED]
12. Chen et al., Vertex Block Descent, 2024: https://arxiv.org/abs/2403.06321 [READ abstract]
13. Giles, Diaz, Yuksel, Augmented VBD, SIGGRAPH 2025: https://graphics.cs.utah.edu/research/projects/avbd/ [SNIPPET]
14. Catto, Iterative Dynamics with Temporal Coherence, GDC 2005: https://box2d.org/files/ErinCatto_IterativeDynamics_GDC2005.pdf [RECALLED]; Soft Constraints, GDC 2011: https://box2d.org/files/ErinCatto_SoftConstraints_GDC2011.pdf [SNIPPET]
15. McNeely, Puterbaugh, Troy, 6-DOF Haptic Rendering Using Voxel Sampling, SIGGRAPH 1999: https://cs277.stanford.edu/resources/papers/McNeely1999.pdf [SNIPPET]
16. Harada, Real-Time Rigid Body Simulation on GPUs, GPU Gems 3 ch. 29: https://developer.nvidia.com/gpugems/gpugems3/part-v-physics-simulation/chapter-29-real-time-rigid-body-simulation-gpus [RECALLED]
17. Macklin et al., Unified Particle Physics for Real-Time Applications, SIGGRAPH 2014: https://doi.org/10.1145/2601097.2601152 [RECALLED]
18. Holm, de Lichtenberg, Thorup, Poly-logarithmic deterministic fully-dynamic algorithms for connectivity, JACM 2001: https://doi.org/10.1145/502090.502095 [RECALLED]
19. Whiting, Ochsendorf, Durand, Procedural Modeling of Structurally-Sound Masonry Buildings, SIGGRAPH Asia 2009: https://people.csail.mit.edu/ewhiting/resources/pubs/WhitingOchsendorfDurand-09.pdf [SNIPPET]
20. Kawai, New discrete models and their application to seismic response analysis of structures (RBSM), Nuclear Eng. & Design 48, 1978 [RECALLED; no URL verified]
21. Levine et al., A Peridynamic Perspective on Spring-Mass Fracture, SCA 2014: https://cal.cs.umbc.edu/Papers/Levine-2014-APP/ [SNIPPET]
22. Parker & O'Brien, Real-Time Deformation and Fracture in a Game Environment, SCA 2009: https://diglib.eg.org/items/9d53b569-c645-4244-afa6-e3f886f9bf97/full [SNIPPET]; DMM: https://en.wikipedia.org/wiki/Digital_Molecular_Matter [SNIPPET]
23. Müller, Chentanez, Kim, Real Time Dynamic Fracture with Volumetric Approximate Convex Decompositions, SIGGRAPH 2013: https://history.siggraph.org/?p=108389 [SNIPPET]
24. Massive Destruction in Real Time (Müller-Fischer, Chentanez, Kim, Galdrikian): https://history.siggraph.org/experience/massive-destruction-in-real-time-by-muller-fischer-chentanez-kim-and-galdrikian [SNIPPET]
25. Sellán, Luong, Mattos Da Silva, Ramakrishnan, Yang, Jacobson, Breaking Good: Fracture Modes for Realtime Destruction: https://arxiv.org/abs/2111.05249 [READ abstract]
26. O'Brien & Hodgins, Graphical Modeling and Animation of Brittle Fracture, SIGGRAPH 1999: https://doi.org/10.1145/311535.311550 [RECALLED]
27. Hu et al., MLS-MPM, SIGGRAPH 2018: https://doi.org/10.1145/3197517.3201293 [SNIPPET]
28. Principles towards Real-Time Simulation of MPM on Modern GPUs: https://arxiv.org/abs/2111.00699 [READ abstract]
29. Gao et al., GPU Optimization of Material Point Methods, SIGGRAPH Asia 2018: https://people.csail.mit.edu/kuiwu/GPU_MPM/GPU_MPM.pdf [SNIPPET]
30. Klár et al., Drucker-Prager Elastoplasticity for Sand Animation, SIGGRAPH 2016: https://doi.org/10.1145/2897824.2925906 [SNIPPET]
31. Yue et al., Hybrid Grains, SIGGRAPH Asia 2018: https://doi.org/10.1145/3272127.3275095 [SNIPPET]
32. Cundall & Strack, A discrete numerical model for granular assemblies, Géotechnique 1979: https://doi.org/10.1680/geot.1979.29.1.47 [RECALLED]
33. Mei, Decaudin, Hu, Fast Hydraulic Erosion Simulation and Visualization on GPU, PG 2007: https://hal.inria.fr/inria-00402079 [SNIPPET]
34. Chentanez & Müller, Real-Time Eulerian Water Simulation Using a Restricted Tall Cell Grid, SIGGRAPH 2011: https://matthias-research.github.io/pages/publications/tallCells.pdf [SNIPPET]
35. Koschier et al., SPH Techniques for the Physics Based Simulation of Fluids and Solids: https://arxiv.org/abs/2009.06944 [READ abstract]
36. Macklin & Müller, Position Based Fluids, SIGGRAPH 2013: https://doi.org/10.1145/2461912.2461984 [RECALLED]
37. Zhu & Bridson, Animating Sand as a Fluid, SIGGRAPH 2005: https://doi.org/10.1145/1073204.1073298 [RECALLED]; Jiang et al., APIC, SIGGRAPH 2015: https://doi.org/10.1145/2766996 [RECALLED]
38. Stam, Stable Fluids, SIGGRAPH 1999: https://doi.org/10.1145/311535.311548 [RECALLED]; Fedkiw, Stam, Jensen, Visual Simulation of Smoke, 2001: https://doi.org/10.1145/383259.383260 [RECALLED]; Nguyen, Fedkiw, Jensen, Physically Based Modeling and Animation of Fire, 2002: https://doi.org/10.1145/566654.566643 [RECALLED]
39. Müller et al., Meshless Deformations Based on Shape Matching, SIGGRAPH 2005: https://doi.org/10.1145/1073204.1073216 [RECALLED]

**Games and articles:**

40. Teardown: https://www.pcgamer.com/au/teardown-review/ ; https://80.lv/articles/this-real-time-voxel-building-demolition-is-so-satisfying/ ; https://80.lv/articles/teardown-developer-breaks-down-multiplayer-and-voxel-destruction-tech [SNIPPET]
41. Red Faction: Guerrilla: https://www.gamedeveloper.com/design/gdc-2009---day-5-4---those-who-seek-destruction-find-luke ; https://www.redfactionwiki.com/wiki/GeoMod_2.0 [SNIPPET]
42. Noita: https://gdcvault.com/play/1025695/Exploring-the-Tech-and-Design ; https://80.lv/articles/noita-a-game-based-on-falling-sand-simulation/ [SNIPPET]
43. 7 Days to Die Max Load: https://7daystodie.fandom.com/wiki/Max_Load [SNIPPET]
44. Far Cry 2 fire: https://www.gamedeveloper.com/game-platforms/interview-how-i-far-cry-2-i-s-fire-fuels-spreads [SNIPPET]

**Data and language references:**

45. Material data (Wikipedia tables): https://en.wikipedia.org/wiki/Ultimate_tensile_strength ; https://en.wikipedia.org/wiki/Compressive_strength ; https://en.wikipedia.org/wiki/Young%27s_modulus [READ]
46. Rust float semantics RFC 3514: https://rust-lang.github.io/rfcs/3514-float-semantics.html [RECALLED]; Fiedler, Floating Point Determinism: https://gafferongames.com/post/floating_point_determinism/ [RECALLED]
