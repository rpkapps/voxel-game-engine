//! Provisional material ids and the per-voxel material rules of the fixtures.
//!
//! STUB: provisional ids until the vx-material schema (M1 gate 5). The `vx-material` crate, not
//! yet implemented, will define the real materials under its schema (ADR 0025, Proposed), and
//! these fixtures will take their ids from its default set v1 through the edge `vx-fixtures` ->
//! `vx-material` (ADR 0025 rule 66, ADR 0029 L58). Until then these constants only give the
//! fixtures realistic per-voxel material variation, so that B-REP-1's bytes per brick and
//! B-ID-1's counts mean something. Changing any value changes every fixture golden.
//!
//! The numbering follows report 01's prototype (`docs/research/prototypes/proto-voxrep`,
//! comment above `ground_flat`): 1–3 stone strata, 4 dirt, 5 turf, 6 pebble, 7/8 grass,
//! 9 flower, 10 brick, 11 mortar, 12 concrete, 13 wood, 14 glass, 19 paving, 20 steel. Its ids 15
//! (roof tile), 16 (bark) and 17/18 (leaves) are not used by any fixture and are not defined.
//! [`PLASTER`] (21) is this crate's addition for the W-LIT scenes' plaster materials
//! (`crate::lit`); no generated fixture uses it.
//!
//! # Rules (and their source)
//!
//! Report 01 §4.1 describes the scenes behind its Table A; the rules below follow its
//! `terrain_grass` and `rubble` scenes (`scene_terrain`, `grass_blade`, `scene_rubble`) and its
//! masonry pattern (`scene_buildings`):
//!
//! | Rule | Here | Report 01 |
//! |---|---|---|
//! | top voxel of a grassy column | [`TURF`] | turf layer (5) |
//! | the top `dirt` voxels (turf included), `dirt` = 12–23 | [`DIRT`], 3 % [`PEBBLE`] per voxel | `dirt = 12 + 12 fbm` (12–23), 3 % pebble voxels (`scene_terrain`) |
//! | below the dirt | three strata, bands of 24 voxels, warp 0–19 voxels | `1 + ((y + warp) / 24) % 3`, `warp = 20 fbm` |
//! | grass blade | one of [`GRASS_A`] / [`GRASS_B`] per blade, 1 % [`FLOWER`] tip | 2 grass materials per blade, 1 % flowers |
//! | rubble | one material per 4³-voxel debris cell, weighted brick 2, mortar 1, concrete 3, wood 1, glass 1, steel 1, dirt 1 (of 10) | `mats = [10, 11, 12, 12, 12, 13, 14, 20, 4, 10]`, one per rubble piece |
//! | masonry wall | 9 × 3-voxel bricks, 1-voxel mortar joints, courses offset by 5 voxels | `y % 4 == 3 \|\| (x + z + (y / 4 & 1) * 5) % 10 == 9` → mortar |
//!
//! Fixture-specific additions (not in report 01): rock outcrops of W-TG are bare strata (no
//! dirt or turf); the rubble field's ground is bare dirt (no turf under rubble); W-CITY's streets,
//! curbs and sidewalks ([`ground_material`]'s [`Cover`] variants). Dirt depth and strata warp are
//! integer fBm fields (`crate::noise::fbm_q16`, cells 64 and 256 voxels, near 01's scales of 60
//! and 200).

use crate::noise::{below, chance, hash_u64};
use vx_voxel::MaterialId;

// STUB: provisional ids until the vx-material schema (M1 gate 5).

/// Stone stratum A (rock).
pub const STONE_A: MaterialId = 1;
/// Stone stratum B (rock).
pub const STONE_B: MaterialId = 2;
/// Stone stratum C (rock).
pub const STONE_C: MaterialId = 3;
/// Dirt (soil).
pub const DIRT: MaterialId = 4;
/// Turf: the top voxel of a grassy column.
pub const TURF: MaterialId = 5;
/// Pebble voxels in the dirt layer.
pub const PEBBLE: MaterialId = 6;
/// Grass blade, variant A.
pub const GRASS_A: MaterialId = 7;
/// Grass blade, variant B.
pub const GRASS_B: MaterialId = 8;
/// Flower at the tip of a grass blade.
pub const FLOWER: MaterialId = 9;
/// Brick (masonry walls, rubble).
pub const BRICK: MaterialId = 10;
/// Mortar (masonry joints, paving joints, rubble).
pub const MORTAR: MaterialId = 11;
/// Concrete (03's building, sidewalks, rubble).
pub const CONCRETE: MaterialId = 12;
/// Wood (rubble).
pub const WOOD: MaterialId = 13;
/// Glass (rubble shards; 03's windows are open, see the README).
pub const GLASS: MaterialId = 14;
/// Paving setts (W-CITY streets).
pub const PAVING: MaterialId = 19;
/// Steel (rubble: rebar).
pub const STEEL: MaterialId = 20;
/// Plaster (W-LIT scenes only, `crate::lit`).
pub const PLASTER: MaterialId = 21;

