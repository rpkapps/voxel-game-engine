//! # vx-fixtures — the M1 test-fixture worlds
//!
//! Deterministic generators for the fixture worlds of ADR 0020's Follow-ups and SYNTHESIS §3.1,
//! built through `vx-voxel`'s world builder (canonical at build, ADR 0020 §4), LOD 0 only:
//!
//! | Fixture | Extent (voxels) | Content |
//! |---|---|---|
//! | [`FixtureId::WTg`] W-TG | 4,096 × 512 × 4,096 | terrain, grass, scattered rubble field (SYNTHESIS §2.1's W0) |
//! | [`FixtureId::WRubM1`] W-RUB-M1 | 4,096 × 512 × 4,096 | W-TG plus the 10 m rubble pile (SYNTHESIS §2.1's W1) |
//! | [`FixtureId::WCity`] W-CITY | 10,240 × 1,024 × 10,240 | 8 × 8 copies of report 03's building with streets |
//! | [`FixtureId::WTgL`] W-TG-L | 16,384 × 1,024 × 16,384 | W-TG's generator on the large extent |
//!
//! The W-LIT scenes ([`lit`]: W-LIT-FORT, W-LIT-CLIFF, W-LIT-FACADE) are published glTF models
//! voxelised at 2.5 cm ([`gltf`], [`voxelize`]); their assets are downloaded separately
//! (`tools/m1/fetch-w-lit.sh`) and checked against pinned SHA-256 ([`sha256`]) before use.
//! The W-LIT pbrt scenes ([`lit_pbrt`]: W-LIT-BATH, an interior, and W-LIT-BISTRO, an exterior
//! street) come from the pbrt-v4-scenes repository through [`pbrt`], [`ply`] and
//! [`loop_subdiv`] (`tools/m1/fetch-w-lit-pbrt.sh`, pins in `tools/m1/w-lit-pbrt.pins`).
//!
//! # Who may depend on it
//!
//! This is test and benchmark support (layer L1, ADR 0003). **Only `[dev-dependencies]`,
//! examples, benches and tools may depend on `vx-fixtures`**; an engine crate must never list it
//! under `[dependencies]`. Its material ids are provisional ([`materials`]) and its generators
//! are fixtures for measurements and tests, not the engine's procedural generation (vx-gen).
//!
//! # Contract
//!
//! * The content of a chunk is a pure function of (fixture, seed, chunk key): generating a
//!   sub-box gives exactly the sub-box of the full world, and the number of worker threads never
//!   changes the result (tests in `tests/fixtures.rs`).
//! * Generation uses integer hashing and integer (Q16) noise, plus the prototypes' f32 noise
//!   (basic IEEE operations only: `+ - * /`, `sqrt`, comparisons, conversions; no transcendental
//!   function and no fused multiply-add), so it is bit-reproducible on every platform.
//! * Seed 0 (the canonical seed) reproduces the prototypes' occupancy bit for bit.
//! * Material ids are provisional (see [`materials`]); the `content_hash` goldens pin them.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod building;
pub mod city;
pub mod generate;
pub mod gltf;
pub mod lit;
pub mod lit_pbrt;
pub mod loop_subdiv;
pub mod materials;
pub mod noise;
pub mod pbrt;
pub mod ply;
pub mod sha256;
pub mod stats;
pub mod tg;
pub mod views;
pub mod voxelize;

use vx_core::IVec3;
use vx_jobs::JobSystem;
use vx_voxel::{BuildError, ChunkKey, Extent, MaterialId, VoxelWorld};

use crate::city::CityGen;
use crate::generate::{ChunkClass, ColumnGen, GenChunk};
use crate::tg::TgGen;
use crate::views::View;

/// The canonical seed of every fixture (0 reproduces the prototypes' occupancy).
pub const CANONICAL_SEED: u64 = 0;

/// The fixture worlds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FixtureId {
    /// W-TG: terrain, grass and a scattered rubble field, 4,096 × 512 × 4,096 voxels.
    WTg,
    /// W-RUB-M1: W-TG plus the rubble pile (no DS4 debris), 4,096 × 512 × 4,096 voxels.
    WRubM1,
    /// W-CITY: 8 × 8 buildings of report 03 with streets, 10,240 × 1,024 × 10,240 voxels.
    WCity,
    /// W-TG-L: W-TG's generator at 16,384 × 1,024 × 16,384 voxels (LOD 0 only).
    WTgL,
}

impl FixtureId {
    /// Every fixture.
    pub const ALL: [FixtureId; 4] = [FixtureId::WTg, FixtureId::WRubM1, FixtureId::WCity, FixtureId::WTgL];

