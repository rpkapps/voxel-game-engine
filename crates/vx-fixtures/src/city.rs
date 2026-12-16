//! W-CITY: an 8 × 8 grid of report 03's test building on flat terrain, 256 m × 256 m.
//!
//! The prototypes define no city; every parameter below is chosen here (provenance in the
//! README). Coordinates are voxels (2.5 cm).
//!
//! * **Extent:** 10,240 × 1,024 × 10,240 voxels (160 × 16 × 160 chunks): 256 m square, as
//!   SYNTHESIS §3.1 sizes W-CITY, and 25.6 m tall (as W-TG-L) so that the aerial view's eye lies
//!   inside the extent.
//! * **Grid:** 8 × 8 cells of 1,280 voxels (32 m = 20 chunks). Cell `(i, j)` holds one building
//!   whose 512 × 512-voxel foundation starts at `(1280 i + 384, 64, 1280 j + 384)`; every building
//!   is chunk-aligned, so its bricks hold nothing else and its 27,648 bricks and 12,487,008 voxels
//!   are exactly 03's.
//! * **Streets** run along every cell boundary (x or z a multiple of 1,280, including the extent
//!   edges, where they are half streets). With `u = x mod 1280` and `v = z mod 1280`, a column's
//!   distance to the nearest boundary is `d = min(u, 1279 - u, v, 1279 - v)` (symmetric about
//!   the cell centre), and:
//!   * `d < 160`: road, 8 m wide, top voxel y = 63, paving setts;
//!   * `160 <= d < 168`: curb, 20 cm of stone, top y = 69 (15 cm above the road);
//!   * `168 <= d < 240`: sidewalk, 1.8 m of concrete slabs, top y = 69;
//!   * `d >= 240` outside the building footprint: yard, turf with top y = 69 + n, where
//!     `n = 4 * fbm_q16(cell 128, 2 octaves) >> 16` is 0–3 voxels, with W-TG's grass rule (a blade
//!     on 1/4 of the columns, 2–10 voxels tall);
//!   * the building footprint: bare dirt with top y = 63, under the foundation slab.
//! * **Buildings:** report 03's building (`crate::building`), unrotated. A building has masonry
//!   walls (report 01's brick and mortar pattern) with probability 1/2, else concrete walls; slabs,
//!   columns and the foundation are concrete. Between two buildings lie 768 voxels (19.2 m): yard,
//!   sidewalk, an 8 m road, sidewalk, yard.
//! * Below the surface every column has report 01's dirt layer and strata
//!   (`crate::materials::ground_material`).

use crate::building;
use crate::generate::ColumnGen;
use crate::materials::{self, Cover, FLOWER};
use crate::noise::{below, chance, fbm_q16, hash_u64};
use vx_voxel::MaterialId;

/// Cells per axis.
pub const CELLS: i32 = 8;
/// Cell pitch in voxels (32 m).
pub const CELL: i32 = 1280;
/// Offset of a building's foundation inside its cell (x and z).
pub const BUILDING_OFFSET: i32 = 384;
/// World y of a building's local y = 0 (the bottom of its foundation slab).
pub const BUILDING_BASE_Y: i32 = 64;
/// Road half-width in voxels (the road is 320 voxels = 8 m wide).
pub const ROAD_HALF: i32 = 160;
/// Outer edge of the curb (8 voxels = 20 cm wide).
pub const CURB_END: i32 = 168;
/// Outer edge of the sidewalk.
pub const SIDEWALK_END: i32 = 240;
/// Topmost voxel of the road.
pub const ROAD_TOP: i32 = 63;
/// Topmost voxel of curbs and sidewalks (6 voxels = 15 cm above the road).
pub const SIDEWALK_TOP: i32 = 69;
/// Extent in voxels (x, y, z).
pub const EXTENT_VOXELS: [i32; 3] = [CELLS * CELL, 1024, CELLS * CELL];

/// `rng64` streams of the city (`crate::noise::hash_u64`).
mod stream {
    /// Building wall style, per cell.
    pub const BUILDING: u32 = 0xC1_0001;
    /// Yard grass blade presence and height, per column.
    pub const YARD_BLADE: u32 = 0xC1_0002;
    /// Yard height fBm (2 octaves: +0, +1).
    pub const YARD_HEIGHT: u32 = 0xC1_0010;
}

/// What a city column is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone {
    /// Road.
    Road,
    /// Curb.
    Curb,
    /// Sidewalk.
    Sidewalk,
    /// Yard (turf and grass).
    Yard,
    /// Under a building; local `(x, z)` in the building and its wall style.
    Building {
        /// Building-local x.
        lx: i32,
        /// Building-local z.
        lz: i32,
        /// Masonry walls (else concrete).
        masonry: bool,
    },
}

