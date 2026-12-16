//! B-EPOCH-1, M1 stage (ADR 0021 V19 and §12): the epoch log under consumer scripts, on a
//! synthetic world or a fixture world (`vx-fixtures`), single-threaded in simulated time.
//!
//! The run is deterministic: 60 Hz ticks and 120 Hz platform-loop iterations are simulated (an
//! iteration runs the ticks due, then `flush`, then a renderer frame, a stream-consumer job and,
//! every 30 iterations, a lossy read). A consumer that holds the log's lock at T9 is simulated
//! with `EpochLog::hold_lock` (seeded, per tick). Every counter in the output is a pure function
//! of the arguments; only the `wall` object holds wall-clock times, and it says whether the
//! machine was loaded (ADR 0004: a 1-minute load above 1.5 at the start or the end makes them
//! "load-affected, not a result").
//!
//! Consumer scripts (§12, B-EPOCH-1): `keepup` (poll every frame, uploads resident at once);
//! `backlog` (a 6–16-frame upload backlog every 120 ticks); `stall` (no renderer or stream poll
//! for 10 s = 600 ticks, or half the run if shorter); `random` (random poll and upload
//! schedules); `large2t` (a large epoch every 150 ticks followed by a 2T frame: no renderer frame
//! for 3 iterations); `slowtick` (a large epoch every 150 ticks whose tick takes 3T, followed by
//! 3 catch-up ticks in one iteration).
//!
//! Workload (every script): 0–3 applies per tick, each a sphere at the surface: a DS1-like blast
//! (radius 40–80 voxels) with probability 1/4, else a small edit (radius 4–16); carved with
//! probability 0.6, else filled (rebuilding); every 60 ticks a scripted bulk
//! edit, cycling through carving a tunnel through the ground (Uniform chunks on the synthetic
//! world), building a box in open air, refilling the tunnel and removing the box; the large
//! epochs of `large2t` and `slowtick` carve a 10-voxel slab across the whole region.
//!
//! Checks (unless `--no-check`): I1 at every renderer switch: the shown `Mirror` (built from
//! images and folds) equals a truth `Mirror` that applied every tick epoch E(1), …, E(t) one by
//! one (`same_state`: entries, ids, generations, content), and its entries equal the world's at
//! t (read through `PresentationView` after every tick); at the end its content hash equals the
//! world's; no consumer fewer than W ticks behind gets `Lagged`; the log within §6 rule 4's
//! bound; the stream consumer receives every tick epoch once, in order, except its reported
//! lost ranges. A failed check makes the process exit with status 1.
//!
//! Usage:
//!
//! ```text
//! cargo run --release -p vx-epoch --example b_epoch_1 -- [--world synthetic|w-tg|w-rub-m1|w-city]
//!     [--region X,Y,Z,SX,SY,SZ] [--ticks N] [--seed S] [--script all|keepup|backlog|stall|random|large2t|slowtick]
//!     [--budget BYTES] [--hold-permille P] [--no-check] [--pretty]
//! ```
//!
//! Fixture worlds use `vx-fixtures`' default-test sub-boxes unless `--region` (in chunks) is
//! given; W-TG-L is not offered (its builder is slow, and it is M2's world).

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Instant;

use vx_bench::json::{Json, ObjBuilder};
use vx_core::{I64Vec3, IVec3, Rng, StableHasher};
use vx_epoch::consumer::{AtomicPoll, StreamPoll};
use vx_epoch::epoch_read::EpochRead;
use vx_epoch::epoch_reference::Mirror;
use vx_epoch::log::{CHANGED_RECORD_BYTES, ENTRY_RECORD_BYTES, KEPT_RECORD_BYTES, RETIRED_RECORD_BYTES};
use vx_epoch::{
    AtomicConsumer, Epoch, EpochLog, EpochProducer, LogicalEntry, LossyReader, Retention, StreamConsumer,
    StreamItem,
};
use vx_fixtures::{Fixture, FixtureId};
use vx_jobs::JobSystem;
use vx_voxel::epoch_view::PresentationView;
use vx_voxel::{ChunkKey, EditOp, Extent, MatFilter, MaterialId, Shape, VoxelQuery, VoxelWorld, WorldSource};

const BULK_EVERY: u64 = 60;
const LARGE_EVERY: u64 = 150;
const STALL_TICKS: u64 = 600;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum WorldKind {
    Synthetic,
    Fixture(FixtureId),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Script {
    KeepUp,
    Backlog,
    Stall,
    Random,
    Large2T,
    SlowTick,
}

impl Script {
    const ALL: [Script; 6] =
        [Script::KeepUp, Script::Backlog, Script::Stall, Script::Random, Script::Large2T, Script::SlowTick];

    fn name(self) -> &'static str {
        match self {
            Script::KeepUp => "keepup",
            Script::Backlog => "backlog",
            Script::Stall => "stall",
            Script::Random => "random",
            Script::Large2T => "large2t",
            Script::SlowTick => "slowtick",
        }
    }

    fn large_epochs(self) -> bool {
        matches!(self, Script::Large2T | Script::SlowTick)
    }
}

