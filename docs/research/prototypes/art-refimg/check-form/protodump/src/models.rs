//! Seeded built-model patches (our own rules): a tiled roof patch and a plastered wall corner
//! with exposed stones and quoins. Sizes follow ADR 0023 rev 3 §4 / ADR 0024 §7 and the R-OI
//! form report's advisory bands; nothing is copied from a reference building.

use crate::grid::Grid;
use crate::util::*;
use vx_core::Rng;
use vx_core::dmath::f64 as dm;

/// Finish band (ADR 0023 rev 3 §8 item 3: finishes 1..4095, below what they cover).
pub const M_PLASTER: u16 = 100;
/// Pieces band (4096..61439).
pub const M_TILE: [u16; 3] = [4200, 4201, 4202];
pub const M_DECK: u16 = 4210;
pub const M_STONE: [u16; 3] = [4300, 4301, 4302];
pub const M_QUOIN: [u16; 2] = [4310, 4311];
pub const M_RUBBLE: u16 = 4320;
/// Joint-filler band (61440..65535, above the pieces it separates).
pub const M_MORTAR: u16 = 61440;

fn pick5(u: f64) -> i64 {
    // values -2..=2 with probabilities 0.1, 0.2, 0.4, 0.2, 0.1 (SD 1.095)
    if u < 0.1 {
        -2
    } else if u < 0.3 {
        -1
    } else if u < 0.7 {
        0
    } else if u < 0.9 {
        1
    } else {
        2
    }
}

#[derive(Clone, Copy, Debug)]
pub struct RoofSpec {
    pub seed: u64,
    pub pitch_deg: f64,
    pub courses: i64,
    /// Course exposure along the slope (voxels).
    pub course_p: i64,
    /// Patch width (voxels).
    pub width: i64,
    /// Mean tile pitch across the slope, gap included (voxels).
    pub tile_pitch: i64,
    pub tile_t: i64,
    pub deck_t: i64,
    pub support: bool,
}

impl RoofSpec {
    pub fn slope_len(&self) -> i64 {
        self.courses * self.course_p
    }
}

#[derive(Clone, Copy, Debug)]
struct Tile {
    x0: i64,
    w: i64,
    delta: i64,
    prot: i64,
    tint: usize,
}

#[derive(Clone, Debug, Default)]
pub struct RoofInfo {
    pub tiles: u64,
    pub pitch_mean: f64,
    pub pitch_sd: f64,
    pub pitch_cv: f64,
    pub delta_sd_vox: f64,
    pub delta_sd_course: f64,
    pub prot_share: f64,
    pub slope_len_vox: i64,
    pub roof_voxels: u64,
    pub support_voxels: u64,
}