/// Every material id a fixture can produce, ascending.
pub const ALL: [MaterialId; 17] = [
    STONE_A, STONE_B, STONE_C, DIRT, TURF, PEBBLE, GRASS_A, GRASS_B, FLOWER, BRICK, MORTAR, CONCRETE, WOOD,
    GLASS, PAVING, STEEL, PLASTER,
];

/// The name of a provisional material id (`"?"` for an unknown id).
pub fn name(m: MaterialId) -> &'static str {
    match m {
        0 => "empty",
        STONE_A => "stone_a",
        STONE_B => "stone_b",
        STONE_C => "stone_c",
        DIRT => "dirt",
        TURF => "turf",
        PEBBLE => "pebble",
        GRASS_A => "grass_a",
        GRASS_B => "grass_b",
        FLOWER => "flower",
        BRICK => "brick",
        MORTAR => "mortar",
        CONCRETE => "concrete",
        WOOD => "wood",
        GLASS => "glass",
        PAVING => "paving",
        STEEL => "steel",
        PLASTER => "plaster",
        _ => "?",
    }
}

/// `rng64` streams of the material rules (`crate::noise::hash_u64`). Values are part of the
/// fixture definition.
pub(crate) mod stream {
    /// Pebbles in dirt, per voxel.
    pub const PEBBLE: u32 = 0x4D_0001;
    /// Grass blade variant and flower, per column.
    pub const BLADE: u32 = 0x4D_0002;
    /// Rubble material, per 4³ debris cell.
    pub const RUBBLE: u32 = 0x4D_0003;
    /// Dirt depth fBm (3 octaves: streams +0..+2).
    pub const DIRT_DEPTH: u32 = 0x4D_0010;
    /// Strata warp fBm (3 octaves: streams +0..+2).
    pub const WARP: u32 = 0x4D_0020;
}

/// Dirt layer thickness under the top voxel: 12–23 voxels (Q16 fBm, cell 64, 3 octaves).
pub fn dirt_depth(seed: u64, x: i64, z: i64) -> i32 {
    12 + ((12 * crate::noise::fbm_q16(seed, stream::DIRT_DEPTH, x, z, 6, 3)) >> 16) as i32
}

/// Strata warp: 0–19 voxels (Q16 fBm, cell 256, 3 octaves).
pub fn strata_warp(seed: u64, x: i64, z: i64) -> i32 {
    ((20 * crate::noise::fbm_q16(seed, stream::WARP, x, z, 8, 3)) >> 16) as i32
}

/// The stone stratum at height `y` of a column with `warp`: bands of 24 voxels cycling
/// A, B, C (report 01's `1 + ((y + warp) / 24) % 3`). `y + warp` must be non-negative.
#[inline]
pub fn stratum(y: i32, warp: i32) -> MaterialId {
    debug_assert!(y + warp >= 0);
    [STONE_A, STONE_B, STONE_C][(((y + warp) / 24) % 3) as usize]
}

/// The pebble rule: dirt voxel `(x, y, z)` is a pebble with probability 3/100.
#[inline]
pub fn is_pebble(seed: u64, x: i64, y: i64, z: i64) -> bool {
    chance(hash_u64(seed, stream::PEBBLE, x, y, z), 3, 100)
}

/// Grass blade materials of column `(x, z)`: the blade material (A or B, 1/2 each) and whether
/// its tip is a flower (1/100).
#[inline]
pub fn blade(seed: u64, x: i64, z: i64) -> (MaterialId, bool) {
    let r = hash_u64(seed, stream::BLADE, x, 0, z);
    (if r & 1 == 0 { GRASS_A } else { GRASS_B }, chance(r, 1, 100))
}

