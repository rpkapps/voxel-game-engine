# proto-adr0021: evidence for ADR 0021

The executable model, the measurement scripts and their recorded outputs behind every
`[MEAS ADR 0021]` figure in
[ADR 0021](../../../adr/0021-presentation-epoch-record-and-retention.md) (presentation epochs:
record, byte ownership, retention and coalescing).

- **Not part of the engine.** Nothing in `crates/` uses this code. It is not a workspace member:
  the root `Cargo.toml` excludes `docs/`, and the two Rust files are single-file `rustc` programs
  with no `Cargo.toml`.
- **Kept as run.** The files are byte-identical to the ones that produced the recorded outputs;
  their sha256 values match ADR 0021's Verification section. Check them with
  `sha256sum -c SHA256SUMS` in this directory.
- **Wording error, corrected in revision 5.** In revision 4's file (`history/rev4/`) the
  `AudioWorker` docstring says "an empty or a draining ring never causes a drop", and one
  assertion message says "a draining ring: no record is dropped". ADR 0021 §7.5 states the rule:
  an empty ring, or one with free space, never causes a drop. Revision 5 corrects both texts;
  revision 4's file is kept as run.
- **Origin.** Written for ADR 0021 in a session scratchpad on 2026-12-16 and committed with it.
  Unlike the other directories here, it is not a copy of a research report's prototype.
  `aadf_entries.py` and `representation_records.py` were written by ADR 0021's lifecycle review
  and re-run for the ADR unchanged.
- **Machine** for every recorded output: the container of AGENTS.md §3 (4-vCPU Xeon VM, Linux),
  rustc 1.97.0 (`x86_64-unknown-linux-gnu`), Python 3.13.18, 2026-12-16. Timings are relative
  measurements on that VM only; the outputs that record `uptime` show the load it carried.

## Files