/// Roof patch: eave line along x at grid-local (o.x .. o.x + width, o.y, o.z); the slope rises
/// toward +z at `pitch_deg`. Local frame: e_s = (0, sin a, cos a) up the slope, e_n = (0, cos a,
/// -sin a) outward (toward -z and up). Deck: 0 <= h < deck_t. Course c spans
/// s in [b_c(x), b_{c+1}(x)) with butt b_c = c*P + delta(tile); its top is
/// deck_t + T + T*(1 - frac) + prot, a sawtooth with a T-voxel step at each butt edge, so tiles
/// are T..2T(+1) voxels thick on a continuous deck. 1-voxel head gaps show the deck.
pub fn build_roof(g: &mut Grid, o: V3, spec: &RoofSpec) -> RoofInfo {
    let (sa, ca) = dm::sin_cos(spec.pitch_deg.to_radians());
    let p = spec.course_p;
    let s_total = spec.courses * p;
    let t = spec.tile_t as f64;
    let deck = spec.deck_t as f64;
    // Course layouts.
    let mut courses: Vec<Vec<Tile>> = Vec::new();
    for c in 0..spec.courses {
        let mut rng = Rng::new(spec.seed, 0, 1000 + c as u32);
        let mut x = -(c % 2) * (spec.tile_pitch / 2);
        let mut v = Vec::new();
        let mut i = 0usize;
        while x < spec.width {
            let w = spec.tile_pitch + pick5(rng.next_f64());
            let delta = pick5(rng.next_f64());
            let prot = i64::from(rng.next_f64() < 0.3);
            // Tint: a fixed function of the course and tile index (no search, ADR 0023 §7 rule 2).
            let tint = ((c as usize) + 2 * i) % 3;
            v.push(Tile { x0: x, w, delta, prot, tint });
            x += w;
            i += 1;
        }
        courses.push(v);
    }
    let tile_at = |c: i64, x: i64| -> Tile {
        let v = &courses[c as usize];
        let k = v.partition_point(|tl| tl.x0 <= x);
        v[k - 1]
    };
    let butt = |c: i64, x: i64| -> f64 {
        if c >= spec.courses {
            s_total as f64
        } else {
            (c * p + tile_at(c, x).delta) as f64
        }
    };
    let mut info = RoofInfo { slope_len_vox: s_total, ..Default::default() };
    // Bounding box in (y, z) from the frame's corners.
    let hmax = deck + 2.0 * t + 2.0;
    let mut ys = Vec::new();
    let mut zs = Vec::new();
    for s in [-3.0, s_total as f64 + 1.0] {
        for h in [-1.0, hmax + 1.0] {
            ys.push(o[1] + s * sa + h * ca);
            zs.push(o[2] + s * ca - h * sa);
        }
    }
    let y0 = ys.iter().cloned().fold(f64::MAX, f64::min).floor() as i64 - 1;
    let y1 = ys.iter().cloned().fold(f64::MIN, f64::max).ceil() as i64 + 1;
    let z0 = zs.iter().cloned().fold(f64::MAX, f64::min).floor() as i64 - 1;
    let z1 = zs.iter().cloned().fold(f64::MIN, f64::max).ceil() as i64 + 1;
    let xo = o[0].floor() as i64;
    for y in y0..=y1 {
        for z in z0..=z1 {
            let dy = y as f64 + 0.5 - o[1];
            let dz = z as f64 + 0.5 - o[2];
            let s = dy * sa + dz * ca;
            let h = dy * ca - dz * sa;
            if h < 0.0 || h >= hmax || s < -3.0 || s >= s_total as f64 {
                continue;
            }
            for lx in 0..spec.width {
                let m = if h < deck {
                    if s >= 0.0 { M_DECK } else { 0 }
                } else {
                    let c0 = ((s / p as f64).floor() as i64).clamp(0, spec.courses - 1);
                    let mut mat = 0;
                    for c in [c0 - 1, c0, c0 + 1] {
                        if c < 0 || c >= spec.courses {
                            continue;
                        }
                        let b0 = butt(c, lx);
                        let b1 = butt(c + 1, lx);
                        if s < b0 || s >= b1 {
                            continue;
                        }
                        let tl = tile_at(c, lx);
                        if lx == tl.x0 + tl.w - 1 {
                            break; // head gap: the deck shows
                        }
                        let frac = (s - b0) / (b1 - b0);
                        let top = deck + t + t * (1.0 - frac) + tl.prot as f64;
                        if h < top {
                            mat = M_TILE[tl.tint];
                        }
                        break;
                    }
                    mat
                };
                if m != 0 && g.set_if_empty(xo + lx, y, z, m) {
                    info.roof_voxels += 1;
                }
            }
        }
    }
    if spec.support {
        // A plastered support wall below the deck plane, 16 voxels thick, 8 behind the eave.
        for y in 0..y1 {
            for z in (o[2] as i64 + 8)..(o[2] as i64 + 24) {
                let dy = y as f64 + 0.5 - o[1];
                let dz = z as f64 + 0.5 - o[2];
                let h = dy * ca - dz * sa;
                if h >= 0.0 {
                    continue;
                }
                for lx in 0..spec.width {
                    if g.set_if_empty(xo + lx, y, z, M_PLASTER) {
                        info.support_voxels += 1;
                    }
                }
            }
        }
    }
    // Statistics of the layout (tiles fully inside the patch).
    let mut ws = Vec::new();
    let mut ds = Vec::new();
    let mut prot = 0u64;
    for v in &courses {
        for tl in v {
            if tl.x0 >= 0 && tl.x0 + tl.w <= spec.width {
                ws.push(tl.w as f64);
                ds.push(tl.delta as f64);
                prot += tl.prot as u64;
            }
        }
    }
    let (wm, wsd) = mean_sd(&ws);
    let (_, dsd) = mean_sd(&ds);
    info.tiles = ws.len() as u64;
    info.pitch_mean = wm;
    info.pitch_sd = wsd;
    info.pitch_cv = wsd / wm;
    info.delta_sd_vox = dsd;
    info.delta_sd_course = dsd / p as f64;
    info.prot_share = prot as f64 / ws.len() as f64;
    info
}

