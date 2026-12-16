# ADR 0017: Persistence: seed + journal + checkpoints

- **Status:** Accepted
- **Date:** 2026-12-15
- **Decides:** D5; the disk part of D14 (zstd-3 per 256³ region); journal and checkpoint
  semantics (c-dest F7).
- **Crates:** `vx-io` (pack files, journal, checkpoints; the only crate that links zstd),
  `vx-gen` (generator), `vx-sim` (snapshot contents).

## Context

- **Seed + journal** (05): a pristine world costs 0 bytes beyond the executable; the reference
  engine bakes 36.6 GB for 3.8 km² [READ r05]; a full bake in our format would be ≈ 5–11 GB/km² at
  2.5 cm [EST r05].
- **Generator determinism** [MEAS r05]: identical hashes for 1, 2 and 4 threads and reversed key
  order at LOD 0–3; 0 / 9,437,184 voxels differ against a monolithic reference, including grass
  crossing chunk borders.
- **Codec** [MEAS r05]: zstd-3 on stream-split B8P region images: ratio 2.9–5.2 on natural content
  (33 on the synthetic buildings scene), decode 0.8–1.2 GB/s per core; LZ4 files 42–72% larger and
  only 1.1–2.4× faster to decode; pure-Rust `ruzstd` decodes 3.9–5.5× slower; per-chunk frames cost
  2–12% more than per-region frames. zstd 0.14.5 is 4 crates (10 with build deps), 5.3 s clean
  [MEAS r06].
- **Edit size** [EST r05]: a 1 m crater ≈ 21 KB as a compressed delta; 10,000 craters ≈ 210 MB at
  2.5 cm, against 320 KB as `EditOp`s.
- **Lost state** (c-dest F7): 05's journal of `EditOp`s plus world deltas loses bodies in flight
  or asleep, the bake backlog, field planes, bond damage, L2 solver state and fire state. A crash
  or save during DS4 can lose up to the building's 468 t [r03 via c-dest], violating PH-1.
  Force-baking at checkpoint would change the simulation and break replay equality.
- **Inputs are already recorded**: every mutating VXP call and player input is a `Command`
  stamped with its tick (06 N3), and SYN §5.1 journals the command queue before effect.

## Options considered

| Question | Options | Evidence | Chosen |
|---|---|---|---|
| Authoritative world | full bake; **seed + journal** | 5–11 GB/km² vs edits only [EST r05] | **Seed + journal** (D5) |
| Journal content | derived `EditOp`s (05); **input `Command`s** (06, c-dest F7); both | `EditOp`s miss bodies and fields (c-dest F7) | **`Command`s** |
| Checkpoint content | world deltas only (05); **full simulation state** (c-dest F7) | PH-1 across save/load | **Full state** |
| Codec | own rANS; LZ4; `ruzstd`; **libzstd level 3** | see Context [MEAS r05] | **zstd-3** (decode-only `ruzstd` fallback possible) |
| I/O | mmap; **positional `read_at` on a small I/O pool** | 05 §1 item 7 | **`read_at`** (io_uring later, optional) |

## Decision

### 1. What is authoritative

- The world = (seed, `gen_hash`, world plan) + the command journal + the latest checkpoint.
- Disk caches of generated chunks, RAM copies and VRAM pools are derived and may be deleted at any
  time.
- A save records the `SimProfile` (R1, ADR 0002), the engine version and `gen_hash`; a shipped
  game freezes the generator per save version (05 §6.7).

### 2. Journal

- One record per tick with inputs: the tick's `Command`s sorted by (source, seq) (06 §6.3), with
  tick number and CRC. Derived `EditOp`s are not journaled; replay re-derives them.
- A record is written before the tick that applies it (SYN §5.1). Group commit every ≤ 1 s with
  fsync (05 S6): a crash loses at most the last ≤ 1 s of input, never a partial tick.
- Agent sessions and player sessions use the same format, so every journal is a replay (ADR 0018).

### 3. Checkpoints