struct Args {
    world: WorldKind,
    region: Option<Extent>,
    ticks: u64,
    seed: u64,
    scripts: Vec<Script>,
    budget: u64,
    hold_permille: u32,
    check: bool,
    pretty: bool,
    command: String,
}

fn parse_args() -> Result<Args, String> {
    let argv: Vec<String> = std::env::args().collect();
    let mut a = Args {
        world: WorldKind::Synthetic,
        region: None,
        ticks: 900,
        seed: 1,
        scripts: Script::ALL.to_vec(),
        budget: 8 << 20,
        hold_permille: 30,
        check: true,
        pretty: false,
        command: argv.join(" "),
    };
    let mut it = argv.iter().skip(1);
    while let Some(arg) = it.next() {
        let mut val = || it.next().ok_or_else(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--world" => {
                a.world = match val()?.as_str() {
                    "synthetic" => WorldKind::Synthetic,
                    "w-tg" => WorldKind::Fixture(FixtureId::WTg),
                    "w-rub-m1" => WorldKind::Fixture(FixtureId::WRubM1),
                    "w-city" => WorldKind::Fixture(FixtureId::WCity),
                    w => return Err(format!("--world: unknown world {w:?}")),
                }
            }
            "--region" => {
                let v: Vec<i64> = val()?
                    .split(',')
                    .map(|s| s.trim().parse::<i64>().map_err(|e| format!("--region: {e}")))
                    .collect::<Result<_, _>>()?;
                if v.len() != 6 || v[3..].iter().any(|&s| s <= 0) {
                    return Err("--region needs X,Y,Z,SX,SY,SZ (chunks, sizes > 0)".into());
                }
                let e = Extent::from_chunks(
                    IVec3::new(v[0] as i32, v[1] as i32, v[2] as i32),
                    [v[3] as u32, v[4] as u32, v[5] as u32],
                )
                .map_err(|e| format!("--region: {e:?}"))?;
                a.region = Some(e);
            }
            "--ticks" => a.ticks = val()?.parse().map_err(|e| format!("--ticks: {e}"))?,
            "--seed" => a.seed = val()?.parse().map_err(|e| format!("--seed: {e}"))?,
            "--script" => {
                let s = val()?;
                a.scripts = if s == "all" {
                    Script::ALL.to_vec()
                } else {
                    vec![
                        *Script::ALL
                            .iter()
                            .find(|x| x.name() == s.as_str())
                            .ok_or_else(|| format!("--script: unknown script {s:?}"))?,
                    ]
                };
            }
            "--budget" => a.budget = val()?.parse().map_err(|e| format!("--budget: {e}"))?,
            "--hold-permille" => {
                a.hold_permille = val()?.parse().map_err(|e| format!("--hold-permille: {e}"))?
            }
            "--no-check" => a.check = false,
            "--pretty" => a.pretty = true,
            "--help" | "-h" => return Err(String::new()),
            x => return Err(format!("unknown argument {x:?}")),
        }
    }
    if a.ticks < 10 {
        return Err("--ticks must be at least 10".into());
    }
    if a.budget == 0 || a.hold_permille > 1000 {
        return Err("--budget must be > 0 and --hold-permille at most 1000".into());
    }
    Ok(a)
}

// ------------------------------------------------------------------------------------------------
// Worlds.

/// Uniform ground below y = 64, a layered surface with rolling hills up to y ≈ 94, towers on a
/// 160-voxel grid up to y ≈ 142, empty above.
struct Synthetic;

impl Synthetic {
    fn height(x: i32, z: i32) -> i32 {
        let tri = |v: i32, p: i32| (v.rem_euclid(p) - p / 2).abs();
        72 + tri(x, 96) / 4 + tri(z + 17, 80) / 4
    }
}

impl WorldSource for Synthetic {
    fn material(&self, p: IVec3) -> MaterialId {
        if p.y < 64 {
            return 1;
        }
        let h = Synthetic::height(p.x, p.z);
        let tower = p.x.rem_euclid(160) < 12 && p.z.rem_euclid(160) < 12 && p.y < h + 48;
        if p.y < h - 3 {
            2
        } else if p.y < h || tower {
            3 + (p.x / 8 + p.z / 8).rem_euclid(3) as MaterialId
        } else {
            0
        }
    }

    fn chunk_hint(&self, c: ChunkKey) -> Option<MaterialId> {
        if c.y >= 0 && (c.y + 1) * 64 <= 64 {
            Some(1)
        } else if c.y * 64 >= 192 {
            Some(0)
        } else {
            None
        }
    }
}

fn default_region(w: WorldKind) -> Extent {
    let (min, size) = match w {
        WorldKind::Synthetic => ([-4, 0, -4], [8, 4, 8]),
        // vx-fixtures' default-test sub-boxes (also tests/fixture_coherence.rs).
        WorldKind::Fixture(FixtureId::WTg) => ([16, 0, 16], [2, 8, 2]),
        WorldKind::Fixture(FixtureId::WRubM1) => ([45, 0, 45], [2, 8, 2]),
        WorldKind::Fixture(_) => ([2, 0, 6], [5, 8, 1]),
    };
    Extent::from_chunks(IVec3::new(min[0], min[1], min[2]), size).expect("default region")
}

