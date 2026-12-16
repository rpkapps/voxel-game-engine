//! W-TG, W-RUB-M1 and W-TG-L: the terrain, grass and scattered-rubble world of SYNTHESIS §2.1.
//!
//! # Source and choice
//!
//! The shape (which voxels are non-empty) is a bit-identical port of `build_grid(pile)` in
//! `docs/research/prototypes/proto-synthesis/aadf_vs_masks/src/main.rs`, the world SYNTHESIS
//! §2.1 measured (`build_grid(false)` is its W0 = W-TG, `build_grid(true)` its W1 = W-RUB-M1).
//! `build()` in `proto-rendering/trace_bench/src/main.rs` generates the same W0: its column,
//! rubble-field and debris code is identical to `build_grid(false)` line for line (only comments
//! and line breaks differ); the two differ only in that `build_grid` can add the pile, and in
//! their camera views (`crate::views`). The port follows `build_grid`.
//!
//! Per column `(x, z)` (all f32 arithmetic in the prototype's order, `crate::noise`):
//!
//! ```text
//! y  = 160 + 200 fbm(x/2048, z/2048, 1, 4) + 14 fbm(x/24, z/24, 2, 3) + (rnd(x, z, 3) - 0.5) 2
//! r  = vnoise2(x/300, z/300, 9);  if r > 0.72 { y += (r - 0.72) 900 }        // rock outcrops
//! h  = clamp(y, 1, WY - 20) as u16                                           // terrain top
//! g  = rnd(x, z, 5) < 0.25 ? h + 2 + hash(x 7919 + z) % 9 : h                // grass blade top
//! rubble field x, z in 1024..2224:
//!     rt = min(h + max(60 + 120 fbm(x/160, z/160, 21, 3) + 40 fbm(x/20, z/20, 22, 2), 0), WY - 2)
//!     g  = h                                                                 // no grass
//! pile (W-RUB-M1 only), d = |(x, z) - (2900, 2900)| / 400 < 1:
//!     rt = max(rt, min(h + 120 (1 - d) (0.75 + 0.5 vnoise2(x/30, z/30, 77)), WY - 2))
//! voxel (x, y, z) is non-empty iff y <= h || y <= g || (y <= rt && debris(x, y, z))
//! debris = hash((x>>2) 0x9E37 ^ (y>>2) 0x85EB_CA6B ^ (z>>2) 0xC2B2_AE35) % 100 < 45
//! ```
//!
//! `WY` is the extent height: 512 for W-TG and W-RUB-M1, 1024 for W-TG-L (the literal reading
//! of "the same generator at 16384 × 1024 × 16384"; the prototype's clamps are relative to `WY`).
//! The pile site, radius 400 voxels (10 m) and height 120 voxels (3 m) are the prototype's
//! `SITE`, `PILE_R` and `PILE_H`.
//!
//! Materials (the prototypes have none) follow `crate::materials`: a rock outcrop column
//! (`r > 0.72`) is bare strata; a rubble-field column has bare dirt on top; every other column
//! has turf; blades are grass with 1 % flower tips; rubble voxels take the material of their 4³
//! debris cell.

use crate::generate::ColumnGen;
use crate::materials::{self, Cover, FLOWER};
use crate::noise::{fbm, proto_hash, rnd, seed_key, vnoise2};
use vx_voxel::MaterialId;

/// The rubble field (prototype `in_rubble`): x and z in `1024..2224`.
pub const RUBBLE_FIELD: [i32; 2] = [1024, 2224];
/// The pile centre (prototype `SITE`), x and z.
pub const PILE_SITE: [i32; 2] = [2900, 2900];
/// The pile radius in voxels (prototype `PILE_R`, 10 m).
pub const PILE_R: f32 = 400.0;
/// The pile height in voxels (prototype `PILE_H`, 3 m).
pub const PILE_H: f32 = 120.0;

/// The W-TG generator family.
#[derive(Clone, Copy, Debug)]
pub struct TgGen {
    /// Extent height in voxels (`WY`).
    pub wy: i32,
    /// Add the W-RUB-M1 pile.
    pub pile: bool,
    /// Seed (0 = the prototype's world).
    pub seed: u64,
}

/// Per-column data of [`TgGen`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TgCol {
    /// Terrain top (prototype `h`).
    pub h: i32,
    /// Grass blade top (prototype `g`; `h` if no blade).
    pub g: i32,
    /// Rubble top (prototype `rt`; 0 outside the rubble field and the pile).
    pub rt: i32,
    /// Ground cover (turf, bare or rock).
    pub cover: u8,
    /// Dirt depth.
    pub dirt: i32,
    /// Strata warp.
    pub warp: i32,
    /// Blade material.
    pub blade: MaterialId,
    /// Flower at the blade tip.
    pub flower: bool,
}