| File | sha256 | Content |
|---|---|---|
| `epoch_model.py` | `e2bcc14a60ddd36b542cf4b91d1eaf7d327f9f155ff65c76881eebb435fc9fdd` | the model, revision 5 (the ADR's revision 7); Python standard library only |
| `full_run.txt` | see `SHA256SUMS` | its full run |
| `sizes.rs` | `de524746dda24c79f5ae167de68b7983961850b3315bd5f21bbffeefd0417371` | `size_of` of ADR 0021 §2's record types, `std` only |
| `sizes_out.txt` | see `SHA256SUMS` | its output |
| `lockhold.rs` | `90385414538b953b4c19eec95949bd2aa7d11c201f95edddbc3dc6a61f8f8d6a` | hold time of one consumer pull under the log's mutex |
| `lockhold_out.txt` | see `SHA256SUMS` | four runs |
| `aadf_entries.py` | `1430885f03e1c82966733375b563c1e09a5a3791263f1abc2253ba7647e34c51` | Empty chunk entries rewritten when chunks turn non-empty |
| `aadf_entries_out.txt` | see `SHA256SUMS` | its output |
| `representation_records.py` | `bd9e3ba0a9a7ea8b0a5d89b661ed848bbdd60f5e921e5f9d36e1e5749a1607a4` | `kept` `REPRESENTATION` records of a tunnel through Uniform ground |
| `representation_out.txt` | see `SHA256SUMS` | its output |
| `history/rev4/epoch_model.py` | `7603eb200bf2bc65c6bacef79b2d6bc0fdc4ecd70e60c78ee63e4c6e1b08f1c1` | the model, revision 4 (the ADR's revisions 4–6) |
| `history/rev4/full_run.txt` | see `SHA256SUMS` | its full run |
| `history/rev3/epoch_model.py` | `faed66425fd03aa0467f66b9532492da06c79c7ef2aa5418c9500e3fb2ad588b` | the model, revision 3 |
| `history/rev3/full_run.txt` | see `SHA256SUMS` | its full run |
| `history/rev2/epoch_model.py` | `b237d301e8d6cc1b10e09314a5c863e3f943b197a9e7b989c496d8f5c9714697` | the model, revision 2 |
| `history/rev2/full_run.txt` | see `SHA256SUMS` | its full run |
| `history/rev1/epoch_model.py` | `d83f89c06485bd49d4845aa2e57c7ae2c051ba65986f5773f0a5f18104bf0774` | the model, revision 1 |
| `history/rev1/full_run.txt` | see `SHA256SUMS` | its full run |

`.gitignore` keeps the two `rustc` binaries that the commands below write here out of git.

## Commands, expected outputs and where ADR 0021 cites them

Run every command in this directory. These wrappers (bash) reproduce the layout of the recorded
files: the `uptime`, `date` and `time` lines around the output. Revision 5's `full_run.txt` was
written with the last one (into a scratch file, then copied here), as revision 4's was.

```
(uptime; rustc --edition 2021 -O -C target-cpu=x86-64-v3 lockhold.rs -o lockhold && for i in 1 2 3 4; do ./lockhold; done; uptime) > lockhold_out.txt 2>&1
(time python3 -I aadf_entries.py) > aadf_entries_out.txt 2>&1
(time python3 -I representation_records.py) > representation_out.txt 2>&1
(uptime; date; time python3 -I epoch_model.py; uptime; date) > full_run.txt 2>&1
```

### 1. Record sizes: `sizes.rs`

```
rustc --edition 2021 -O sizes.rs -o sizes && ./sizes
```

Expected output, exactly `sizes_out.txt` with rustc 1.97.0 on `x86_64-unknown-linux-gnu`:

```
BrickKey 16
retired (BrickKey, BrickId) 20
Changed 36
Kept 28
LogicalEntry 8
entry (ChunkKey, LogicalEntry) 24
```

The types use Rust's default layout, which the language does not fix; re-run after a toolchain
change. ADR 0021 cites the sizes in Context ("Sizes and speeds") and uses them in every byte
figure derived from them: Options Q1 and Q2, §4 item 6, §6 rule 3, §11, the ARCHITECTURE §8.3
row, and the model's byte counts (Verification, "Model", "Scale").

### 2. Lock hold time: `lockhold.rs`

```
rustc --edition 2021 -O -C target-cpu=x86-64-v3 lockhold.rs -o lockhold && ./lockhold
```

Each run prints two lines of this form; the values depend on the machine and its load and do
not repeat exactly:

```
pull 1 epoch: n=1000000 mean=<ns> ns p50=<ns> p99=<ns> p99.9=<ns> max=<ns> ns
pull 64 epochs: n=1000000 mean=<ns> ns p50=<ns> p99=<ns> p99.9=<ns> max=<ns> ns
```

`lockhold_out.txt` holds four runs between two `uptime` lines (load average ≈ 16–17 on 4 cores
from other work). ADR 0021 quotes the range over the four runs in Context ("Sizes and speeds":
p50, p99, p99.9, mean and max per pull) and in §6 rule 1.

### 3. Entries rewritten: `aadf_entries.py`

```
python3 -I aadf_entries.py
```

Deterministic. Expected output: the first 11 lines of `aadf_entries_out.txt`; the lines after
them are the shell's `time` report (5.8 s here). ADR 0021 cites 4,804–5,765 entries (115–138 KB)
for one chunk, 5,266–6,320 (126–152 KB) for a 4-chunk wall, none for an emptied ground chunk and
7,688 entries (184.5 KB) in a ±15-chunk box, in Context ("Sizes and speeds"), §4 item 6 and §11.

### 4. Representation records: `representation_records.py`

```
python3 -I representation_records.py
```

Deterministic. Expected output: the first 5 lines of `representation_out.txt`, then the shell's
`time` report (0.02 s here). ADR 0021 cites 20.3 / 6.9 / 1.8 / 6.3 records per changed brick and
1.21 / 0.41 / 0.11 / 0.38 MB per tick for radii 0.1 / 0.25 / 0.5 / 1 m in Context ("Sizes and
speeds"), §4 item 6, §6 rule 3 (where the bytes bind at ≈ 16–17 epochs) and §11.

### 5. The model: `epoch_model.py`

```
python3 -I epoch_model.py            # full run: 9 min 43 s here, under load
python3 -I epoch_model.py --quick    # shorter runs
```

The model is seeded and single-threaded. A full run ends with `ALL CHECKS PASSED (<n> s)`; a
failed check raises an exception instead. `full_run.txt` wraps the run in `uptime` and `date`
before and after it, and in the shell's `time`. Apart from those lines and the elapsed times the
model prints (in parentheses, and "in <n> s"), a re-run prints the same lines.

ADR 0021 cites the model in Options (Q1, Q4, Q9–Q14), §6 rule 3, §8.2 and Verification
("Model"). Each figure comes from these lines of `full_run.txt`:

| ADR 0021 figure | Line or block in `full_run.txt` |
|---|---|
| Scale: the transition bound of 17,408 B | `model world: …` |
| Digest: `vx-core`'s 8 vectors | `xxh64: …` |
| Exhaustive per-key check (V4): 87 transitions, 7,569 pairs, 4,264 errors, 13,781 checks, 658,503 triples, 656,607 equal; draft B's two extra rules (Q4, §8.2) | `exhaustive per-key: …`, `draft B's extra rules …` |
| Negative controls | `negative controls (single key): …` |
| Ids across keys: the P1 counterexample; the two-key check (204,800 sequences, 109,350 windows, 36,450 ticks, 17,146 reuses, 14,068 windows, 4,420 and 3,722 records); its negative control | `P1 counterexample …`, `two-key check, generations mod 2: …` and `mod 4: …`, `negative controls (two keys): …` |
| Reference run (a), (b), (c), decoder, (f), stash, resyncs, images, the resync's 6 of 235 bricks | the counters after `reference run: …`, `memory peak …`, `audio worker: …`, `random associativity runs …` |
| (e) Determinism, each variant with its counts | the `determinism vs reference [<variant>]` blocks |
| (e) The stall through the last tick: after it, one image built and one request served by the continued slot | `after the last tick's T9 …` in the block `[renderer and audio worker stall through the last tick]` |
| Q11: 458 records dropped; revision 1's worker loses 465 events | `[ring of 14 records, real-time thread stalls 5 s, no late worker jobs]` and the `control` block after it |
| (d) Memory under a stall | `stall  0.0 s` … `stall 10.0 s` |
| Generation wrap; Q12 | `generation modulus 4: …` |
| Minimum window (Q9, §6 rule 3), table and control | `minimum window sweep …` and the 16 lines after it |
| Stop, pause, V13 and images (Q10) | `stop: …`, `pause: …`, `V13: …`, `image rules (a)-(c): …`, `image rules (d): …` |
| Q17 and §6 rule 5's queue-eviction case (revision 7): I(101) dropped with its continuation, the flag set again, I(166) built by the same `finish_tick`; revision 4's put as the control | `image rules (e): …`, `image rules (e) control: …` |
| Q15 and §3's frame (revision 7): 60 real epochs round-trip; 9 reserved-part and 251 trailing-byte streams rejected; skipping changes the stream and the digest | `later parts (revision 7): …` |
| Q16 and §8.5's preconditions (revision 7): 12 directed transitions, 8 refused, 3 admitted with P1 and P3, the implied-id case; revision 4's consumer as the control | `representation preconditions (revision 7): …` |
| Images while no tick runs (Q13), the start before tick 1 included (§6 rule 5) | `image while no tick runs [<case>]: …` |
| Audio horizon (Q14), table | `audio horizon (a)` … `audio horizon (e)` |
| Run time 9 min 43 s (7 min 3 s user), load average ≈ 10.0–15.9 | the `real` and `user` lines and the `uptime` lines |

Figures from the earlier model revisions:

| ADR 0021 figure (Verification, "Model") | Source |
|---|---|
| Ring of 14 with late jobs, "revision 2's worker: 114 holds, no drop, 1 resync" | `history/rev2/full_run.txt`, block `[ring of 14 records (2 x the most events in one tick)]`: `audio=1`, `0 dropped at a full ring`, `ring waits …: 114` |
| Ring of 3 with late jobs, "revision 2's worker: 12 resyncs and 932 events lost" | `history/rev2/full_run.txt`, block `[ring of 3 records (fewer than the most events in one tick)]`: `audio=12`, `932 lost` |
| "Revision 4's file took 6 min 49 s" | `history/rev4/full_run.txt`, `real 6m48.859s` |
| "Revision 3's file took 5 min 36 s" | `history/rev3/full_run.txt`, `real 5m36.330s` |
| "Revision 2's file took 9 min 9 s" | `history/rev2/full_run.txt`, `real 9m9.320s` |
| "revision 1's 2 min 7 s" | `history/rev1/full_run.txt`, `real 2m7.332s` |

The earlier revisions run the same way:

```
python3 -I history/rev4/epoch_model.py
python3 -I history/rev3/epoch_model.py
python3 -I history/rev2/epoch_model.py
python3 -I history/rev1/epoch_model.py
```

**Revision 5's run against revision 4's** (checked with `diff` after removing the elapsed times
the model prints): every line of revision 4's `full_run.txt` is in revision 5's, unchanged, apart
from the `uptime`, `date` and `time` lines; revision 5 adds four lines (`image rules (e)`, its
control, `later parts (revision 7)` and `representation preconditions (revision 7)`). The exhaustive
and two-key counts are therefore unchanged by the anchor brick, and every reference-run counter
is unchanged by the part frames (the determinism checks compare per-tick digests within one run,
so the new frames change no check).
