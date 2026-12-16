//! World selection: a whole fixture, a fixture sub-box (`W-TG@x,y,z+sx,sy,sz`, in chunks), or a
//! synthetic world (`synthetic:tiny`, `synthetic:hills`).

use crate::views::{ViewSpec, box_views};
use vx_core::IVec3;
use vx_fixtures::{Fixture, FixtureId};
use vx_jobs::JobSystem;
use vx_voxel::{Extent, MaterialId, VoxelWorld};

/// A parsed `--world` argument.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorldArg {
    /// A whole fixture.
    Fixture(FixtureId),
    /// A fixture sub-box: min chunk and size in chunks.
    SubBox(FixtureId, [i32; 3], [u32; 3]),
    /// A synthetic world by name.
    Synthetic(String),
}

impl WorldArg {
    /// Parses `W-TG`, `W-TG@x,y,z+sx,sy,sz` or `synthetic:<name>`.
    pub fn parse(s: &str) -> Result<WorldArg, String> {
        if let Some(name) = s.strip_prefix("synthetic:") {
            return match name {
                "tiny" | "hills" => Ok(WorldArg::Synthetic(name.to_string())),
                _ => Err(format!("unknown synthetic world {name:?} (tiny, hills)")),
            };
        }
        let (fx, rest) = match s.split_once('@') {
            Some((f, r)) => (f, Some(r)),
            None => (s, None),
        };
        let id = FixtureId::from_name(fx).ok_or_else(|| format!("unknown fixture {fx:?}"))?;
        let Some(rest) = rest else { return Ok(WorldArg::Fixture(id)) };
        let (lo, size) = rest.split_once('+').ok_or("sub-box must be FIXTURE@x,y,z+sx,sy,sz")?;
        let nums = |t: &str| -> Result<Vec<i64>, String> {
            t.split(',').map(|v| v.trim().parse::<i64>().map_err(|e| format!("{v:?}: {e}"))).collect()
        };
        let (lo, size) = (nums(lo)?, nums(size)?);
        if lo.len() != 3 || size.len() != 3 || size.iter().any(|&v| v <= 0) {
            return Err("sub-box needs three corner and three positive size values".into());
        }
        Ok(WorldArg::SubBox(
            id,
            [lo[0] as i32, lo[1] as i32, lo[2] as i32],
            [size[0] as u32, size[1] as u32, size[2] as u32],
        ))
    }

    /// The name used for output directories and records.
    pub fn name(&self) -> String {
        match self {
            WorldArg::Fixture(id) => id.name().to_string(),
            WorldArg::SubBox(id, lo, s) => {
                format!("{}@{},{},{}+{},{},{}", id.name(), lo[0], lo[1], lo[2], s[0], s[1], s[2])
            }
            WorldArg::Synthetic(n) => format!("synthetic-{n}"),
        }
    }

    /// The Table A scene this world is compared with (B-REP-1), and its B8P rank-compacted
    /// bytes per surface voxel (01 §4.2 Table A).
    pub fn table_a_scene(&self) -> Option<(&'static str, f64)> {
        let id = match self {
            WorldArg::Fixture(id) | WorldArg::SubBox(id, _, _) => *id,
            WorldArg::Synthetic(_) => return None,
        };
        Some(match id {
            FixtureId::WTg | FixtureId::WTgL => ("terrain_grass", 2.94),
            // W-RUB-M1 is W-TG's generator with a rubble field (vx-fixtures README); its bulk is
            // terrain, so terrain is the comparison and rubble (1.74) is context.
            FixtureId::WRubM1 => ("terrain_grass", 2.94),
            FixtureId::WCity => ("buildings", 1.11),
        })
    }
}

/// A built world with its views.
pub struct Built {
    /// The world.
    pub world: VoxelWorld,
    /// Its four views.
    pub views: Vec<ViewSpec>,
    /// The fixture seed, if a fixture.
    pub seed: Option<u64>,
    /// The fixture (whole or sub-box), for per-chunk regeneration; `None` for synthetic worlds.
    pub fixture: Option<Fixture>,
}