const COVER_TURF: u8 = 0;
const COVER_BARE: u8 = 1;
const COVER_ROCK: u8 = 2;

impl TgGen {
    /// The prototype's per-column values `(h, g, rt, outcrop, rubble field)`.
    pub fn proto_column(&self, x: i32, z: i32) -> (i32, i32, i32, bool, bool) {
        debug_assert!(x >= 0 && z >= 0, "fixture columns are non-negative");
        let k = seed_key(self.seed);
        let (xi, zi) = (x as i64, z as i64);
        let (fx, fz) = (x as f32, z as f32);
        let mut y = 160.0
            + 200.0 * fbm(fx / 2048.0, fz / 2048.0, 1, 4, k)
            + 14.0 * fbm(fx / 24.0, fz / 24.0, 2, 3, k)
            + (rnd(xi, zi, 3, k) - 0.5) * 2.0;
        let r = vnoise2(fx / 300.0, fz / 300.0, 9, k);
        let outcrop = r > 0.72;
        if outcrop {
            y += (r - 0.72) * 900.0;
        }
        let h = y.clamp(1.0, (self.wy - 20) as f32) as u16 as i32;
        let mut g = if rnd(xi, zi, 5, k) < 0.25 {
            h + 2 + (proto_hash((x as u64 * 7919 + z as u64) ^ k) % 9) as i32
        } else {
            h
        };
        let mut rt = 0i32;
        let field = (RUBBLE_FIELD[0]..RUBBLE_FIELD[1]).contains(&x)
            && (RUBBLE_FIELD[0]..RUBBLE_FIELD[1]).contains(&z);
        if field {
            let pile = (60.0
                + 120.0 * fbm(fx / 160.0, fz / 160.0, 21, 3, k)
                + 40.0 * fbm(fx / 20.0, fz / 20.0, 22, 2, k))
            .max(0.0);
            rt = (h as f32 + pile).min((self.wy - 2) as f32) as u16 as i32;
            g = h;
        }
        if self.pile {
            let (dx, dz) = (fx - PILE_SITE[0] as f32, fz - PILE_SITE[1] as f32);
            // The prototype's `powi(2)` is `dx * dx` exactly (LLVM expands powi(x, 2) to one
            // multiplication; compiler-builtins' `__powisf2` computes the same product).
            let d = (dx * dx + dz * dz).sqrt() / PILE_R;
            if d < 1.0 {
                let top = h as f32 + PILE_H * (1.0 - d) * (0.75 + 0.5 * vnoise2(fx / 30.0, fz / 30.0, 77, k));
                rt = rt.max(top.min((self.wy - 2) as f32) as u16 as i32);
            }
        }
        (h, g, rt, outcrop, field)
    }

    /// The prototype's debris test for voxel `(x, y, z)` (4³-voxel cells, 45 %).
    #[inline]
    pub fn debris(&self, x: i32, y: i32, z: i32) -> bool {
        let k = seed_key(self.seed);
        proto_hash(
            ((x >> 2) as u64).wrapping_mul(0x9E37)
                ^ ((y >> 2) as u64).wrapping_mul(0x85EB_CA6B)
                ^ ((z >> 2) as u64).wrapping_mul(0xC2B2_AE35)
                ^ k,
        ) % 100
            < 45
    }

    /// `true` iff voxel `(x, y, z)` is non-empty (the prototype's rule).
    pub fn occupied(&self, col: &TgCol, x: i32, y: i32, z: i32) -> bool {
        y <= col.h || y <= col.g || (y <= col.rt && self.debris(x, y, z))
    }

    /// The prototype's `ground_at`: the topmost non-empty voxel of column `(x, z)` below `wy`
    /// (blades and debris count), or 0.
    pub fn ground_at(&self, x: i32, z: i32) -> i32 {
        let c = self.column(x, z);
        for y in (0..self.wy).rev() {
            if self.occupied(&c, x, y, z) {
                return y;
            }
        }
        0
    }
}

impl ColumnGen for TgGen {
    type Col = TgCol;

    fn column(&self, x: i32, z: i32) -> TgCol {
        let (h, g, rt, outcrop, field) = self.proto_column(x, z);
        let cover = if outcrop {
            COVER_ROCK
        } else if field {
            COVER_BARE
        } else {
            COVER_TURF
        };
        let (xi, zi) = (x as i64, z as i64);
        let (blade, flower) = if g > h { materials::blade(self.seed, xi, zi) } else { (0, false) };
        TgCol {
            h,
            g,
            rt,
            cover,
            dirt: materials::dirt_depth(self.seed, xi, zi),
            warp: materials::strata_warp(self.seed, xi, zi),
            blade,
            flower,
        }
    }