/// Report 01's rubble material list (`scene_rubble`'s `mats`), one entry drawn uniformly.
pub const RUBBLE_MIX: [MaterialId; 10] =
    [BRICK, MORTAR, CONCRETE, CONCRETE, CONCRETE, WOOD, GLASS, STEEL, DIRT, BRICK];

/// The material of the 4³-voxel debris cell `(cx, cy, cz)` (voxel coordinates `>> 2`).
#[inline]
pub fn rubble(seed: u64, cx: i64, cy: i64, cz: i64) -> MaterialId {
    RUBBLE_MIX[below(hash_u64(seed, stream::RUBBLE, cx, cy, cz), RUBBLE_MIX.len() as u32) as usize]
}

/// Report 01's masonry pattern in building-local coordinates: bricks 9 voxels long and 3 tall
/// with 1-voxel mortar joints (a 10 × 4 period), alternate courses offset by 5 voxels.
#[inline]
pub fn masonry(x: i32, y: i32, z: i32) -> MaterialId {
    debug_assert!(x >= 0 && y >= 0 && z >= 0);
    let along = x + z;
    let course = y / 4;
    if y % 4 == 3 || (along + (course & 1) * 5) % 10 == 9 { MORTAR } else { BRICK }
}

/// What covers the top of a ground column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cover {
    /// Turf on top, then dirt with pebbles, then strata (W-TG grass, W-CITY yards).
    Turf,
    /// Dirt with pebbles up to the top, then strata (W-TG's rubble field; the ground under a
    /// W-CITY building).
    Bare,
    /// Strata up to the top (W-TG rock outcrops).
    Rock,
    /// W-CITY street: 4 voxels of paving setts (9 × 9 voxels with 1-voxel mortar joints), then
    /// dirt and strata.
    Road,
    /// W-CITY curb: stone A for the top 14 voxels, then dirt and strata.
    Curb,
    /// W-CITY sidewalk: 4 voxels of concrete slabs (39 × 39 voxels with 1-voxel mortar joints),
    /// then dirt and strata.
    Sidewalk,
}