/// The W-CITY generator.
#[derive(Clone, Copy, Debug)]
pub struct CityGen {
    /// Seed.
    pub seed: u64,
}

/// Per-column data of [`CityGen`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CityCol {
    /// The zone.
    pub zone: Zone,
    /// Topmost ground voxel.
    pub top: i32,
    /// Blade top (`top` if none).
    pub g: i32,
    /// Dirt depth.
    pub dirt: i32,
    /// Strata warp.
    pub warp: i32,
    /// Blade material.
    pub blade: MaterialId,
    /// Flower at the blade tip.
    pub flower: bool,
}

impl CityGen {
    /// Whether building `(i, j)` has masonry walls.
    pub fn masonry(&self, i: i32, j: i32) -> bool {
        chance(hash_u64(self.seed, stream::BUILDING, i as i64, 0, j as i64), 1, 2)
    }

    /// The zone of column `(x, z)` (inside the extent).
    pub fn zone(&self, x: i32, z: i32) -> Zone {
        let (u, v) = (x.rem_euclid(CELL), z.rem_euclid(CELL));
        let footprint = |w: i32| (BUILDING_OFFSET..BUILDING_OFFSET + building::SIZE[0]).contains(&w);
        if footprint(u) && footprint(v) {
            return Zone::Building {
                lx: u - BUILDING_OFFSET,
                lz: v - BUILDING_OFFSET,
                masonry: self.masonry(x.div_euclid(CELL), z.div_euclid(CELL)),
            };
        }
        let d = u.min(CELL - 1 - u).min(v).min(CELL - 1 - v);
        if d < ROAD_HALF {
            Zone::Road
        } else if d < CURB_END {
            Zone::Curb
        } else if d < SIDEWALK_END {
            Zone::Sidewalk
        } else {
            Zone::Yard
        }
    }

    /// The walking surface of column `(x, z)`: one above its topmost ground voxel (blades and
    /// buildings excluded). Eye heights of the W-CITY views are measured from it.
    pub fn surface(&self, x: i32, z: i32) -> i32 {
        self.column(x, z).top + 1
    }
}

impl ColumnGen for CityGen {
    type Col = CityCol;

    fn column(&self, x: i32, z: i32) -> CityCol {
        let (xi, zi) = (x as i64, z as i64);
        let zone = self.zone(x, z);
        let top = match zone {
            Zone::Road | Zone::Building { .. } => ROAD_TOP,
            Zone::Curb | Zone::Sidewalk => SIDEWALK_TOP,
            Zone::Yard => {
                SIDEWALK_TOP + ((4 * fbm_q16(self.seed, stream::YARD_HEIGHT, xi, zi, 7, 2)) >> 16) as i32
            }
        };
        let (mut g, mut blade, mut flower) = (top, 0, false);
        if zone == Zone::Yard {
            let r = hash_u64(self.seed, stream::YARD_BLADE, xi, 0, zi);
            if chance(r, 1, 4) {
                g = top + 2 + below(r.rotate_left(32), 9) as i32;
                (blade, flower) = materials::blade(self.seed, xi, zi);
            }
        }
        CityCol {
            zone,
            top,
            g,
            dirt: materials::dirt_depth(self.seed, xi, zi),
            warp: materials::strata_warp(self.seed, xi, zi),
            blade,
            flower,
        }
    }

    fn top(&self, c: &CityCol) -> i32 {
        match c.zone {
            Zone::Building { .. } => BUILDING_BASE_Y + building::SIZE[1] - 1,
            _ => c.g,
        }
    }