    /// The fixture's name as the planning documents write it (`"W-TG"`, ...).
    pub fn name(self) -> &'static str {
        match self {
            FixtureId::WTg => "W-TG",
            FixtureId::WRubM1 => "W-RUB-M1",
            FixtureId::WCity => "W-CITY",
            FixtureId::WTgL => "W-TG-L",
        }
    }

    /// The fixture with this name (ASCII case-insensitive).
    pub fn from_name(name: &str) -> Option<FixtureId> {
        FixtureId::ALL.into_iter().find(|f| f.name().eq_ignore_ascii_case(name))
    }

    /// The extent's size in chunks (64 voxels).
    pub fn size_chunks(self) -> [u32; 3] {
        match self {
            FixtureId::WTg | FixtureId::WRubM1 => [64, 8, 64],
            FixtureId::WCity => [160, 16, 160],
            FixtureId::WTgL => [256, 16, 256],
        }
    }

    /// The fixture's extent: chunks `0 .. size_chunks` per axis (voxels `0 .. 64 size`).
    pub fn extent(self) -> Extent {
        Extent::from_chunks(IVec3::ZERO, self.size_chunks()).expect("fixture extents are valid")
    }
}

impl core::fmt::Display for FixtureId {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.name())
    }
}

/// Why a fixture build failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FixtureError {
    /// The requested region is not inside the fixture's extent.
    RegionOutside,
    /// The world builder failed.
    Build(BuildError),
}

impl core::fmt::Display for FixtureError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            FixtureError::RegionOutside => f.write_str("region is not inside the fixture extent"),
            FixtureError::Build(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for FixtureError {}

impl From<BuildError> for FixtureError {
    fn from(e: BuildError) -> Self {
        FixtureError::Build(e)
    }
}

/// Panics unless `key` is a LOD-0 key (the fixtures are LOD 0 only, ADR 0020 §4).
fn assert_lod0(key: ChunkKey) {
    assert!(key.lod == 0, "vx-fixtures generates LOD 0 only (ADR 0020 §4); got {key:?}");
}

/// A generator of one of the two families.
#[derive(Clone, Copy, Debug)]
enum Gen {
    Tg(TgGen),
    City(CityGen),
}

/// Calls `$body` with `$g` bound to the concrete generator of `$which`.
macro_rules! with_gen {
    ($which:expr, $g:ident => $body:expr) => {
        match $which {
            Gen::Tg(ref $g) => $body,
            Gen::City(ref $g) => $body,
        }
    };
}

/// A fixture world: which fixture, and the seed of its generator.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Fixture {
    /// Which fixture.
    pub id: FixtureId,
    /// The generator seed ([`CANONICAL_SEED`] for the goldens).
    pub seed: u64,
}

impl Fixture {
    /// Fixture `id` with `seed`.
    pub fn new(id: FixtureId, seed: u64) -> Fixture {
        Fixture { id, seed }
    }

    /// Fixture `id` with the canonical seed.
    pub fn canonical(id: FixtureId) -> Fixture {
        Fixture::new(id, CANONICAL_SEED)
    }

    /// The fixture's extent.
    pub fn extent(&self) -> Extent {
        self.id.extent()
    }

    fn generator(&self) -> Gen {
        match self.id {
            FixtureId::WTg => Gen::Tg(TgGen { wy: 512, pile: false, seed: self.seed }),
            FixtureId::WRubM1 => Gen::Tg(TgGen { wy: 512, pile: true, seed: self.seed }),
            FixtureId::WTgL => Gen::Tg(TgGen { wy: 1024, pile: false, seed: self.seed }),
            FixtureId::WCity => Gen::City(CityGen { seed: self.seed }),
        }
    }

    /// The W-TG-family generator (W-TG, W-RUB-M1, W-TG-L), else `None`.
    pub fn tg_gen(&self) -> Option<TgGen> {
        match self.generator() {
            Gen::Tg(g) => Some(g),
            Gen::City(_) => None,
        }
    }

    /// The W-CITY generator, else `None`.
    pub fn city_gen(&self) -> Option<CityGen> {
        match self.generator() {
            Gen::City(g) => Some(g),
            Gen::Tg(_) => None,
        }
    }

    /// Builds the whole fixture, generating chunks on `jobs` (any worker count gives the same
    /// world).
    pub fn build(&self, jobs: &JobSystem) -> Result<VoxelWorld, BuildError> {
        let extent = self.extent();
        with_gen!(self.generator(), g => generate::build_world(g, extent, jobs))
    }

    /// Builds the chunks of `region` (which must lie inside the fixture's extent) as a world over
    /// `region`: every chunk equals the same chunk of the full fixture.
    pub fn build_region(&self, region: Extent, jobs: &JobSystem) -> Result<VoxelWorld, FixtureError> {
        let e = self.extent();
        let (lo, s) = (region.min_chunk(), region.size_chunks());
        let (elo, es) = (e.min_chunk(), e.size_chunks());
        let inside = (0..3).all(|a| {
            let (l, el) = (lo.to_array()[a] as i64, elo.to_array()[a] as i64);
            l >= el && l + s[a] as i64 <= el + es[a] as i64
        });
        if !inside {
            return Err(FixtureError::RegionOutside);
        }
        Ok(with_gen!(self.generator(), g => generate::build_world(g, region, jobs))?)
    }