/// Builds the world (fixtures on `jobs`).
pub fn build(arg: &WorldArg, jobs: &JobSystem) -> Built {
    let vfov = vx_fixtures::views::vfov_deg();
    match arg {
        WorldArg::Fixture(id) => {
            let f = Fixture::canonical(*id);
            let world = f.build(jobs).expect("fixture builds");
            let views = f.views().iter().map(ViewSpec::from_fixture).collect();
            Built { world, views, seed: Some(vx_fixtures::CANONICAL_SEED), fixture: Some(f) }
        }
        WorldArg::SubBox(id, lo, s) => {
            let f = Fixture::canonical(*id);
            let region =
                Extent::from_chunks(IVec3::new(lo[0], lo[1], lo[2]), *s).expect("sub-box is a valid extent");
            let world = f.build_region(region, jobs).expect("sub-box lies inside the fixture");
            let views = box_views(&world, vfov);
            Built { world, views, seed: Some(vx_fixtures::CANONICAL_SEED), fixture: Some(f) }
        }
        WorldArg::Synthetic(n) => {
            let world = if n == "tiny" { tiny_world() } else { hills_world() };
            let views = box_views(&world, vfov);
            Built { world, views, seed: None, fixture: None }
        }
    }
}

/// A 3 × 2 × 3-chunk world with every entry and brick kind: Empty chunks (the top row), a
/// Uniform chunk (chunk (−1, 0, −1), all material 3), Node chunks with inline uniform bricks,
/// full mixed bricks, partial bricks, 1- to 8-bit palettes (scattered materials 5..=24 where
/// x >= 32) and a tower.
pub fn tiny_world() -> VoxelWorld {
    let extent = Extent::from_chunks(IVec3::new(-1, 0, -1), [3, 2, 3]).expect("tiny extent");
    let source = |p: IVec3| -> MaterialId {
        if (-64..0).contains(&p.x) && (0..64).contains(&p.y) && (-64..0).contains(&p.z) {
            return 3;
        }
        let h = 30 + (p.x * 7 + p.z * 3).rem_euclid(11);
        if (10..14).contains(&p.x) && (10..14).contains(&p.z) && p.y < 100 {
            return 4;
        }
        if p.y >= h {
            return 0;
        }
        if p.x >= 32 && (p.x + 2 * p.y + 3 * p.z).rem_euclid(37) == 0 {
            return 5 + (p.x.rem_euclid(20)) as MaterialId;
        }
        if p.y < h - 5 { 1 } else { 2 }
    };
    VoxelWorld::build(extent, &source).expect("tiny world builds")
}

/// `benches/raycast.rs`'s 8 × 2 × 8-chunk height-field world with towers.
pub fn hills_world() -> VoxelWorld {
    let extent = Extent::from_chunks(IVec3::new(-4, 0, -4), [8, 2, 8]).expect("hills extent");
    let height = |x: i32, z: i32| -> i32 {
        let tri = |v: i32, p: i32| (v.rem_euclid(p) - p / 2).abs();
        40 + tri(x, 96) / 3 + tri(z + 17, 80) / 3 + ((x / 8 + z / 8).rem_euclid(3))
    };
    let source = move |p: IVec3| -> MaterialId {
        let h = height(p.x, p.z);
        let tower = p.x.rem_euclid(64) < 6 && p.z.rem_euclid(64) < 6 && p.y < h + 30;
        if p.y < h - 4 {
            1
        } else if p.y < h || tower {
            2
        } else {
            0
        }
    };
    VoxelWorld::build(extent, &source).expect("hills world builds")
}

#[cfg(test)]
mod tests {
    use super::*;
    use vx_voxel::EntryKind;

    #[test]
    fn world_arguments_parse() {
        assert_eq!(WorldArg::parse("W-TG"), Ok(WorldArg::Fixture(FixtureId::WTg)));
        assert_eq!(
            WorldArg::parse("W-CITY@10,0,12+4,2,3"),
            Ok(WorldArg::SubBox(FixtureId::WCity, [10, 0, 12], [4, 2, 3]))
        );
        assert_eq!(WorldArg::parse("synthetic:tiny"), Ok(WorldArg::Synthetic("tiny".into())));
        assert!(WorldArg::parse("W-XX").is_err());
        assert!(WorldArg::parse("W-TG@1,2+3,4,5").is_err());
        assert!(WorldArg::parse("W-TG@1,2,3+0,4,5").is_err());
        assert_eq!(WorldArg::parse("W-TG@1,2,3+4,5,6").unwrap().name(), "W-TG@1,2,3+4,5,6");
    }

    #[test]
    fn the_tiny_world_has_every_entry_kind() {
        let w = tiny_world();
        let e = w.extent();
        let kinds: Vec<EntryKind> =
            (0..e.chunk_count()).map(|i| w.chunk_entry(e.chunk_at(i)).unwrap().kind()).collect();
        for k in [EntryKind::Empty, EntryKind::Uniform, EntryKind::Node] {
            assert!(kinds.contains(&k), "{k:?} missing");
        }
        let s = w.stats();
        assert!(s.node_bricks_uniform > 0 && s.node_bricks_full_mixed > 0 && s.node_bricks_partial > 0);
    }
}