/// The material of ground voxel `(x, y, z)` with `y <= top` in a column whose topmost ground
/// voxel is `top`. The dirt layer spans `top - dirt + 1 ..= top` (`top` itself is turf for
/// [`Cover::Turf`]); strata lie below it.
#[allow(clippy::too_many_arguments)]
pub fn ground_material(
    seed: u64,
    x: i64,
    y: i32,
    z: i64,
    top: i32,
    dirt: i32,
    warp: i32,
    cover: Cover,
) -> MaterialId {
    debug_assert!(y <= top && y >= 0);
    let depth = top - y; // 0 at the top voxel
    match cover {
        Cover::Rock => return stratum(y, warp),
        Cover::Turf if depth == 0 => return TURF,
        Cover::Road if depth < 4 => {
            return if x.rem_euclid(10) == 0 || z.rem_euclid(10) == 0 { MORTAR } else { PAVING };
        }
        Cover::Curb if depth < 14 => return STONE_A,
        Cover::Sidewalk if depth < 4 => {
            return if x.rem_euclid(40) == 0 || z.rem_euclid(40) == 0 { MORTAR } else { CONCRETE };
        }
        _ => {}
    }
    if depth < dirt { if is_pebble(seed, x, y as i64, z) { PEBBLE } else { DIRT } } else { stratum(y, warp) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_distinct_ascending_and_named() {
        assert!(ALL.windows(2).all(|w| w[0] < w[1]));
        assert!(ALL.iter().all(|&m| m != 0 && name(m) != "?"));
        assert_eq!(name(15), "?");
    }

    #[test]
    fn strata_bands() {
        assert_eq!(stratum(0, 0), STONE_A);
        assert_eq!(stratum(23, 0), STONE_A);
        assert_eq!(stratum(24, 0), STONE_B);
        assert_eq!(stratum(48, 0), STONE_C);
        assert_eq!(stratum(72, 0), STONE_A);
        assert_eq!(stratum(4, 20), STONE_B);
    }

    #[test]
    fn dirt_depth_and_warp_ranges() {
        let (mut dmin, mut dmax, mut wmin, mut wmax) = (i32::MAX, i32::MIN, i32::MAX, i32::MIN);
        for x in (0..20_000).step_by(37) {
            for z in (0..20_000).step_by(401) {
                let d = dirt_depth(0, x, z);
                let w = strata_warp(0, x, z);
                dmin = dmin.min(d);
                dmax = dmax.max(d);
                wmin = wmin.min(w);
                wmax = wmax.max(w);
            }
        }
        assert!(dmin >= 12 && dmax <= 23 && dmax - dmin >= 6, "{dmin}..{dmax}");
        assert!(wmin >= 0 && wmax <= 19 && wmax - wmin >= 8, "{wmin}..{wmax}");
    }

    #[test]
    fn pebble_blade_and_rubble_frequencies() {
        let n = 300_000i64;
        let pebbles = (0..n).filter(|&i| is_pebble(0, i % 977, i / 977, 3)).count() as f64 / n as f64;
        assert!((pebbles - 0.03).abs() < 0.002, "{pebbles}");
        let (mut a, mut flowers) = (0usize, 0usize);
        for i in 0..n {
            let (m, f) = blade(0, i % 1000, i / 1000);
            assert!(m == GRASS_A || m == GRASS_B);
            a += (m == GRASS_A) as usize;
            flowers += f as usize;
        }
        assert!((a as f64 / n as f64 - 0.5).abs() < 0.005);
        assert!((flowers as f64 / n as f64 - 0.01).abs() < 0.001, "{flowers}");
        let mut counts = [0usize; 21];
        for i in 0..n {
            counts[rubble(0, i % 101, i / 101 % 103, i / 10_403) as usize] += 1;
        }
        for (m, w) in [
            (BRICK, 2.0),
            (MORTAR, 1.0),
            (CONCRETE, 3.0),
            (WOOD, 1.0),
            (GLASS, 1.0),
            (STEEL, 1.0),
            (DIRT, 1.0),
        ] {
            let f = counts[m as usize] as f64 / n as f64;
            assert!((f - w / 10.0).abs() < 0.004, "{m}: {f}");
        }
        assert_eq!(counts.iter().sum::<usize>(), n as usize);
    }

    #[test]
    fn masonry_pattern() {
        // Course 0: mortar every 10th voxel along x + z at 9, 19, ...; row 3 of each course.
        assert_eq!(masonry(0, 0, 0), BRICK);
        assert_eq!(masonry(9, 0, 0), MORTAR);
        assert_eq!(masonry(5, 3, 0), MORTAR);
        // Course 1 is offset by 5.
        assert_eq!(masonry(4, 4, 0), MORTAR);
        assert_eq!(masonry(9, 4, 0), BRICK);
        // Over one 10 x 4 period: 9 x 3 = 27 brick voxels of 40.
        let bricks =
            (0..10).flat_map(|x| (0..4).map(move |y| masonry(x, y, 0))).filter(|&m| m == BRICK).count();
        assert_eq!(bricks, 27);
    }

    #[test]
    fn ground_columns() {
        let (top, dirt, warp) = (100, 15, 3);
        let col = |cover| {
            (0..=top).map(|y| ground_material(0, 17, y, 23, top, dirt, warp, cover)).collect::<Vec<_>>()
        };
        let turf = col(Cover::Turf);
        assert_eq!(turf[100], TURF);
        assert!(turf[86..100].iter().all(|&m| m == DIRT || m == PEBBLE));
        assert_eq!(turf[85], stratum(85, warp));
        assert!(turf[..86].iter().enumerate().all(|(y, &m)| m == stratum(y as i32, warp)));
        let bare = col(Cover::Bare);
        assert!(bare[86..=100].iter().all(|&m| m == DIRT || m == PEBBLE));
        assert_eq!(bare[85], stratum(85, warp));
        let rock = col(Cover::Rock);
        assert!(rock.iter().enumerate().all(|(y, &m)| m == stratum(y as i32, warp)));
        let road = col(Cover::Road);
        assert!(road[97..=100].iter().all(|&m| m == PAVING)); // x = 17, z = 23: no joint
        assert_eq!(ground_material(0, 20, 100, 23, top, dirt, warp, Cover::Road), MORTAR);
        assert_eq!(ground_material(0, 17, 100, 40, top, dirt, warp, Cover::Sidewalk), MORTAR);
        assert_eq!(ground_material(0, 17, 100, 41, top, dirt, warp, Cover::Sidewalk), CONCRETE);
        let curb = col(Cover::Curb);
        assert!(curb[87..=100].iter().all(|&m| m == STONE_A));
        // depth 14 < dirt = 15 is dirt; depth 15 is strata.
        assert!(curb[86] == DIRT || curb[86] == PEBBLE);
        assert_eq!(curb[85], stratum(85, warp));
    }
}