- A checkpoint is the full simulation state at a tick boundary: world deltas (per edited chunk, a
  512-bit "differs from base" brick mask plus each differing brick's B8P payload, EMPTY or
  UNIFORM(m)), attribute planes, LOD pyramid deltas for edited chunks, bodies (local sub-world,
  pose, velocity, sleep state), field planes, bond damage, structural solver state needed to
  continue, pending fixed-latency jobs (with due ticks), entity tables, focus points, tick number
  and state-hash lanes.
- Taking a checkpoint never changes simulation state (no forced bake, no forced completion).
- Atomic protocol (05 §6.7): materialise dirty chunks → write the snapshot segment to a temp file
  → fsync → rename → fsync the directory → truncate the journal.
- Triggered every N MB of journal, at a save point, or on quit. Load = latest checkpoint + replay
  of the journal tail.

### 4. Disk format (05 §6.6)

- Pack files: append-only segments of ≤ 64 MiB with a sorted footer index. Records: magic, kind
  (Base | Delta | LodDelta | Snapshot), codec, lod, key, `gen_hash`, lengths, 64-bit content hash,
  CRC32C over header and payload; one independently decodable frame per 256³ region (Base) or per
  chunk (Delta).
- Region records are written in (level, Morton) order so cold sets are large sequential reads.
- GC copies live records out of segments below 50% live.
- CRC failure: a Base record is a cache miss and is regenerated; a Delta or Snapshot record is a
  hard error naming the record.
- Codec behind a trait; default zstd level 3 (libzstd via the `zstd` crate, only in `vx-io`).
- Disk cache: LRU by region, user cap (defaults LOW 2 GB, MID 8 GB, HIGH 32 GB, 05 §6.2); a debug
  "cache audit" regenerates a random 1% of hits and compares hashes.

### 5. Generation determinism rules (05 §6.8)

A chunk is a pure function of (seed, `gen_hash`, plan, key); counter-based randomness; the gather
pattern for cross-chunk features with a seam test in CI; no libm transcendentals and no unordered
float reductions (ADR 0002 §4); i64 lattice indices for large coordinates.

## Consequences

**Positive**

- Mass and state survive crashes and saves exactly (PH-1 across save/load).
- Save size scales with destruction, not world size; no memory scales with world size (PF-8).

**Negative**

- Load time includes replaying the journal tail since the last checkpoint; it is unmeasured, and
  N (MB of journal per checkpoint) is unset.
- Checkpoints of a large active collapse include bodies and fields, so they are larger than 05's
  world-delta estimate.
- Snapshot format versioning is needed when state layout changes (06 N4 risk).

**Follow-ups**

- Measure replay time per tick of journal on DS4/DS7 and choose N. ADR 0019 L16 confirms that the
  journal records input `Command`s (derived `EditOp`s are not journaled); replay time on load and
  the checkpoint interval stay TODO until B-PERSIST-1 measures them in M2.
- Record the semantics change against 05 §6.7 (which journaled `EditOp`s) in `docs/STATUS.md` when
  `vx-io` is implemented.
- If O3 selects baked LOD0 (ADR 0009), add its region kind here.

## Verification

- **B-PERSIST-1** (SYN §3.2): kill -9 at random ticks during DS4 and DS10, reload; ledger and
  state-hash equality in 100 of 100 runs (M2 exit gate 3).
- Generator determinism: 0 mismatches serial vs parallel and between `x86-64-v3` and AVX-512 builds
  (M2 exit gate 1); cross-OS hashes (05 B-STR-8) when runners exist.
- Replay of a VXP JSONL session of DS4 gives identical state hashes (M7 exit gate 1).

## Supersedes / Related

- Supersedes 05 §6.7's `EditOp` journal as the authoritative record and 06's "snapshot = seed +
  edit journal".
- Related: 0002 (R1, SimProfile), 0005 (B8P bytes on disk), 0006 (GPU pool), 0009 (O3), 0010
  (edits), 0018 (commands, replay, hash lanes).
- Amended by addition by ADR 0025 (§1 and §3: the S and R material set in checkpoints and
  `material_hash` in saves and in session and replay headers, rule 48; the load steps of rules 57
  and 58); accepted as amendments by addition by ADR 0029 (L57).