fn build_world(w: WorldKind, region: Extent) -> VoxelWorld {
    match w {
        WorldKind::Synthetic => VoxelWorld::build(region, &Synthetic).expect("synthetic world builds"),
        WorldKind::Fixture(id) => {
            Fixture::canonical(id).build_region(region, &JobSystem::new(0)).expect("fixture region builds")
        }
    }
}

fn world_name(w: WorldKind) -> &'static str {
    match w {
        WorldKind::Synthetic => "synthetic",
        WorldKind::Fixture(id) => id.name(),
    }
}

// ------------------------------------------------------------------------------------------------
// Workload.

fn surface(w: &VoxelWorld, x: i32, z: i32) -> Option<i32> {
    let e = w.extent();
    (e.min_voxel().y..=e.max_voxel().y).rev().find(|&y| w.material(IVec3::new(x, y, z)) != 0)
}

/// A box clamped to the extent, or `None` if nothing is left.
fn clamped_box(e: &Extent, lo: IVec3, hi: IVec3) -> Option<Shape> {
    let (min, max) = (e.min_voxel(), e.max_voxel() + IVec3::ONE);
    let lo = IVec3::new(lo.x.max(min.x), lo.y.max(min.y), lo.z.max(min.z));
    let hi = IVec3::new(hi.x.min(max.x), hi.y.min(max.y), hi.z.min(max.z));
    (lo.x < hi.x && lo.y < hi.y && lo.z < hi.z).then(|| Shape::voxel_box(lo, hi).expect("non-empty box"))
}

/// 0–3 applies per tick, each a sphere at the surface: a DS1-like blast (radius 40–80 voxels,
/// DS1's r = 2 m at 40 voxels/m) with probability 1/4, else a small edit (radius 4–16); carved
/// with probability 0.6, else filled (rebuilding).
fn random_applies(w: &VoxelWorld, rng: &mut Rng) -> Vec<Vec<EditOp>> {
    let e = w.extent();
    let (lo, hi) = (e.min_voxel(), e.max_voxel());
    (0..rng.range_i32(0, 4))
        .map(|_| {
            let x = rng.range_i32(lo.x, hi.x + 1);
            let z = rng.range_i32(lo.z, hi.z + 1);
            let y = surface(w, x, z).unwrap_or(lo.y);
            let c = I64Vec3::new(x as i64 * 256 + 128, y as i64 * 256 + 128, z as i64 * 256 + 128);
            let r = if rng.chance(0.25) { rng.range_i64(40, 81) } else { rng.range_i64(4, 17) };
            let s = Shape::sphere(c, 256 * r).expect("sphere");
            if rng.chance(0.6) {
                vec![EditOp::carve(s, MatFilter::Any)]
            } else {
                vec![EditOp::fill(s, 1 + rng.below_u32(9) as MaterialId, MatFilter::Any).expect("fill")]
            }
        })
        .collect()
}

/// Reference points of the region for the scripted edits: the centre column, its surface and a
/// ground level below it.
struct Anchors {
    centre: IVec3,
    ground: i32,
    top: i32,
}

fn anchors(w: &VoxelWorld) -> Anchors {
    let e = w.extent();
    let (lo, hi) = (e.min_voxel(), e.max_voxel());
    let c = IVec3::new((lo.x + hi.x) / 2, 0, (lo.z + hi.z) / 2);
    let s = surface(w, c.x, c.z).unwrap_or(lo.y + 64);
    // The synthetic world's Uniform ground is y < 64.
    let ground = if s > 64 { 30 } else { (s - 30).max(lo.y + 4) };
    Anchors { centre: IVec3::new(c.x, s, c.z), ground, top: s }
}

/// The scripted bulk edit of kind `k` (cycling every BULK_EVERY ticks).
fn bulk_apply(w: &VoxelWorld, a: &Anchors, k: u64) -> Option<EditOp> {
    let e = w.extent();
    let c = a.centre;
    let tunnel = clamped_box(
        &e,
        IVec3::new(e.min_voxel().x, a.ground, c.z - 8),
        IVec3::new(e.min_voxel().x + 256, a.ground + 20, c.z + 8),
    );
    let building = clamped_box(
        &e,
        IVec3::new(c.x - 64, a.top + 20, c.z - 32),
        IVec3::new(c.x + 64, a.top + 50, c.z + 32),
    );
    match k % 4 {
        0 => tunnel.map(|s| EditOp::carve(s, MatFilter::Any)),
        1 => building.map(|s| EditOp::fill(s, 5, MatFilter::Any).expect("fill")),
        2 => tunnel.map(|s| EditOp::fill(s, 1, MatFilter::Any).expect("fill")),
        _ => building.map(|s| EditOp::carve(s, MatFilter::Any)),
    }
}

