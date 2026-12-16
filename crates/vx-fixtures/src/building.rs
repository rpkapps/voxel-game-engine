//! Report 03's test building, as a point function in building-local voxel coordinates.
//!
//! Source: `docs/research/03-physics-destruction.md` §4.1 ("a three-storey concrete building:
//! 11.2 m × 11.2 m footprint, 10 m tall, on a 0.2 m foundation slab; 20 cm exterior walls with
//! 1.2 m windows, 20 cm slabs, 40 cm columns on a 3.2 m grid, and a 15 cm interior wall with a
//! door; 12,487,008 voxels in 27,648 bricks [MEASURED]") and its generator `build_scene` in
//! `docs/research/prototypes/proto-physics/src/main.rs` (a sequence of `fill_box` calls on a
//! 512 × 408 × 512-voxel grid). [`part`] evaluates that sequence for one voxel, in the same
//! order, so later carves and fills win exactly as in the prototype; the unit tests compare it
//! voxel by voxel against a literal port of the `fill_box` sequence and check 03's counts.
//!
//! Geometry (local voxels, 2.5 cm each; x and z in `0..512`, y in `0..408`):
//!
//! * foundation slab: `y < 8`, the whole 512 × 512 footprint (12.8 m × 12.8 m × 0.2 m);
//! * building box: x, z in `32..480` (11.2 m); floor slabs at y `136..144`, `264..272` and
//!   `392..400` over the box (the roof is the third);
//! * storeys: y `8..136`, `144..264`, `272..392`;
//! * exterior walls 8 voxels thick (x or z in `32..40` or `472..480`), with windows 48 × 48
//!   voxels (1.2 m) at offsets 72, 168, 264 and 360 along every wall, from 36 to 84 voxels above
//!   the storey floor (0.9 m sill);
//! * 4 columns of 16 × 16 voxels (40 cm) centred at x, z in {160, 288} (the prototype's loop
//!   bound `cx < x1 - 64` stops before 416);
//! * an interior wall at x `254..260` (15 cm) across the box, with a door at z `240..276`,
//!   84 voxels (2.1 m) high.
//!
//! The windows are open (empty), as in 03: glass panes would add voxels and break the measured
//! count, so the building has no glass.

use crate::materials::{CONCRETE, masonry};
use vx_voxel::MaterialId;

/// Building box size in voxels (x, y, z): the prototype's `NX, NY, NZ`.
pub const SIZE: [i32; 3] = [512, 408, 512];
/// Non-empty voxels of one building, report 03 [MEASURED].
pub const VOXELS: u64 = 12_487_008;
/// Non-empty 8³ bricks of one building (brick-aligned), report 03 [MEASURED].
pub const BRICKS: u64 = 27_648;

/// Lower edge of the walled box (x and z).
const B0: i32 = 32;
/// Upper edge (exclusive) of the walled box (x and z).
const B1: i32 = 480;
/// Window offsets along every wall (the prototype's `s = x0 + 40; while s + 48 < x1 - 8`).
pub const WINDOWS: [i32; 4] = [72, 168, 264, 360];
/// Window width and height in voxels.
pub const WINDOW: i32 = 48;
/// Window sill and lintel above the storey floor (`ya + 36 .. ya + 84`).
pub const WINDOW_Y: [i32; 2] = [36, 84];
/// Storey wall ranges `[ya, yb)` (local y).
pub const STOREYS: [[i32; 2]; 3] = [[8, 136], [144, 264], [272, 392]];
/// Slab ranges `[y, y + 8)` (local y); the last is the roof.
pub const SLABS: [i32; 3] = [136, 264, 392];
/// Column centres (x and z).
const COLUMNS: [i32; 2] = [160, 288];

/// Which element of the building a voxel belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// The 0.2 m foundation slab.
    Foundation,
    /// A floor slab or the roof.
    Slab,
    /// An exterior wall.
    ExteriorWall,
    /// A 40 cm column.
    Column,
    /// The 15 cm interior wall.
    InteriorWall,
}

/// The element at local voxel `(x, y, z)`, or `None` if it is empty (also outside the box).
pub fn part(x: i32, y: i32, z: i32) -> Option<Part> {
    if !(0..SIZE[0]).contains(&x) || !(0..SIZE[1]).contains(&y) || !(0..SIZE[2]).contains(&z) {
        return None;
    }
    if y < 8 {
        return Some(Part::Foundation);
    }
    if !(B0..B1).contains(&x) || !(B0..B1).contains(&z) {
        return None;
    }
    if SLABS.iter().any(|&s| (s..s + 8).contains(&y)) {
        return Some(Part::Slab);
    }
    let [ya, _] = *STOREYS.iter().find(|r| (r[0]..r[1]).contains(&y))?;
    let zwall = !(B0 + 8..B1 - 8).contains(&z);
    let xwall = !(B0 + 8..B1 - 8).contains(&x);
    if zwall || xwall {
        // Windows are carved after the walls of their storey; nothing later refills them (the
        // columns and the interior wall do not reach the exterior walls' window spans).
        let in_window = |s: i32| WINDOWS.iter().any(|&w| (w..w + WINDOW).contains(&s));
        let window_y = (ya + WINDOW_Y[0]..ya + WINDOW_Y[1]).contains(&y);
        let carved = window_y && ((zwall && in_window(x)) || (xwall && in_window(z)));
        return if carved { None } else { Some(Part::ExteriorWall) };
    }
    if COLUMNS.iter().any(|&c| (c - 8..c + 8).contains(&x))
        && COLUMNS.iter().any(|&c| (c - 8..c + 8).contains(&z))
    {
        return Some(Part::Column);
    }
    if (254..260).contains(&x) {
        let door = y < ya + 84 && (240..276).contains(&z);
        return if door { None } else { Some(Part::InteriorWall) };
    }
    None
}