#[derive(Clone, Copy, Debug)]
pub struct WallSpec {
    pub seed: u64,
    /// Main wall length along +x from the outer corner (voxels).
    pub lx: i64,
    /// Return wall length along +z beyond the main wall's thickness (voxels).
    pub lr: i64,
    pub h: i64,
    pub tw: i64,
    pub plaster_t: i64,
    pub face_d: i64,
    pub course: i64,
    pub peel_thr: f64,
}

#[derive(Clone, Debug, Default)]
pub struct WallInfo {
    pub stones_main: u64,
    pub stones_return: u64,
    pub stones_exposed: u64,
    pub exposed_cells: u64,
    pub plaster_cells: u64,
    pub exposed_share: f64,
    pub exposed_share_lower_half: f64,
    pub block_pitch_mean: f64,
    pub block_pitch_sd: f64,
    pub quoins: Vec<(i64, i64, i64)>,
    pub voxels: u64,
}

struct Course {
    blocks: Vec<(i64, i64)>, // (start, pitch incl. head joint)
}

fn layout(seed: u64, stream: u32, n_courses: i64, length: i64) -> Vec<Course> {
    let mut out: Vec<Course> = Vec::new();
    for k in 0..n_courses {
        let mut rng = Rng::new(seed, 0, stream + k as u32);
        let prev: Vec<i64> = out.last().map(|c| c.blocks.iter().map(|(s, w)| s + w - 1).collect()).unwrap_or_default();
        let mut x = 0;
        let mut blocks = Vec::new();
        while x < length {
            let mut w = 16 + 4 * rng.below_u32(5) as i64; // 16..32 voxels: 0.40..0.80 m
            // Running bond: no perpend within 3 voxels of one in the course below.
            for _ in 0..3 {
                let e = x + w - 1;
                if prev.iter().any(|&p| (p - e).abs() < 4) {
                    w += 4;
                } else {
                    break;
                }
            }
            blocks.push((x, w));
            x += w;
        }
        out.push(Course { blocks });
    }
    out
}

fn block_at(c: &Course, a: i64) -> (usize, i64, i64) {
    let k = c.blocks.partition_point(|(s, _)| *s <= a) - 1;
    (k, c.blocks[k].0, c.blocks[k].1)
}