/// A large epoch: a 10-voxel slab across the whole region at ground level, carved and refilled
/// alternately.
fn large_apply(w: &VoxelWorld, a: &Anchors, k: u64) -> Option<EditOp> {
    let e = w.extent();
    let s = clamped_box(
        &e,
        IVec3::new(e.min_voxel().x, a.ground, e.min_voxel().z),
        IVec3::new(e.max_voxel().x + 1, a.ground + 10, e.max_voxel().z + 1),
    )?;
    Some(if k.is_multiple_of(2) {
        EditOp::carve(s, MatFilter::Any)
    } else {
        EditOp::fill(s, 1, MatFilter::Any).expect("fill")
    })
}

// ------------------------------------------------------------------------------------------------
// Ground truth for I1.

fn entry_word(e: LogicalEntry) -> u64 {
    match e {
        LogicalEntry::Empty { aadf } => aadf.iter().fold(1u64, |h, &d| (h << 4) | d as u64),
        LogicalEntry::Uniform { material, base } => (2 << 60) | ((material as u64) << 32) | base.0 as u64,
        LogicalEntry::Node => 3 << 60,
    }
}

fn hash_entries(it: impl Iterator<Item = (ChunkKey, LogicalEntry)>) -> u64 {
    use std::hash::Hasher;
    let mut h = StableHasher::new();
    for (c, e) in it {
        h.write(&[c.lod]);
        h.write(&c.x.to_le_bytes());
        h.write(&c.y.to_le_bytes());
        h.write(&c.z.to_le_bytes());
        h.write(&entry_word(e).to_le_bytes());
    }
    h.finish()
}

fn world_entries(w: &VoxelWorld) -> u64 {
    let mut v = Vec::with_capacity(w.extent().chunk_count());
    PresentationView::for_each_chunk(w, &mut |c, e| v.push((c, e)));
    hash_entries(v.into_iter())
}

// ------------------------------------------------------------------------------------------------
// One run.

#[derive(Default)]
struct ListTotals {
    records: u64,
    bytes: u64,
    max_bytes: u64,
}

impl ListTotals {
    fn add(&mut self, records: u64, bytes: u64) {
        self.records += records;
        self.bytes += bytes;
        self.max_bytes = self.max_bytes.max(bytes);
    }

    fn json(&self, ticks: u64) -> Json {
        ObjBuilder::new()
            .put("records_total", Json::u64(self.records))
            .put("bytes_total", Json::u64(self.bytes))
            .put("bytes_mean_per_tick", Json::f64(self.bytes as f64 / ticks as f64))
            .put("bytes_max_per_tick", Json::u64(self.max_bytes))
            .build()
    }
}

struct Failures(Vec<String>);