    /// Generates chunk `key` alone (the pure per-chunk function). A LOD-0 chunk outside the
    /// extent is empty, as the world's queries report it.
    ///
    /// # Panics
    ///
    /// If `key.lod > 0`: the fixtures are LOD 0 only (ADR 0020 §4), and an empty chunk would be
    /// mistaken for content (as `VoxelQuery::brick` does, this panics in every build profile).
    pub fn chunk(&self, key: ChunkKey) -> GenChunk {
        assert_lod0(key);
        if !self.extent().contains_chunk(key) {
            return GenChunk { key, class: ChunkClass::Empty, bricks: Vec::new() };
        }
        with_gen!(self.generator(), g => generate::gen_chunk_alone(g, key))
    }

    /// Generates `keys` on `jobs`, in the order of `keys` (LOD-0 chunks outside the extent are
    /// empty).
    ///
    /// # Panics
    ///
    /// If any key has `lod > 0` (see [`Fixture::chunk`]).
    pub fn chunks(&self, keys: &[ChunkKey], jobs: &JobSystem) -> Vec<GenChunk> {
        keys.iter().copied().for_each(assert_lod0);
        let e = self.extent();
        let inside: Vec<ChunkKey> = keys.iter().copied().filter(|&k| e.contains_chunk(k)).collect();
        let mut done = with_gen!(self.generator(), g => generate::gen_chunks(g, &inside, jobs)).into_iter();
        keys.iter()
            .map(|&key| {
                if e.contains_chunk(key) {
                    done.next().expect("one generated chunk per inside key")
                } else {
                    GenChunk { key, class: ChunkClass::Empty, bricks: Vec::new() }
                }
            })
            .collect()
    }

    /// The material of voxel `p` straight from the generator (no world), [`vx_voxel::EMPTY`]
    /// outside the extent. Slow (computes `p`'s column); for tests and spot checks.
    pub fn material(&self, p: IVec3) -> MaterialId {
        if !self.extent().contains_voxel(p) {
            return vx_voxel::EMPTY;
        }
        with_gen!(self.generator(), g => {
            let c = g.column(p.x, p.z);
            if p.y > g.top(&c) { vx_voxel::EMPTY } else { g.voxel(&c, p.x, p.y, p.z) }
        })
    }

    /// The fixture's four camera views (data; see [`views`]).
    pub fn views(&self) -> Vec<View> {
        match self.generator() {
            Gen::Tg(g) if g.pile => views::tg_views(&g, &views::AADF_VS_MASKS_VIEWS),
            Gen::Tg(g) => views::tg_views(&g, &views::TRACE_BENCH_VIEWS),
            Gen::City(g) => views::city_views(&g),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_round_trip() {
        for f in FixtureId::ALL {
            assert_eq!(FixtureId::from_name(f.name()), Some(f));
            assert_eq!(FixtureId::from_name(&f.name().to_ascii_lowercase()), Some(f));
        }
        assert_eq!(FixtureId::from_name("W-LIT"), None);
    }

    #[test]
    fn extents() {
        let v = |f: FixtureId| {
            let e = f.extent();
            (e.min_voxel().to_array(), e.max_voxel().to_array())
        };
        assert_eq!(v(FixtureId::WTg), ([0, 0, 0], [4095, 511, 4095]));
        assert_eq!(v(FixtureId::WRubM1), ([0, 0, 0], [4095, 511, 4095]));
        assert_eq!(v(FixtureId::WCity), ([0, 0, 0], [10239, 1023, 10239]));
        assert_eq!(v(FixtureId::WTgL), ([0, 0, 0], [16383, 1023, 16383]));
        assert_eq!(FixtureId::WCity.size_chunks().map(|s| s as i32 * 64), city::EXTENT_VOXELS);
        for f in FixtureId::ALL {
            // ADR 0020: at most 2^15 voxels per axis, chunk-aligned (by construction).
            assert!(f.size_chunks().iter().all(|&s| s * 64 <= 1 << 15));
        }
    }

    #[test]
    fn chunks_outside_the_extent_are_empty() {
        let f = Fixture::canonical(FixtureId::WTg);
        let inside = ChunkKey::new(0, 16, 2, 16);
        let keys =
            [ChunkKey::new(0, 0, -1, 0), inside, ChunkKey::new(0, 64, 2, 0), ChunkKey::new(0, 3, 8, 3)];
        let got = f.chunks(&keys, &JobSystem::new(1));
        for (k, c) in keys.iter().zip(&got) {
            assert_eq!(c.key, *k);
            assert!(*c == f.chunk(*k));
            let expect_content = *k == inside;
            assert_eq!(c.class == ChunkClass::Empty, !expect_content, "{k:?}");
        }
    }

    #[test]
    fn region_outside_is_refused() {
        let f = Fixture::canonical(FixtureId::WTg);
        let jobs = JobSystem::new(0);
        let r = Extent::from_chunks(IVec3::new(63, 0, 0), [2, 1, 1]).unwrap();
        assert_eq!(f.build_region(r, &jobs).unwrap_err(), FixtureError::RegionOutside);
        let r = Extent::from_chunks(IVec3::new(0, -1, 0), [1, 1, 1]).unwrap();
        assert_eq!(f.build_region(r, &jobs).unwrap_err(), FixtureError::RegionOutside);
    }
}