    fn voxel(&self, c: &CityCol, x: i32, y: i32, z: i32) -> MaterialId {
        if let Zone::Building { lx, lz, masonry } = c.zone
            && y >= BUILDING_BASE_Y
        {
            return building::material(lx, y - BUILDING_BASE_Y, lz, masonry);
        }
        if y <= c.top {
            let cover = match c.zone {
                Zone::Road => Cover::Road,
                Zone::Curb => Cover::Curb,
                Zone::Sidewalk => Cover::Sidewalk,
                Zone::Yard => Cover::Turf,
                Zone::Building { .. } => Cover::Bare,
            };
            materials::ground_material(self.seed, x as i64, y, z as i64, c.top, c.dirt, c.warp, cover)
        } else if y <= c.g {
            if y == c.g && c.flower { FLOWER } else { c.blade }
        } else {
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zones_along_a_line() {
        let g = CityGen { seed: 0 };
        // Along x at z = 640 (cell centre row): road, curb, sidewalk, yard, building, ...
        let z = 640;
        assert_eq!(g.zone(0, z), Zone::Road);
        assert_eq!(g.zone(159, z), Zone::Road);
        assert_eq!(g.zone(160, z), Zone::Curb);
        assert_eq!(g.zone(167, z), Zone::Curb);
        assert_eq!(g.zone(168, z), Zone::Sidewalk);
        assert_eq!(g.zone(239, z), Zone::Sidewalk);
        assert_eq!(g.zone(240, z), Zone::Yard);
        assert_eq!(g.zone(383, z), Zone::Yard);
        assert!(matches!(g.zone(384, z), Zone::Building { lx: 0, lz: 256, .. }));
        assert!(matches!(g.zone(895, z), Zone::Building { lx: 511, .. }));
        assert_eq!(g.zone(896, z), Zone::Yard);
        assert_eq!(g.zone(1039, z), Zone::Yard);
        assert_eq!(g.zone(1040, z), Zone::Sidewalk);
        assert_eq!(g.zone(1111, z), Zone::Sidewalk);
        assert_eq!(g.zone(1112, z), Zone::Curb);
        assert_eq!(g.zone(1119, z), Zone::Curb);
        assert_eq!(g.zone(1120, z), Zone::Road);
        // Symmetric widths: 320 road, 8 + 8 curb, 72 + 72 sidewalk voxels across a boundary.
        let count = |zone: Zone| (0..CELL).filter(|&x| g.zone(x, z) == zone).count();
        assert_eq!(
            (count(Zone::Road), count(Zone::Curb), count(Zone::Sidewalk), count(Zone::Yard)),
            (320, 16, 144, 288)
        );
        assert_eq!(g.zone(1280 + 100, z), Zone::Road);
        assert_eq!(g.zone(10_239, z), Zone::Road);
        // A road crossing runs through every cell boundary in z too.
        assert_eq!(g.zone(640, 1280), Zone::Road);
        // Corner of a block: the nearer boundary decides.
        assert_eq!(g.zone(200, 200), Zone::Sidewalk);
        assert_eq!(g.zone(300, 100), Zone::Road);
    }

    #[test]
    fn surfaces_and_blades() {
        let g = CityGen { seed: 0 };
        assert_eq!(g.surface(50, 640), ROAD_TOP + 1);
        assert_eq!(g.surface(200, 640), SIDEWALK_TOP + 1);
        assert_eq!(g.surface(500, 640), ROAD_TOP + 1, "under a building");
        let (mut blades, mut yard, mut heights) = (0, 0, std::collections::BTreeSet::new());
        for z in 240..384 {
            for x in 240..1040 {
                let c = g.column(x, z);
                if c.zone != Zone::Yard {
                    continue;
                }
                yard += 1;
                heights.insert(c.top);
                assert!((SIDEWALK_TOP..=SIDEWALK_TOP + 3).contains(&c.top));
                if c.g > c.top {
                    blades += 1;
                    assert!((2..=10).contains(&(c.g - c.top)));
                    assert_eq!(g.voxel(&c, x, c.top + 1, z), c.blade);
                }
                assert_eq!(g.voxel(&c, x, c.top, z), materials::TURF);
                assert_eq!(g.voxel(&c, x, c.g + 1, z), 0);
            }
        }
        let f = blades as f64 / yard as f64;
        assert!((f - 0.25).abs() < 0.01, "{f}");
        assert!(heights.len() >= 3, "{heights:?}");
    }

    #[test]
    fn building_voxels_come_from_03s_building() {
        let g = CityGen { seed: 0 };
        let (i, j) = (2, 5);
        let (bx, bz) = (CELL * i + BUILDING_OFFSET, CELL * j + BUILDING_OFFSET);
        let masonry = g.masonry(i, j);
        for (lx, ly, lz) in
            [(0, 0, 0), (35, 20, 100), (35, 48, 80), (160, 50, 160), (256, 50, 250), (100, 401, 100)]
        {
            let c = g.column(bx + lx, bz + lz);
            assert_eq!(
                g.voxel(&c, bx + lx, BUILDING_BASE_Y + ly, bz + lz),
                building::material(lx, ly, lz, masonry)
            );
        }
        // Ground under the foundation is bare dirt up to y = 63.
        let c = g.column(bx + 10, bz + 10);
        let m = g.voxel(&c, bx + 10, 63, bz + 10);
        assert!(m == materials::DIRT || m == materials::PEBBLE);
        // Both wall styles occur on the grid.
        let styles: std::collections::BTreeSet<bool> =
            (0..8).flat_map(|i| (0..8).map(move |j| (i, j))).map(|(i, j)| g.masonry(i, j)).collect();
        assert_eq!(styles.len(), 2);
    }
}