fn run(a: &Args, script: Script, region: Extent) -> (Json, Failures) {
    let mut fail = Vec::new();
    let mut w = build_world(a.world, region);
    let anchors = anchors(&w);
    let log = EpochLog::new();
    let mut p = EpochProducer::new(&w, 0, log.clone());
    let i0_bytes = log.image().expect("I(0) in the slot").byte_size();
    let n = a.ticks;
    let w_min = Retention::M1.min_window as u64;

    // Ground truth: the world's entries per tick (index t), and a truth mirror that applies every
    // tick epoch one by one, advanced to the renderer's shown tick at each switch.
    let mut entries = Vec::new();
    let mut truth = Mirror::new(region);
    let mut truth_pending: VecDeque<Arc<Epoch>> = VecDeque::new();
    if a.check {
        entries.push(world_entries(&w));
        truth.apply(&log.image().expect("I(0)")).expect("I(0) applies");
    }

    let mut renderer = AtomicConsumer::new(log.clone());
    let mut shown = Mirror::new(region);
    let mut left: Option<u64> = None;
    let mut upload_block = 0u64;
    let mut renderer_pause = 0u64;
    let mut stream = StreamConsumer::new(log.clone());
    let mut lossy = LossyReader::new(log.clone());
    let mut sched = Rng::new(a.seed, 0, 0x5c4ed);

    let mut retired = ListTotals::default();
    let mut changed = ListTotals::default();
    let mut kept = ListTotals::default();
    let mut ent = ListTotals::default();
    let mut payloads = ListTotals::default();
    let mut epoch_bytes = ListTotals::default();
    let (mut largest_tick, mut empty_epochs, mut applies, mut bulk_edits, mut large_epochs) =
        (0u64, 0u64, 0u64, 0, 0);
    let (mut iterations, mut frames, mut held_ticks, mut held_flushes) = (0u64, 0u64, 0u64, 0u64);
    let (mut i1_checked, mut i1_fail, mut entries_fail, mut lagged_within_w) = (0u64, 0u64, 0u64, 0u64);
    let (mut upload_total, mut max_shown_lag, mut stream_peak_bytes, mut lossy_reads) =
        (0u64, 0u64, 0u64, 0u64);
    let (mut next_stream_tick, mut stream_ok, mut stream_lost) = (1u64, true, 0u64);
    let (mut apply_ns, mut finish_ns, mut consumer_ns, mut check_ns) = (0u128, 0u128, 0u128, 0u128);
    let mut catchup = 0u64;
    let stall_start = n / 6;
    let stall_end = stall_start + STALL_TICKS.min(n / 2);

    let mut t = 0u64;
    let mut drain_iterations = 0u64;
    loop {
        iterations += 1;
        // ---- Ticks due in this iteration (60 Hz ticks, 120 Hz iterations).
        let mut due = if iterations % 2 == 1 { 1 } else { 0 } + std::mem::take(&mut catchup);
        let mut hold_through_flush = None;
        while due > 0 && t < n {
            due -= 1;
            t += 1;
            let mut rng = Rng::new(a.seed, t, 0x770c);
            let mut tick_applies = random_applies(&w, &mut rng);
            if t.is_multiple_of(BULK_EVERY)
                && let Some(op) = bulk_apply(&w, &anchors, t / BULK_EVERY)
            {
                tick_applies.push(vec![op]);
                bulk_edits += 1;
            }
            let large = script.large_epochs() && t % LARGE_EVERY == LARGE_EVERY / 2;
            if large && let Some(op) = large_apply(&w, &anchors, t / LARGE_EVERY) {
                tick_applies.push(vec![op]);
                large_epochs += 1;
            }
            for ops in &tick_applies {
                let r = w.apply(t, ops);
                let t0 = Instant::now();
                p.add_apply(&r.delta, &w);
                apply_ns += t0.elapsed().as_nanos();
                applies += 1;
            }
            // A consumer holds the lock at T9 (seeded).
            let hold = (sched.below_u32(1000) < a.hold_permille).then(|| log.hold_lock());
            let t0 = Instant::now();
            let e = p.finish_tick(t, &w);
            finish_ns += t0.elapsed().as_nanos();
            if let Some(h) = hold {
                held_ticks += 1;
                if sched.chance(0.5) && hold_through_flush.is_none() {
                    hold_through_flush = Some(h);
                }
            }
            let v = e.voxel();
            retired.add(v.retired().len() as u64, v.retired().len() as u64 * RETIRED_RECORD_BYTES);
            changed.add(v.changed().len() as u64, v.changed().len() as u64 * CHANGED_RECORD_BYTES);
            kept.add(v.kept().len() as u64, v.kept().len() as u64 * KEPT_RECORD_BYTES);
            ent.add(v.entries().len() as u64, v.entries().len() as u64 * ENTRY_RECORD_BYTES);
            payloads.add(0, v.payloads().len() as u64);
            if e.byte_size() > epoch_bytes.max_bytes {
                largest_tick = t;
            }
            epoch_bytes.add(1, e.byte_size());
            empty_epochs += (e.byte_size() == 0) as u64;
            if a.check {
                let t0 = Instant::now();
                entries.push(world_entries(&w));
                truth_pending.push_back(e.clone());
                check_ns += t0.elapsed().as_nanos();
            }
            if large {
                match script {
                    Script::Large2T => renderer_pause = 3,
                    Script::SlowTick => catchup = 3,
                    _ => {}
                }
            }
        }
        if t == n && drain_iterations == 0 {
            drop(hold_through_flush.take());
            p.settle(&w);
        }
        if t == n {
            drain_iterations += 1;
        }
        // ---- The platform loop's flush (it meets a held lock if the hold lasts).
        if hold_through_flush.is_some() {
            held_flushes += 1;
        }
        p.flush(&w);
        drop(hold_through_flush);
        let draining = t == n;

        // ---- Renderer frame.
        let stalled = script == Script::Stall && t > stall_start && t <= stall_end && !draining;
        let paused = renderer_pause > 0 && !draining;
        renderer_pause = renderer_pause.saturating_sub(1);
        let polls = match script {
            Script::Random if !draining => sched.chance(0.7),
            _ => true,
        };
        if !stalled && !paused && polls {
            frames += 1;
            let cursor = renderer.cursor();
            let newest = log.retained().map(|r| r.1);
            let resyncs = renderer.stats().resyncs;
            let t0 = Instant::now();
            let polled = renderer.poll();
            if renderer.stats().resyncs > resyncs {
                left = None;
                if let (Some(c), Some(nw)) = (cursor, newest)
                    && nw.saturating_sub(c) < w_min
                {
                    lagged_within_w += 1;
                }
            }
            if polled != AtomicPoll::WaitingForImage && renderer.frozen().is_none() {
                renderer.freeze();
            }
            consumer_ns += t0.elapsed().as_nanos();
            if script == Script::Backlog && !draining && t % 120 == 60 && upload_block == 0 {
                upload_block = sched.range_i64(6, 17) as u64;
            }
            let uploads = match script {
                _ if draining => true,
                Script::Backlog => upload_block == 0,
                Script::Random => sched.chance(0.6),
                _ => true,
            };
            upload_block = upload_block.saturating_sub(1);
            if let Some(f) = renderer.frozen() {
                if left.is_none() {
                    let v = f.transition.voxel();
                    let bytes = v.payloads().len() as u64
                        + 8 * (v.changed().len() + v.entries().len()) as u64
                        + 4 * (v.retired().len() + v.kept().len()) as u64;
                    left = Some(bytes.max(1));
                }
                let budget = if script == Script::KeepUp { u64::MAX } else { a.budget };
                if uploads {
                    let l = left.expect("measured");
                    let step = l.min(budget);
                    upload_total += step;
                    left = Some(l - step);
                }
                if left == Some(0) {
                    let f = renderer.switch().expect("frozen");
                    left = None;
                    if a.check {
                        let t0 = Instant::now();
                        if f.restart {
                            shown = Mirror::new(region);
                        }
                        shown.apply(&f.transition).expect("a consumer applies what it pulled");
                        shown.ack();
                        let st = f.transition.to();
                        while truth_pending.front().is_some_and(|e| e.to() <= st) {
                            let e = truth_pending.pop_front().expect("non-empty");
                            truth.apply(&e).expect("tick epochs apply in order");
                            truth.ack();
                        }
                        i1_checked += 1;
                        if !shown.same_state(&truth) {
                            i1_fail += 1;
                        }
                        if hash_entries(shown.entries()) != entries[st as usize] {
                            entries_fail += 1;
                        }
                        check_ns += t0.elapsed().as_nanos();
                    }
                }
            }
            if let Some(s) = renderer.shown_to() {
                max_shown_lag = max_shown_lag.max(t - s);
            }
        }

        // ---- Stream consumer job.
        if !stalled {
            let cursor = stream.cursor();
            let newest = log.retained().map(|r| r.1);
            let gaps = stream.stats().gaps;
            let polled = stream.poll();
            if stream.stats().gaps > gaps
                && let (Some(c), Some(nw)) = (cursor, newest)
                && nw.saturating_sub(c) < w_min
            {
                lagged_within_w += 1;
            }
            stream_peak_bytes = stream_peak_bytes.max(stream.held_bytes());
            if polled != StreamPoll::WaitingForImage {
                while let Some(item) = stream.next_item() {
                    match item {
                        StreamItem::Epoch(e) => {
                            stream_ok &= e.to() == next_stream_tick;
                            next_stream_tick = e.to() + 1;
                        }
                        StreamItem::Image { image, lost } => {
                            if let Some((x, y)) = lost {
                                stream_ok &= x == next_stream_tick && y == image.to();
                                stream_lost += y - x + 1;
                            } else {
                                stream_ok &= image.to() + 1 == next_stream_tick || next_stream_tick == 1;
                            }
                            next_stream_tick = image.to() + 1;
                        }
                    }
                }
            }
        }

        // ---- Lossy reader (VXP-like), every 30 iterations.
        if iterations.is_multiple_of(30)
            && let Some((oldest_from, newest_to)) = log.retained()
        {
            let from = newest_to.saturating_sub(8).max(oldest_from);
            if from < newest_to && lossy.read_range(from, newest_to).is_ok() {
                lossy_reads += 1;
            }
        }

        if draining {
            let r_done = renderer.is_idle() && renderer.shown_to() == Some(n);
            let s_done = stream.cursor() == Some(n) && stream.held_items() == 0 && !stream.is_waiting();
            if r_done && s_done {
                break;
            }
            if drain_iterations > 100_000 {
                fail.push(format!("{}: consumers did not drain after the last tick", script.name()));
                break;
            }
        }
    }
    stream_ok &= next_stream_tick == n + 1;
    // The shown state at the end is the world's (content hash, V2's relation).
    let final_content_ok = !a.check || shown.content_hash() == w.content_hash();
    if !final_content_ok {
        fail.push(format!("{}: the final shown content differs from the world's", script.name()));
    }

    // Image build time and bytes of I(n) (a fresh unlogged producer; outside the run).
    let t0 = Instant::now();
    let img = EpochProducer::unlogged(&w, n).image(&w);
    let image_ms = t0.elapsed().as_secs_f64() * 1e3;

    let ps = p.stats();
    let ls = log.stats();
    let rs = renderer.stats();
    let ss = stream.stats();
    let w8 = 8 * ps.largest_epoch_bytes;
    let bound = Retention::M1.queue_bytes.max(w8) + Retention::M1.stash_bytes.max(w8);
    let log_ok = ps.log_peak_bytes <= bound;
    let binding = match (ls.evicted_by_count > 0, ls.evicted_by_bytes > 0) {
        (false, false) => "none",
        (true, false) => "count",
        (false, true) => "bytes",
        (true, true) => "count and bytes",
    };
    if i1_fail > 0 || entries_fail > 0 {
        fail.push(format!("{}: I1 failed at {i1_fail} switches, entries at {entries_fail}", script.name()));
    }
    if lagged_within_w > 0 {
        fail.push(format!("{}: {lagged_within_w} Lagged within W ticks", script.name()));
    }
    if !log_ok {
        fail.push(format!("{}: log peak {} above the bound {bound}", script.name(), ps.log_peak_bytes));
    }
    if !stream_ok {
        fail.push(format!("{}: the stream consumer missed or repeated a tick", script.name()));
    }
    let records = retired.records + changed.records + kept.records + ent.records;
    let json = ObjBuilder::new()
        .put("script", Json::str(script.name()))
        .put("ticks", Json::u64(n))
        .put("iterations", Json::u64(iterations))
        .put("renderer_frames", Json::u64(frames))
        .put(
            "workload",
            ObjBuilder::new()
                .put("applies", Json::u64(applies))
                .put("bulk_edits", Json::u64(bulk_edits))
                .put("large_epochs", Json::u64(large_epochs))
                .put("ticks_with_lock_held_at_t9", Json::u64(held_ticks))
                .put("flushes_with_lock_held", Json::u64(held_flushes))
                .build(),
        )
        .put(
            "epochs",
            ObjBuilder::new()
                .put("records_total", Json::u64(records))
                .put("bytes", epoch_bytes.json(n))
                .put("largest_epoch_bytes", Json::u64(ps.largest_epoch_bytes))
                .put("largest_epoch_tick", Json::u64(largest_tick))
                .put("empty_epochs", Json::u64(empty_epochs))
                .put("retired", retired.json(n))
                .put("changed", changed.json(n))
                .put("kept", kept.json(n))
                .put("entries", ent.json(n))
                .put("payloads", payloads.json(n))
                .build(),
        )
        .put(
            "images",
            ObjBuilder::new()
                .put("i0_bytes", Json::u64(i0_bytes))
                .put("in_bytes", Json::u64(img.byte_size()))
                .put("built_for_requests", Json::u64(ps.images_built))
                .put("peak_bytes", Json::u64(ps.image_peak_bytes))
                .put("requests_served_by_slot", Json::u64(ps.image_requests_served_by_slot))
                .put("requests_deferred", Json::u64(ps.image_requests_deferred))
                .put("images_waited", Json::u64(ps.images_waited))
                .put("waiting_images_dropped", Json::u64(ps.waiting_images_dropped))
                .build(),
        )
        .put(
            "log",
            ObjBuilder::new()
                .put("queue_peak_epochs", Json::u64(ls.queue_peak_epochs))
                .put("queue_peak_bytes", Json::u64(ls.queue_peak_bytes))
                .put("log_peak_bytes", Json::u64(ps.log_peak_bytes))
                .put("log_bound_bytes", Json::u64(bound))
                .put("evicted_by_count", Json::u64(ls.evicted_by_count))
                .put("evicted_by_bytes", Json::u64(ls.evicted_by_bytes))
                .put("binding_limit", Json::str(binding))
                .put("cleared_by_gap", Json::u64(ls.cleared_by_gap))
                .put("slot_puts", Json::u64(ls.slot_puts))
                .put("slot_drops", Json::u64(ls.slot_drops))
                .put("pulls", Json::u64(ls.pulls))
                .put("lagged", Json::u64(ls.lagged))
                .build(),
        )
        .put(
            "stash",
            ObjBuilder::new()
                .put("publishes", Json::u64(ps.stash_publishes))
                .put("drops", Json::u64(ps.stash_drops))
                .put("drops_by_bytes", Json::u64(ps.stash_drops_by_bytes))
                .put("peak_epochs", Json::u64(ps.stash_peak_epochs))
                .put("peak_bytes", Json::u64(ps.stash_peak_bytes))
                .put("flush_publishes", Json::u64(ps.flush_publishes))
                .put("flush_lock_misses", Json::u64(ps.flush_lock_misses))
                .put("settle_publishes", Json::u64(ps.settle_publishes))
                .put("gap_clears", Json::u64(ps.gap_clears))
                .build(),
        )
        .put(
            "renderer",
            ObjBuilder::new()
                .put("polls", Json::u64(rs.polls))
                .put("switches", Json::u64(rs.switches))
                .put("resyncs", Json::u64(rs.resyncs))
                .put("images_taken", Json::u64(rs.images_taken))
                .put("image_waits", Json::u64(rs.image_waits))
                .put("merges", Json::u64(rs.merges))
                .put("peak_held_bytes", Json::u64(rs.peak_held_bytes))
                .put("max_shown_lag_ticks", Json::u64(max_shown_lag))
                .put("upload_bytes_total", Json::u64(upload_total))
                .build(),
        )
        .put(
            "stream",
            ObjBuilder::new()
                .put("pulled_epochs", Json::u64(ss.pulled_epochs))
                .put("gaps", Json::u64(ss.gaps))
                .put("lost_ticks", Json::u64(ss.lost_ticks))
                .put("dropped_on_lag", Json::u64(ss.dropped_on_lag))
                .put("peak_held_items", Json::u64(ss.peak_held_items))
                .put("peak_held_bytes", Json::u64(stream_peak_bytes))
                .build(),
        )
        .put("lossy_reads", Json::u64(lossy_reads))
        .put(
            "checks",
            ObjBuilder::new()
                .put("enabled", Json::Bool(a.check))
                .put("i1_switches_checked", Json::u64(i1_checked))
                .put("i1_failures", Json::u64(i1_fail))
                .put("final_content_hash_equal", Json::Bool(final_content_ok))
                .put("atomic_entries_mismatches", Json::u64(entries_fail))
                .put("lagged_within_w", Json::u64(lagged_within_w))
                .put("log_within_bound", Json::Bool(log_ok))
                .put("stream_once_in_order", Json::Bool(stream_ok))
                .put("stream_lost_ticks_reported", Json::u64(stream_lost))
                .build(),
        )
        .put(
            "wall",
            ObjBuilder::new()
                .put("add_apply_ns_total", Json::u64(apply_ns as u64))
                .put("finish_tick_ns_total", Json::u64(finish_ns as u64))
                .put(
                    "producer_ns_per_record",
                    Json::f64((apply_ns + finish_ns) as f64 / records.max(1) as f64),
                )
                .put(
                    "producer_ns_per_payload_byte",
                    Json::f64((apply_ns + finish_ns) as f64 / payloads.bytes.max(1) as f64),
                )
                .put("renderer_poll_freeze_ns_total", Json::u64(consumer_ns as u64))
                .put("image_build_ms", Json::f64(image_ms))
                .put("checks_ns_total", Json::u64(check_ns as u64))
                .build(),
        )
        .build();
    (json, Failures(fail))
}

