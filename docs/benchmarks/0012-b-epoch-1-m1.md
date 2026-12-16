# B-0012: B-EPOCH-1, M1 stage: epoch log counters on four worlds, and instruction counts

**Question:** ADR 0021 V19 and §12: B-EPOCH-1's M1 stage, run on the code of ADR 0021 revision 7
(commit `3b6f844`). The record answers four questions:

- What does the epoch record cost under the M1 workload? This means bytes per tick and per list,
  the largest epoch, and image bytes. The workload is DS1-like blasts and small edits, plus
  scripted bulk edits that carve Uniform ground and build in open air. It runs on the synthetic
  world and on W-TG, W-RUB-M1 and W-CITY.
- What do the log, the stash and the consumers do under §12's six consumer scripts?
  - The log's peak, and which retention limit binds.
  - The stash's publishes and drops.
  - The consumers' switches, merges, resyncs, lag and held bytes.
- Do §12's checks hold?
  - I1 at every switch.
  - Atomic consumers lose 0 entries.
  - The log stays within §6's bound.
  - No consumer fewer than W ticks behind gets `Lagged`.
- How many instructions do these take: the producer's share of a tick, a merge, a 16-epoch fold,
  an image build, a pull and an idle flush?

**Evidence class:** (a) counters (ADR 0004 §1): records, bytes, epochs, switches, ticks and
instructions (Valgrind cachegrind). There is no timing result. §12 also asks for build time,
ns per record and per payload byte, and image build ms. Those are **not measured** (see "Read
first").

**Verdict:**

- **Checks: pass.** Every check passes on all four worlds under all six scripts. The synthetic
  world's 24 × 4 × 24 run passes too, apart from the checks that its `--no-check` skips: I1,
  the per-tick entries and the final content hash.
  - 0 I1 failures over 901, 868, 451, 637, 895 and 889 switches (one count per script, the
    same on every world).
  - 0 entry mismatches and 0 `lagged_within_w`.
  - The log stayed within §6 rule 4's bound: 32 MiB in the 900-tick runs, 148,639,424 B in
    the 24 × 4 × 24 run, whose largest epoch raises it.
  - The stream received every tick once and in order, except the 451 ticks it reported lost
    in the stall script.
- **Retention.** The count limit of 64 epochs binds in every 900-tick run: 836 epochs were
  evicted by count and 0 by bytes. The queue peaked at 1.75–3.88 MB, against 24 MiB. The 8 MiB
  stash never dropped an epoch.
- **Epoch sizes.** E(t) averaged 18.7–36.3 KB per tick. The largest epoch was 172–672 KB. In the
  synthetic world's 24 × 4 × 24 run, the slab epoch was 9.29 MB.
- **Against stage B.** Every counter of the five example documents equals stage B's run field by
  field. Revision 7 and the stage-B review change no counter of this workload.
- **Instruction counts:**

  | benchmark | instructions |
  |---|---|
  | `merge_pair` | 313,470 |
  | `binary_counter_fold_16` | 5,194,167 |
  | `image_build` | 4,950,819 |
  | `pull_since_16_of_64` | 348 |
  | `flush_idle` | 124 |

  - A second run of the same binary reproduced every count exactly.
  - Against the review commit `321686a`, revision 7 moved the exact counts by −0.041% to
    +0.083%.
  - In the 3-tick cycle, the producer's share (B − A) is 1,234,331 instructions, 1.64% of the
    applies' (both arms are estimates, not exact counts).
- **What this record does not decide.** ADR 0021 §4 item 7's pre-registered re-check applies to
  the M2 stage. That stage runs through `vx-world` and judges producer time against apply time.
  This record decides nothing there.

**Date:** 2026-12-16. Examples: 13:52:53 to 13:56:19 UTC. Instruction counts: 13:56:23 to
14:02:16 UTC (record), 14:02:52 to 14:09:03 UTC (at `321686a`) and 14:09:28 to 14:15:25 UTC
(re-run of the record's binary).

**Machine, toolchain, commit:**

- **Machine:** the cloud dev container, as in B-0008. That is an Intel Xeon @ 2.10 GHz (cpu id
  6/207/2) with 4 vCPUs and 16,473,156 kB RAM, running Linux 6.18.44-fc-v2641 with glibc 2.39.
- **Toolchain:** rustc 1.97.0 (2d8144b78 2026-07-07) with LLVM 22.1.6, release profile,
  `target-cpu = x86-64-v3`. Valgrind 3.22.0 measured the instruction counts.
- **Commit:** `3b6f844f19e959ac207c2963fc070ff572bac53c`, ADR 0021 revision 7's commit, with
  `dirty: false` in every document and record. The attribution run used the review commit
  `321686ae17efe8331b3ee81a3cc37dfd447007bf` in a separate detached worktree, also with
  `dirty: false`.

## Read first: the VM was loaded, so there is no timing result

The 1-minute load average was above ADR 0004 §5's idle limit of 1.5 at the start and end of
every run. The exact values are in `start-end.txt`:

| runs | 1-minute load at start and end |
|---|---|
| the five example runs | 5.08–8.11 |
| the icount record | 4.99 / 2.66 |
| the icount run at `321686a` | 2.42 / 2.97 |
| the icount re-run | 2.45 / 3.05 |

Each example document's `wall` object labels itself "load-affected, not a result". This record
quotes no wall time from those objects or from the icount logs.

Load cannot change any figure below:

- **The example's counters** are pure functions of its arguments, because the run is
  single-threaded and in simulated time. Every counter equals stage B's run (see "Against stage
  B").
- **Instruction counts** depend only on the binary. A second run of the record's binary gave
  equal per-iteration counts and checks for all seven records. For `merge_pair` and `flush_idle`
  it did so at different iteration counts N.

## Method

**Programs.** Both are `vx-epoch` targets at `3b6f844`. Their contract is in
`crates/vx-epoch/README.md`, section "B-EPOCH-1, M1 stage (V19)".

- **`examples/b_epoch_1.rs` (the scenario runner).** The run is deterministic and
  single-threaded, in simulated time:
  - ticks at 60 Hz;
  - platform-loop iterations at 120 Hz, each running the ticks that are due, then `flush`, a
    renderer frame and a stream-consumer job;
  - a lossy read every 30 iterations.

  A seeded 30‰ of ticks hold the log's lock at T9 (`EpochLog::hold_lock`), sometimes through the
  iteration's `flush`.
  - **Workload:** 0–3 applies per tick, each a sphere at the surface.
    - A DS1-like blast (radius 40–80 voxels) with probability 1/4; otherwise a small edit
      (radius 4–16).
    - Each sphere is carved with probability 0.6; otherwise it is filled.
    - Every 60 ticks, a scripted bulk edit. These cycle through: carving a tunnel through the
      ground (Uniform chunks on the synthetic world), building a box in open air, refilling
      the tunnel and removing the box.
    - The large epochs of `large2t` and `slowtick` carve a 10-voxel slab across the region every
      150 ticks.
  - **Consumers:**
    - a renderer: an `AtomicConsumer` with an 8 MiB per-frame upload budget;
    - a stream consumer;
    - a `LossyReader`.
  - **Scripts (§12):** `keepup`, `backlog` (6–16 frames), `stall` (half the run here: 450
    ticks), `random`, `large2t` and `slowtick`.
  - **Checks:** see the Verdict. A failed check exits with status 1.
- **`benches/b_epoch_1.rs` (a `vx-bench` harness).** It runs on a synthetic 4 × 4 × 4-chunk
  world: Uniform ground, a layered surface and towers. The workload is a cyclic 3-tick edit
  with 3 applies per tick.
  - In icount mode, vx-bench runs each benchmark N, 2N and 3N times under cachegrind (32 MiB
    LL preset). It reports per-iteration counts (C(2N) − C(N)) / N, and checks them with
    (C(3N) − C(2N)) / N.
  - Counts are "exact" when the two agree. They agree for every benchmark except the cycle pair,
    because that world's state is not exactly periodic.

**Arguments.** The example's defaults throughout:

- 900 ticks, seed 1;
- an 8 MiB upload budget;
- a hold rate of 30‰;
- retention of 64 epochs, a 24 MiB queue, an 8 MiB stash, and W = 8.

**Worlds.**

| world | region in chunks: min corner, size | where the region comes from |
|---|---|---|
| synthetic | (−4, 0, −4), 8 × 4 × 8 | the default |
| W-TG | (16, 0, 16), 2 × 8 × 2 | `vx-fixtures`' default-test sub-box |
| W-RUB-M1 | (45, 0, 45), 2 × 8 × 2 | `vx-fixtures`' default-test sub-box |
| W-CITY | (2, 0, 6), 5 × 8 × 1 | `vx-fixtures`' default-test sub-box |

One more run repeats stage B's large-epoch case. It uses the synthetic world with region
(−12, 0, −12) and size 24 × 4 × 24, 300 ticks, `large2t` alone and `--no-check`. The fixtures
have no Uniform chunk (B-0009), so only the synthetic world carves Uniform ground. Its `kept`
(`REPRESENTATION`) bytes per tick are about 6–7 times the fixtures' in `keepup`. W-TG-L is not
offered by the example.

## Commands

The commands ran from the worktree root at the clean commit. Each run was wrapped in `uptime;
date -u`, and the wrapper's output is `start-end.txt`.

```text
CARGO_BUILD_JOBS=2 cargo build --release -p vx-epoch --example b_epoch_1
./target/release/examples/b_epoch_1 --world synthetic --pretty > synthetic.json
./target/release/examples/b_epoch_1 --world w-tg --pretty > w-tg.json
./target/release/examples/b_epoch_1 --world w-rub-m1 --pretty > w-rub-m1.json
./target/release/examples/b_epoch_1 --world w-city --pretty > w-city.json
./target/release/examples/b_epoch_1 --region -12,0,-12,24,4,24 --ticks 300 --script large2t \
    --no-check --pretty > synthetic-24x4x24-large2t.json
CARGO_BUILD_JOBS=2 cargo bench -p vx-epoch --bench b_epoch_1 -- --mode icount --out icount.jsonl
CARGO_BUILD_JOBS=2 cargo bench -p vx-epoch --bench b_epoch_1 -- --mode icount \
    --out icount-rerun.jsonl
# attribution, in a detached worktree at 321686a with its own target directory:
CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=<scratch>/target-321 cargo bench -p vx-epoch \
    --bench b_epoch_1 -- --mode icount --out icount-321686a.jsonl
python3 -I docs/benchmarks/results/0012-b-epoch-1/compare.py > compare.txt
```

The outputs were first written to the session scratchpad and then copied here unchanged. The
example's stderr was empty in every run. Every example run exited with status 0, and every
`failures` array is empty. Every icount run exited with status 0. The tables below are taken
from the JSON documents. `compare.txt` holds the field-by-field comparison and the
instruction-count table.

## Results

### Workload and log counters

Table 1 uses the `keepup` script unless a row says otherwise. Byte figures are per tick over 900
ticks (300 in the last row). The five lists are `retired`, `changed`, `kept`, `entries` and
`payloads`. I(0) is the start image and I(900) the image of the final state.

| world | E(t) bytes: mean / largest (tick) | mean bytes per tick: retired / changed / kept / entries / payloads | empty epochs | I(0) / I(900) bytes | queue peak | stash |
|---|---|---|---|---|---|---|
| synthetic | 32,131 / 393,568 (775) | 2,534 / 13,282 / 1,130 / 31 / 15,154 | 235 | 1,295,020 / 4,756,664 | 64 epochs, 3,227,620 B | 27 publishes, 0 drops, 18 flush lock misses, 0 gap clears |
| synthetic, `large2t` and `slowtick` | 36,255 / 671,644 (825) | 2,814 / 14,784 / 1,579 / 31 / 17,048 | 232 | 1,295,020 / 5,000,500 | 64, 3,878,188 B | same |
| W-TG | 21,443 / 249,960 (314) | 2,046 / 9,080 / 187 / 9 / 10,121 | 234 | 683,532 / 700,996 | 64, 2,095,196 B | same |
| W-TG, `large2t` and `slowtick` | 21,620 / 249,960 (314) | 2,054 / 9,139 / 214 / 9 / 10,204 | 231 | 683,532 / 717,264 | 64, 2,095,196 B | same |
| W-RUB-M1 | 20,957 / 251,516 (314) | 1,963 / 8,892 / 189 / 9 / 9,904 | 234 | 894,992 / 720,428 | 64, 2,091,344 B | same |
| W-RUB-M1, `large2t` and `slowtick` | 21,132 / 251,540 (314) | 1,979 / 8,956 / 208 / 8 / 9,981 | 231 | 894,992 / 738,344 | 64, 2,091,344 B | same |
| W-CITY | 18,706 / 172,520 (314) | 1,775 / 8,114 / 158 / 13 / 8,646 | 234 | 292,912 / 560,016 | 64, 1,747,524 B | same |
| W-CITY, `large2t` and `slowtick` | 18,947 / 171,768 (314) | 1,792 / 8,209 / 180 / 13 / 8,752 | 231 | 292,912 / 584,964 | 64, 1,755,488 B | same |
| synthetic 24 × 4 × 24, `large2t`, 300 ticks | 89,404 / 9,289,964 (75) | 6,121 / 28,131 / 25,306 / 238 / 29,609 | 72 | 11,714,648 / 23,068,088 | 64, 13,074,412 B | 9 publishes, 0 drops, 4 misses, 0 gap clears |

How the scripts relate:

- In every world, the epochs of `keepup`, `backlog`, `stall` and `random` are identical, and so
  are those of `large2t` and `slowtick`. The producer's workload does not depend on the
  consumer script.
- The log's peak bytes equal the queue's peak in every run, because the stash held at most one
  epoch at a flush.
- The count limit binds everywhere: 836 epochs evicted by count and 0 by bytes in each 900-tick
  run, and 236 and 0 in the 300-tick run.
- No run cleared the log for a gap. §6 rule 4's bound is max(24 MiB, 8 × the largest epoch) +
  max(8 MiB, 8 × the largest epoch). That is 33,554,432 B in every 900-tick run, where the log
  peaked at 3,878,188 B at most. In the 24 × 4 × 24 run it is 148,639,424 B, where the log
  peaked at 13,074,412 B.

### Consumer counters

The schedules depend only on the seed and the script, so Table 2 is the same on every world.

| script | renderer switches | merges | resyncs | max shown lag (ticks) | images taken / image waits | stream gaps / lost ticks | images built for requests | `Lagged` pulls |
|---|---|---|---|---|---|---|---|---|
| keepup | 901 | 0 | 0 | 1 | 1 / 0 | 0 / 0 | 0 | 0 |
| backlog | 868 | 33 | 0 | 8 | 1 / 0 | 0 / 0 | 0 | 0 |
| stall | 451 | 0 | 1 | 451 | 2 / 1 | 1 / 451 | 1 | 2 |
| random | 637 | 264 | 0 | 7 | 1 / 0 | 0 / 0 | 0 | 0 |
| large2t | 895 | 6 | 0 | 1 | 1 / 0 | 0 / 0 | 0 | 0 |
| slowtick | 889 | 12 | 0 | 1 | 1 / 0 | 0 / 0 | 0 | 0 |

The 24 × 4 × 24 run had 298 switches, 3 merges, 0 resyncs and a largest shown lag of 1 tick.

The stall script's two `Lagged` pulls came after its 450-tick stall, far more than W = 8 ticks
behind. `lagged_within_w` is 0 in every run.

In every run of every world, the image counters `images_waited`, `waiting_images_dropped`,
`requests_deferred` and `requests_served_by_slot` are 0. So this workload never exercises R-1's
path (a waiting image dropped because the queue evicted its continuation, ADR 0021 §6 rule 5).
V13's tests cover it (`crates/vx-epoch/README.md`).

**Image and held bytes.**

- **The stall script's built image.** The image peak, I(0) included, was 4,093,780 B on the
  synthetic world and 693,884 B on W-CITY. On W-TG and W-RUB-M1 the peak stayed at I(0). The
  stall image's own size is not reported on those two worlds.
- **The renderer's peak held bytes** (frozen and pending together), in every script on W-TG and
  W-RUB-M1, and in every script except `stall` on the synthetic world and W-CITY:

  | world | peak held bytes |
  |---|---|
  | synthetic | 1,297,892 |
  | W-TG | 685,144 |
  | W-RUB-M1 | 896,956 |
  | W-CITY | 295,040 |

  In `stall` on the synthetic world and W-CITY, the peak is the built image: 4,093,780 B and
  693,884 B. The stream consumer's peaks equal the renderer's in every run. The 24 × 4 × 24
  run peaked at 11,717,580 B.

### Instruction counts

Table 3 gives instructions per iteration, with vx-bench's check estimate in brackets where it
differs. The middle column is the review commit, which carries the stage-B fixes. The last
column is stage B's record at `04afaf0`, copied from the README; its JSON is not in the
repository.

| benchmark | work per iteration (params, equal in all three runs) | `3b6f844` (this record; the re-run is equal) | `321686a` | `04afaf0` (stage B) |
|---|---|---|---|---|
| `merge_pair` | 661 records and 31,948 payload bytes in; 349 records and 11,088 payload bytes out | 313,470 | 313,210 | 313,610 |
| `binary_counter_fold_16` | 16 epochs, 15 merges, 5,362 records in; 526 records and 20,860 payload bytes out | 5,194,167 | 5,196,304 | 5,198,065 |
| `image_build` | 415,136 B: 5,260 `changed` records, 64 entries, 224,240 payload bytes | 4,950,819 | 4,950,824 | 4,950,814 |
| `pull_since_16_of_64` | 16 `Arc`s cloned under the lock | 348 | 348 | 383 |
| `flush_idle` | nothing stashed, no request | 124 | 124 | 124 |
| cycle, arm A (applies only) | one 3-tick cycle: 9 applies | 75,197,060 (75,196,157) | 75,113,870 (75,141,967) | 75,201,393 (75,200,490) |
| cycle, arm B (applies, `add_apply`, `finish_tick` with publication) | the same applies; 1,010 records, 51,704 payload bytes, 84,472 epoch bytes | 76,431,391 (76,433,758) | 76,402,511 (76,389,001) | 76,431,391 (76,433,758) |

**What the differences can be attributed to:**

- **Between `321686a` and `3b6f844`,** only `vx-epoch`'s library sources changed: revision 7's
  checks and the reserved ids. The bench, `vx-voxel`, `vx-core`, `vx-bench`, `Cargo.lock` and
  the toolchain did not.
- **Arm A** runs only `vx-voxel`'s applies, and its source is the same at all three commits.
  Yet it moved by +0.111% between `321686a` and `3b6f844` (and by −0.116% between `04afaf0`
  and `321686a`). So the cycle pair's counts change by about 0.1% from one build to the next
  with no source change in their path, and differences of that size in the cycle are not
  attributable.
- **The exact benchmarks** moved by −0.041% (`binary_counter_fold_16`, which runs 15 merges) to
  +0.083% (`merge_pair`). Revision 7 changed code on the merge path: the VR6 check that merge
  runs on its result (`ids_distinct`, which now also covers an image's implied ids) and
  normalization's `Representation` check. This record does not separate the effect of those
  source changes from build-to-build code generation, which moved arm A by 0.11% with no source
  change.
- **`pull_since_16_of_64`'s drop from 383 to 348** came with the review commit: `321686a`
  already gives 348.
- **The producer's share of a cycle, B − A,** is 1,234,331 instructions at `3b6f844` (1.64% of
  arm A), 1,288,642 at `321686a` (1.72%) and 1,229,998 at `04afaf0` (1.64%). Both arms are
  estimates whose two readings differ by at most 0.04% in these runs. Instructions are not
  time, and this is not §4 item 7's 5% criterion, which is on time, through `vx-world`, at M2.

## Against stage B

`compare.py` compares each example document with stage B's document in `stage-b-cf79b4f/`, field
by field. It skips only the fields that describe the run: the date, git, machine, toolchain,
loads, command and `wall`.

| documents | fields compared | differences |
|---|---|---|
| each of the four worlds | 562 | 0 |
| the 24 × 4 × 24 run | 107 | 0 |

Stage B ran these documents on a dirty tree at base `cf79b4f`. The stage-B README records that a
re-run at the stage-B commit `04afaf0` gave the same counters, and so did the stage-B review's
re-run. Since then, the stage-B review commit (`321686a`) and revision 7 (`3b6f844`) changed
`vx-epoch`:

| commit | what changed |
|---|---|
| `321686a` | R-1 fixed in the log and producer; R-2 fixed in the stream consumer's lost-tick count |
| `3b6f844` | the Mirror's representation preconditions, normalization's `Representation` error, VR6's implied ids, VR9's Node rule, the decoder's `ReservedPart` |

None of these changes alters a counter of this workload. That is expected:

- the new checks refuse only invalid input, and this workload produces none;
- the log's R-1 path is never reached here (`waiting_images_dropped` 0).

## Verdicts per criterion

ADR 0021 §12's checks:

| criterion | result |
|---|---|
| Atomic consumers lose 0 entries (I1 at every switch; per-tick entries against the world) | **pass** on all four worlds, all six scripts (not run in the `--no-check` 24 × 4 × 24 run) |
| The log within §6's bound | **pass** everywhere (900-tick runs: peak at most 3,878,188 B against 33,554,432 B; 24 × 4 × 24: 13,074,412 B against 148,639,424 B) |
| No consumer fewer than W ticks behind gets `Lagged` | **pass** (`lagged_within_w` 0 everywhere) |
| The stream receives every tick once, in order, apart from its reported lost ranges | **pass** |
| Final content hash equal to the world's | **pass** on all four worlds, all six scripts (not run in the `--no-check` 24 × 4 × 24 run, whose field reads `true` because the check is skipped) |

## Not measured

- **Every time §12 asks for:**
  - the producer's build time per tick;
  - ns per record and per payload byte for build and merge;
  - image build ms;
  - the producer's time against the applies' time.

  The VM was loaded ("Read first"). The example's `wall` objects and vx-bench's wall mode were
  not used. A timing record needs ADR 0004 §5's wall mode on an idle VM.
- **B-EPOCH-1's later stages:**
  - M2: through `vx-world` on DS1, DS3, DS5 and DS6, where §4 item 7's re-check applies;
  - M3: LOW-cap upload emulation;
  - M4: DS4, DS5 and B-FRAME-1.
- **Byte limits.** No run made the queue's 24 MiB or the stash's 8 MiB bind: `evicted_by_bytes`
  is 0 and stash drops are 0 everywhere.
- **R-1's path** in a scenario: 0 waiting images were dropped (see "Consumer counters").
- **Lock contention between threads.** The run is single-threaded, and `hold_lock` simulates the
  contention.
- **Allocation counts** (`--mode alloc`): not run for this record.
- **W-TG-L:** not offered by the example.
- **The owner's machine:** no run there.

## What this decides and what it does not

- **It decides:**
  - V19's M1 stage is recorded at revision 7's code;
  - §12's checks pass on the M1 workload;
  - revision 7 leaves every deterministic counter of that workload unchanged.
- **It does not decide:**
  - Any budget that ADR 0021 §12 leaves open: item 1 (images) and item 5 (retention defaults
    and the largest epoch). Their stages are M2–M4.
  - The pre-registered re-check of §4 item 7 (M2, on time).

## Raw data

Everything is in `results/0012-b-epoch-1/`:

| file | contents |
|---|---|
| `synthetic.json`, `w-tg.json`, `w-rub-m1.json`, `w-city.json` | the example's documents (six runs each, one per script) |
| `synthetic-24x4x24-large2t.json` | the large-region run |
| `icount.jsonl` | the record's seven vx-bench records |
| `icount-rerun.jsonl` | the re-run of the same binary |
| `icount-321686a.jsonl` | the attribution run |
| `icount.log`, `icount-rerun.log`, `icount-321686a.log` | the cargo and vx-bench output of each icount run |
| `start-end.txt` | `uptime` and `date -u` at each run's start and end, with its exit status |
| `stage-b-cf79b4f/` | stage B's five documents, as the comparison baseline |
| `compare.py`, `compare.txt` | the comparison script (standard library) and its output |