/// `true` iff local voxel `(x, y, z)` is non-empty.
#[inline]
pub fn solid(x: i32, y: i32, z: i32) -> bool {
    part(x, y, z).is_some()
}

/// The material at local voxel `(x, y, z)` (0 if empty). Slabs, columns and the foundation are
/// concrete; the walls are concrete, or report 01's masonry pattern if `masonry_walls`.
pub fn material(x: i32, y: i32, z: i32, masonry_walls: bool) -> MaterialId {
    match part(x, y, z) {
        None => 0,
        Some(Part::ExteriorWall | Part::InteriorWall) if masonry_walls => masonry(x, y, z),
        Some(_) => CONCRETE,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A literal port of report 03's `build_scene` (`fill_box` sequence on a dense grid), the
    /// reference for [`part`].
    pub(crate) fn reference_grid() -> Vec<bool> {
        const NX: usize = 512;
        const NY: usize = 408;
        const NZ: usize = 512;
        let mut g = vec![false; NX * NY * NZ];
        let mut fill_box = |lo: [usize; 3], hi: [usize; 3], val: bool| {
            for z in lo[2]..hi[2] {
                for y in lo[1]..hi[1] {
                    for x in lo[0]..hi[0] {
                        g[x + NX * (y + NY * z)] = val;
                    }
                }
            }
        };
        fill_box([0, 0, 0], [NX, 8, NZ], true);
        let (x0, x1, z0, z1) = (32, 480, 32, 480);
        for k in 1..=3 {
            let y = 8 + 128 * k;
            fill_box([x0, y, z0], [x1, y + 8, z1], true);
        }
        for k in 0..3 {
            let ya = 8 + 128 * k + if k == 0 { 0 } else { 8 };
            let yb = 8 + 128 * (k + 1);
            fill_box([x0, ya, z0], [x1, yb, z0 + 8], true);
            fill_box([x0, ya, z1 - 8], [x1, yb, z1], true);
            fill_box([x0, ya, z0], [x0 + 8, yb, z1], true);
            fill_box([x1 - 8, ya, z0], [x1, yb, z1], true);
            let mut s = x0 + 40;
            while s + 48 < x1 - 8 {
                let (wa, wb) = (ya + 36, ya + 84);
                fill_box([s, wa, z0], [s + 48, wb, z0 + 8], false);
                fill_box([s, wa, z1 - 8], [s + 48, wb, z1], false);
                fill_box([x0, wa, s], [x0 + 8, wb, s + 48], false);
                fill_box([x1 - 8, wa, s], [x1, wb, s + 48], false);
                s += 96;
            }
            let mut cx = x0 + 128;
            while cx < x1 - 64 {
                let mut cz = z0 + 128;
                while cz < z1 - 64 {
                    fill_box([cx - 8, ya, cz - 8], [cx + 8, yb, cz + 8], true);
                    cz += 128;
                }
                cx += 128;
            }
            fill_box([254, ya, z0], [260, yb, z1], true);
            fill_box([254, ya, 240], [260, ya + 84, 276], false);
        }
        g
    }

    #[test]
    fn part_equals_the_fill_box_reference_and_03s_counts() {
        let g = reference_grid();
        let (nx, ny, nz) = (512usize, 408usize, 512usize);
        let mut voxels = 0u64;
        let mut ref_voxels = 0u64;
        let mut bricks = std::collections::BTreeSet::new();
        for z in 0..nz {
            for y in 0..ny {
                for x in 0..nx {
                    let r = g[x + nx * (y + ny * z)];
                    let s = solid(x as i32, y as i32, z as i32);
                    assert_eq!(s, r, "voxel ({x}, {y}, {z})");
                    voxels += s as u64;
                    ref_voxels += r as u64;
                    if s {
                        bricks.insert((x / 8, y / 8, z / 8));
                    }
                }
            }
        }
        assert_eq!(ref_voxels, VOXELS, "the literal port reproduces 03's measured voxel count");
        assert_eq!(voxels, VOXELS);
        assert_eq!(bricks.len() as u64, BRICKS);
        assert!(!solid(-1, 0, 0) && !solid(0, 408, 0) && !solid(512, 0, 0));
    }

    #[test]
    fn parts_and_materials() {
        assert_eq!(part(0, 0, 0), Some(Part::Foundation));
        assert_eq!(part(100, 140, 100), Some(Part::Slab));
        assert_eq!(part(100, 395, 100), Some(Part::Slab));
        assert_eq!(part(100, 401, 100), None);
        assert_eq!(part(35, 20, 100), Some(Part::ExteriorWall));
        assert_eq!(part(35, 8 + 40, 80), None, "window in the x0 wall");
        assert_eq!(part(80, 8 + 40, 35), None, "window in the z0 wall");
        assert_eq!(part(35, 8 + 40, 35), Some(Part::ExteriorWall), "corners are never carved");
        assert_eq!(part(160, 50, 160), Some(Part::Column));
        assert_eq!(part(416, 50, 416), None, "no column at 416");
        assert_eq!(part(256, 50, 100), Some(Part::InteriorWall));
        assert_eq!(part(256, 50, 250), None, "door");
        assert_eq!(part(256, 8 + 84, 250), Some(Part::InteriorWall), "above the door");
        assert_eq!(material(100, 140, 100, true), CONCRETE);
        assert_eq!(material(160, 50, 160, true), CONCRETE);
        assert_eq!(material(35, 20, 100, false), CONCRETE);
        assert_eq!(material(35, 20, 100, true), masonry(35, 20, 100));
        assert_eq!(material(35, 8 + 40, 80, true), 0);
    }
}