fn main() {
    let a = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            if !e.is_empty() {
                eprintln!("b_epoch_1: {e}");
            }
            eprintln!(
                "usage: b_epoch_1 [--world synthetic|w-tg|w-rub-m1|w-city] [--region X,Y,Z,SX,SY,SZ] [--ticks N] \
                 [--seed S] [--script all|keepup|backlog|stall|random|large2t|slowtick] [--budget BYTES] \
                 [--hold-permille P] [--no-check] [--pretty]"
            );
            std::process::exit(2);
        }
    };
    let region = a.region.unwrap_or_else(|| default_region(a.world));
    let load_start = vx_bench::machine::load_snapshot();
    let date = vx_bench::machine::now_utc();
    let mut runs = Vec::new();
    let mut failures = Vec::new();
    for &s in &a.scripts {
        let (j, f) = run(&a, s, region);
        runs.push(j);
        failures.extend(f.0);
    }
    let load_end = vx_bench::machine::load_snapshot();
    let loaded = |l: &vx_bench::machine::LoadSnapshot| l.load.is_none_or(|v| v[0] > 1.5);
    let wall_status = if loaded(&load_start) || loaded(&load_end) {
        "load-affected, not a result (ADR 0004: 1-minute load above 1.5)"
    } else {
        "single run; wall times are informative only (no repetition, no confidence interval)"
    };
    let load_json = |l: &vx_bench::machine::LoadSnapshot| l.load.map_or(Json::Null, |v| Json::f64_array(&v));
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let (rmin, rsize) = (region.min_chunk(), region.size_chunks());
    let out = ObjBuilder::new()
        .put("benchmark", Json::str("B-EPOCH-1"))
        .put("stage", Json::str("M1 (vx-epoch alone, simulated consumers, single-threaded simulated time)"))
        .put("command", Json::str(a.command.clone()))
        .put("date_utc", Json::str(date))
        .put("git", vx_bench::machine::git_info(dir).to_json())
        .put("machine", vx_bench::machine::machine().to_json())
        .put("toolchain", vx_bench::machine::toolchain().to_json())
        .put("load_start", load_json(&load_start))
        .put("load_end", load_json(&load_end))
        .put("wall_status", Json::str(wall_status))
        .put("world", Json::str(world_name(a.world)))
        .put(
            "region_chunks",
            ObjBuilder::new()
                .put(
                    "min",
                    Json::Arr(vec![
                        Json::i64(rmin.x as i64),
                        Json::i64(rmin.y as i64),
                        Json::i64(rmin.z as i64),
                    ]),
                )
                .put("size", Json::Arr(rsize.iter().map(|&s| Json::u64(s as u64)).collect()))
                .build(),
        )
        .put("seed", Json::u64(a.seed))
        .put("upload_budget_bytes_per_frame", Json::u64(a.budget))
        .put("hold_permille", Json::u64(a.hold_permille as u64))
        .put(
            "retention",
            ObjBuilder::new()
                .put("max_epochs", Json::u64(Retention::M1.max_epochs as u64))
                .put("queue_bytes", Json::u64(Retention::M1.queue_bytes))
                .put("stash_bytes", Json::u64(Retention::M1.stash_bytes))
                .put("min_window", Json::u64(Retention::M1.min_window as u64))
                .build(),
        )
        .put("runs", Json::Arr(runs))
        .put("failures", Json::Arr(failures.iter().map(|f| Json::str(f.clone())).collect()))
        .build();
    println!("{}", if a.pretty { out.to_pretty() } else { out.to_compact() });
    if !failures.is_empty() {
        std::process::exit(1);
    }
}