    fn top(&self, c: &TgCol) -> i32 {
        c.h.max(c.g).max(c.rt)
    }

    fn voxel(&self, c: &TgCol, x: i32, y: i32, z: i32) -> MaterialId {
        if y <= c.h {
            let cover = match c.cover {
                COVER_TURF => Cover::Turf,
                COVER_BARE => Cover::Bare,
                _ => Cover::Rock,
            };
            materials::ground_material(self.seed, x as i64, y, z as i64, c.h, c.dirt, c.warp, cover)
        } else if y <= c.g {
            if y == c.g && c.flower { FLOWER } else { c.blade }
        } else if y <= c.rt && self.debris(x, y, z) {
            materials::rubble(self.seed, (x >> 2) as i64, (y >> 2) as i64, (z >> 2) as i64)
        } else {
            0
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// The prototype's `build_grid(pile)` column and occupancy code, copied verbatim except that
    /// the loops run over a region instead of the whole 4096² world and that `WY` is a
    /// parameter. The reference for the port.
    pub(crate) struct ProtoRegion {
        pub x0: usize,
        pub z0: usize,
        pub nx: usize,
        pub nz: usize,
        h: Vec<u16>,
        g: Vec<u16>,
        rt: Vec<u16>,
    }

    pub(crate) mod p {
        pub fn hash(mut x: u64) -> u64 {
            x = x.wrapping_add(0x9E3779B97F4A7C15);
            x = (x ^ (x >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
            x = (x ^ (x >> 27)).wrapping_mul(0x94D049BB133111EB);
            x ^ (x >> 31)
        }
        pub fn rnd(x: i64, z: i64, s: u64) -> f32 {
            (hash(
                (x as u64).wrapping_mul(73856093)
                    ^ (z as u64).wrapping_mul(83492791)
                    ^ s.wrapping_mul(0x51ED27),
            ) >> 40) as f32
                / (1u64 << 24) as f32
        }
        pub fn vnoise2(x: f32, z: f32, s: u64) -> f32 {
            let (xi, zi) = (x.floor() as i64, z.floor() as i64);
            let (fx, fz) = (x - x.floor(), z - z.floor());
            let (ux, uz) = (fx * fx * (3.0 - 2.0 * fx), fz * fz * (3.0 - 2.0 * fz));
            let (a, b, c, d) =
                (rnd(xi, zi, s), rnd(xi + 1, zi, s), rnd(xi, zi + 1, s), rnd(xi + 1, zi + 1, s));
            let ab = a + (b - a) * ux;
            ab + ((c + (d - c) * ux) - ab) * uz
        }
        pub fn fbm(x: f32, z: f32, s: u64, oct: u32) -> f32 {
            let (mut a, mut f, mut v) = (0.5, 1.0, 0.0);
            for o in 0..oct {
                v += a * (vnoise2(x * f, z * f, s + o as u64) - 0.5);
                a *= 0.5;
                f *= 2.0;
            }
            v
        }
    }

    impl ProtoRegion {
        #[allow(clippy::needless_range_loop)]
        pub(crate) fn new(x0: usize, z0: usize, nx: usize, nz: usize, wy: usize, pile: bool) -> ProtoRegion {
            use p::*;
            const SITE: [usize; 2] = [2900, 2900];
            const PILE_R: f32 = 400.0;
            const PILE_H: f32 = 120.0;
            let mut h = vec![0u16; nx * nz];
            let mut g = vec![0u16; nx * nz];
            for z in z0..z0 + nz {
                for x in x0..x0 + nx {
                    let i = (z - z0) * nx + (x - x0);
                    let (fx, fz) = (x as f32, z as f32);
                    let mut y = 160.0
                        + 200.0 * fbm(fx / 2048.0, fz / 2048.0, 1, 4)
                        + 14.0 * fbm(fx / 24.0, fz / 24.0, 2, 3)
                        + (rnd(x as i64, z as i64, 3) - 0.5) * 2.0;
                    let r = vnoise2(fx / 300.0, fz / 300.0, 9);
                    if r > 0.72 {
                        y += (r - 0.72) * 900.0;
                    }
                    let hi = y.clamp(1.0, (wy - 20) as f32) as u16;
                    h[i] = hi;
                    g[i] = if rnd(x as i64, z as i64, 5) < 0.25 {
                        hi + 2 + (hash((x * 7919 + z) as u64) % 9) as u16
                    } else {
                        hi
                    };
                }
            }
            let in_rubble = |x: usize, z: usize| (1024..2224).contains(&x) && (1024..2224).contains(&z);
            let mut rt = vec![0u16; nx * nz];
            for z in z0..z0 + nz {
                for x in x0..x0 + nx {
                    let i = (z - z0) * nx + (x - x0);
                    if in_rubble(x, z) {
                        let (fx, fz) = (x as f32, z as f32);
                        let pile = (60.0
                            + 120.0 * fbm(fx / 160.0, fz / 160.0, 21, 3)
                            + 40.0 * fbm(fx / 20.0, fz / 20.0, 22, 2))
                        .max(0.0);
                        rt[i] = (h[i] as f32 + pile).min((wy - 2) as f32) as u16;
                        g[i] = h[i];
                    }
                    if pile {
                        let d = (((x as f32 - SITE[0] as f32).powi(2) + (z as f32 - SITE[1] as f32).powi(2))
                            .sqrt())
                            / PILE_R;
                        if d < 1.0 {
                            let top = h[i] as f32
                                + PILE_H
                                    * (1.0 - d)
                                    * (0.75 + 0.5 * vnoise2(x as f32 / 30.0, z as f32 / 30.0, 77));
                            rt[i] = rt[i].max(top.min((wy - 2) as f32) as u16);
                        }
                    }
                }
            }
            ProtoRegion { x0, z0, nx, nz, h, g, rt }
        }

        /// The prototype's occupancy of voxel `(x, y, z)` in the region.
        pub(crate) fn occupied(&self, x: usize, y: usize, z: usize) -> bool {
            let debris = |x: usize, y: usize, z: usize| -> bool {
                p::hash(
                    ((x >> 2) as u64).wrapping_mul(0x9E37)
                        ^ ((y >> 2) as u64).wrapping_mul(0x85EB_CA6B)
                        ^ ((z >> 2) as u64).wrapping_mul(0xC2B2_AE35),
                ) % 100
                    < 45
            };
            let i = (z - self.z0) * self.nx + (x - self.x0);
            let wy = y as u16;
            wy <= self.h[i] || wy <= self.g[i] || (wy <= self.rt[i] && debris(x, y, z))
        }

        /// `(h, g, rt)` of a column of the region.
        pub(crate) fn column(&self, x: usize, z: usize) -> (i32, i32, i32) {
            assert!((self.x0..self.x0 + self.nx).contains(&x) && (self.z0..self.z0 + self.nz).contains(&z));
            let i = (z - self.z0) * self.nx + (x - self.x0);
            (self.h[i] as i32, self.g[i] as i32, self.rt[i] as i32)
        }
    }

    /// 64 x 64-column regions: the rubble field's corner and east edge, the pile's north edge and
    /// centre, grass far from both, the far corner, the strongest rock outcrop of a 16-column
    /// scan (r = 0.9996 at (1200, 896)) and another outcrop group (r up to 0.93 near (2736, 3856)).
    pub(crate) const REGIONS: [[usize; 2]; 8] = [
        [1000, 1000],
        [2180, 1500],
        [2850, 2480],
        [2870, 2870],
        [600, 3600],
        [4032, 4032],
        [1168, 864],
        [2688, 3840],
    ];

    #[test]
    fn columns_equal_the_prototype() {
        for pile in [false, true] {
            for wy in [512usize, 1024] {
                let tg = TgGen { wy: wy as i32, pile, seed: 0 };
                for [x0, z0] in REGIONS {
                    let r = ProtoRegion::new(x0, z0, 64, 64, wy, pile);
                    for z in z0..z0 + 64 {
                        for x in x0..x0 + 64 {
                            let c = tg.column(x as i32, z as i32);
                            assert_eq!((c.h, c.g, c.rt), r.column(x, z), "pile {pile} wy {wy} ({x}, {z})");
                        }
                    }
                }
            }
        }
    }

    /// Every column of the 4096 x 4096 W-TG area, with and without the pile, against the verbatim
    /// copy (the voxel rule on top of the columns is `occupied`, compared voxel by voxel in
    /// `voxels_equal_the_prototype_occupancy`).
    ///
    /// `cargo test --release -p vx-fixtures --lib -- --ignored --exact tg::tests::all_columns_equal_the_prototype`
    #[test]
    #[ignore = "16.7 M columns twice (16 s in release, longer in debug); run with --release --ignored"]
    fn all_columns_equal_the_prototype() {
        for pile in [false, true] {
            let tg = TgGen { wy: 512, pile, seed: 0 };
            let r = ProtoRegion::new(0, 0, 4096, 4096, 512, pile);
            let (mut h_clamped, mut rt_clamped, mut h_max, mut top_max) = (0u64, 0u64, 0, 0);
            for z in 0..4096 {
                for x in 0..4096 {
                    let (h, g, rt, _, _) = tg.proto_column(x as i32, z as i32);
                    assert_eq!((h, g, rt), r.column(x, z), "pile {pile} ({x}, {z})");
                    h_clamped += (h == 512 - 20) as u64;
                    rt_clamped += (rt == 512 - 2) as u64;
                    h_max = h_max.max(h);
                    top_max = top_max.max(h.max(g).max(rt));
                }
            }
            // Whether W-TG's height clamps bind decides whether W-TG-L (WY = 1024) holds W-TG.
            println!(
                "pile {pile}: h max {h_max}, top max {top_max}, h clamped {h_clamped}, rt clamped {rt_clamped}"
            );
        }
    }

    #[test]
    fn regions_reach_every_column_kind() {
        let tg = TgGen { wy: 512, pile: true, seed: 0 };
        let (mut outcrop, mut field, mut pile, mut blade) = (0, 0, 0, 0);
        for [x0, z0] in REGIONS {
            for z in z0..z0 + 64 {
                for x in x0..x0 + 64 {
                    let (h, g, rt, o, f) = tg.proto_column(x as i32, z as i32);
                    outcrop += o as u32;
                    field += f as u32;
                    pile += (!f && rt > 0) as u32;
                    blade += (g > h) as u32;
                }
            }
        }
        assert!(outcrop > 0 && field > 0 && pile > 0 && blade > 0, "{outcrop} {field} {pile} {blade}");
    }

    #[test]
    fn voxels_equal_the_prototype_occupancy() {
        // Every voxel of two 64 x 512 x 64 columns of chunks: the rubble-field edge and the pile.
        for (pile, [x0, z0]) in [(false, REGIONS[1]), (true, REGIONS[2])] {
            let tg = TgGen { wy: 512, pile, seed: 0 };
            let r = ProtoRegion::new(x0, z0, 64, 64, 512, pile);
            for z in z0..z0 + 64 {
                for x in x0..x0 + 64 {
                    let c = tg.column(x as i32, z as i32);
                    for y in 0..512 {
                        let m = tg.voxel(&c, x as i32, y, z as i32);
                        assert_eq!(m != 0, r.occupied(x, y as usize, z), "({x}, {y}, {z})");
                        assert_eq!(m != 0, tg.occupied(&c, x as i32, y, z as i32));
                    }
                }
            }
        }
    }

    #[test]
    fn column_materials() {
        let tg = TgGen { wy: 512, pile: true, seed: 0 };
        let (mut turf_tops, mut bare_tops, mut rock_tops, mut flowers, mut rubble) = (0, 0, 0, 0, 0);
        for [x0, z0] in REGIONS {
            for z in z0 as i32..z0 as i32 + 64 {
                for x in x0 as i32..x0 as i32 + 64 {
                    let c = tg.column(x, z);
                    let top = tg.voxel(&c, x, c.h, z);
                    match c.cover {
                        COVER_TURF => {
                            assert_eq!(top, materials::TURF);
                            turf_tops += 1;
                        }
                        COVER_BARE => {
                            assert!(top == materials::DIRT || top == materials::PEBBLE);
                            bare_tops += 1;
                        }
                        _ => {
                            assert_eq!(top, materials::stratum(c.h, c.warp));
                            rock_tops += 1;
                        }
                    }
                    if c.g > c.h {
                        assert!(c.blade == materials::GRASS_A || c.blade == materials::GRASS_B);
                        assert_eq!(tg.voxel(&c, x, c.h + 1, z), c.blade);
                        flowers += (tg.voxel(&c, x, c.g, z) == FLOWER) as u32;
                    }
                    for y in c.h.max(c.g) + 1..=c.rt {
                        let m = tg.voxel(&c, x, y, z);
                        if m != 0 {
                            assert!(materials::RUBBLE_MIX.contains(&m));
                            assert_eq!(
                                m,
                                materials::rubble(0, (x >> 2) as i64, (y >> 2) as i64, (z >> 2) as i64)
                            );
                            rubble += 1;
                        }
                    }
                    assert_eq!(tg.voxel(&c, x, tg.top(&c) + 1, z), 0);
                }
            }
        }
        assert!(turf_tops > 0 && bare_tops > 0 && rock_tops > 0 && flowers > 0 && rubble > 0);
    }
}