/// Plastered wall corner with an ashlar face over a uniform rubble core (ADR 0023 rev 3 §7 rule
/// 3), courses of 16 voxels with bed joints at y = 15 (mod 16), i.e. y = 7 (mod 8) (ADR 0024 §7),
/// 1-voxel mortar joints, quoins of 32/24 voxels alternating long and short, and whole stones
/// exposed where a low-frequency peel field (biased to the wall base) exceeds a threshold.
/// Grid-local outer corner at `o` (ground level); the main wall runs along +x with its outside
/// face at z = o.z (facing -z); the return wall runs along +z with its outside face at x = o.x.
pub fn build_wall(g: &mut Grid, o: [i64; 3], spec: &WallSpec) -> WallInfo {
    let nc = spec.h / spec.course;
    let main = layout(spec.seed, 2000, nc, spec.lx);
    let ret = layout(spec.seed, 3000, nc, spec.tw + spec.lr);
    let quoin_h = [32i64, 24, 32, 24, 32];
    let mut qy = Vec::new();
    let mut y = 0;
    for (j, &qh) in quoin_h.iter().enumerate() {
        let (a, b) = if j % 2 == 0 { (32, 24) } else { (24, 32) };
        qy.push((y, y + qh, a, b));
        y += qh;
    }
    assert_eq!(y, spec.h, "quoin courses must fill the wall height");
    let mut info = WallInfo { quoins: qy.iter().map(|&(y0, y1, a, b)| (y1 - y0, a, b)).collect(), ..Default::default() };
    // Peel decision per stone (whole stones only).
    let peel = |layout_id: u64, k: i64, start: i64, w: i64| -> bool {
        let ac = start as f64 + w as f64 * 0.5;
        let yc = (k * spec.course) as f64 + spec.course as f64 * 0.5;
        let f = vnoise3([ac / 36.0 + 3.7, yc / 36.0 + 1.3, 0.5 + layout_id as f64 * 7.0], spec.seed ^ 0xABCD) + 0.55 - 1.4 * yc / spec.h as f64;
        let single = unit(hash3(k, start, layout_id as i64, spec.seed)) < 0.03 && yc > 0.5 * spec.h as f64;
        f > spec.peel_thr || single
    };
    let in_quoin = |x: i64, y: i64, z: i64| -> Option<(usize, i64, i64, i64)> {
        for (j, &(y0, y1, a, b)) in qy.iter().enumerate() {
            if y >= y0 && y < y1 && x < a && z < b {
                return Some((j, y1, a, b));
            }
        }
        None
    };
    // Stone statistics.
    let mut pitches = Vec::new();
    for c in &main {
        for &(s, w) in &c.blocks {
            if s + w <= spec.lx {
                pitches.push(w as f64);
            }
        }
        info.stones_main += c.blocks.len() as u64;
    }
    for c in &ret {
        info.stones_return += c.blocks.len() as u64;
    }
    let (pm, psd) = mean_sd(&pitches);
    info.block_pitch_mean = pm;
    info.block_pitch_sd = psd;
    for (lid, lay) in [(0u64, &main), (1u64, &ret)] {
        for (k, c) in lay.iter().enumerate() {
            for &(s, w) in &c.blocks {
                if peel(lid, k as i64, s, w) {
                    info.stones_exposed += 1;
                }
            }
        }
    }
    // Exposed share on the two outside face planes (cells not covered by quoins).
    let mut lower_exp = 0u64;
    let mut lower_all = 0u64;
    for yy in 0..spec.h {
        let k = (yy / spec.course) as usize;
        for along in 0..spec.lx {
            if in_quoin(along, yy, 0).is_some() {
                continue;
            }
            let (_, s, w) = block_at(&main[k], along);
            let e = peel(0, k as i64, s, w);
            if e {
                info.exposed_cells += 1;
            } else {
                info.plaster_cells += 1;
            }
            if yy < spec.h / 2 {
                lower_all += 1;
                lower_exp += e as u64;
            }
        }
        for along in 0..(spec.tw + spec.lr) {
            if in_quoin(0, yy, along).is_some() {
                continue;
            }
            let (_, s, w) = block_at(&ret[k], along);
            let e = peel(1, k as i64, s, w);
            if e {
                info.exposed_cells += 1;
            } else {
                info.plaster_cells += 1;
            }
            if yy < spec.h / 2 {
                lower_all += 1;
                lower_exp += e as u64;
            }
        }
    }
    info.exposed_share = info.exposed_cells as f64 / (info.exposed_cells + info.plaster_cells) as f64;
    info.exposed_share_lower_half = lower_exp as f64 / lower_all as f64;
    // Voxels.
    for yy in 0..spec.h {
        let k = (yy / spec.course) as usize;
        let bed = yy % spec.course == spec.course - 1;
        for z in 0..(spec.tw + spec.lr) {
            for x in 0..spec.lx {
                let main_part = z < spec.tw;
                let ret_part = x < spec.tw;
                if !main_part && !ret_part {
                    continue;
                }
                let m = if let Some((j, y1, a, b)) = in_quoin(x, yy, z) {
                    if yy == y1 - 1 || x == a - 1 || z == b - 1 { M_MORTAR } else { M_QUOIN[j % 2] }
                } else {
                    let (d, along, lay, lid) = if main_part && x >= spec.tw { (z, x, &main, 0u64) } else { (x, z, &ret, 1u64) };
                    let (bi, s, w) = block_at(&lay[k], along);
                    if d < spec.plaster_t {
                        if peel(lid, k as i64, s, w) { 0 } else { M_PLASTER }
                    } else if d < spec.plaster_t + spec.face_d {
                        if bed || along == s + w - 1 {
                            M_MORTAR
                        } else {
                            // Tint: a fixed function of course and block index (no search).
                            M_STONE[(k + 2 * bi) % 3]
                        }
                    } else if d >= spec.tw - spec.plaster_t {
                        M_PLASTER
                    } else {
                        M_RUBBLE
                    }
                };
                if m != 0 && g.set_if_empty(o[0] + x, o[1] + yy, o[2] + z, m) {
                    info.voxels += 1;
                }
            }
        }
    }
    info
}
