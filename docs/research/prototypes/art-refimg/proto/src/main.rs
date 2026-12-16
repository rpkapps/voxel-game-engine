//! R-OI fidelity prototype (throwaway research code, 2026-12-16): trees and model patches at
//! 2.5 cm voxels, counted with vx-voxel's real B8P storage and rendered with vx-raycast's exact
//! traversal. Usage: `vxproto-fidelity OUT_DIR [--no-render] [--threads N] [--ss N]
//! [--sil-rows N] [--lobes-json]`. `--sil-rows` (default 540) renders the silhouette views at N
//! rows (16:9) from the same camera (independent-check correction CF-2, 2026-12-16): only the
//! pixel density changes. `--lobes-json` writes OUT_DIR/lobes.json (lobe centres and radii).
//! No timing of any kind is measured or printed.

mod counts;
mod grid;
mod models;
mod render;
mod tree;
mod util;

use counts::{Counts, count};
use grid::{Grid, SceneSource};
use render::{CLASS_FOLIAGE, CLASS_OTHER, Lighting, MatTable, View, render};
use std::path::{Path, PathBuf};
use util::*;
use vx_core::IVec3;
use vx_core::dmath::f64 as dm;
use vx_image::png::{ColorType, EncodeOptions, encode8};
use vx_voxel::{Extent, VoxelWorld};

const VOXEL_M: f64 = 0.025;
const M_GROUND: u16 = 4500;
const SEED: u64 = 0x5EED_7EE0;
/// Grid offsets (voxels) used to average counts over position relative to the brick grid.
const PLACEMENTS: [[i64; 3]; 3] = [[0, 0, 0], [3, 5, 6], [6, 2, 3]];

fn trees() -> Vec<tree::TreeSpec> {
    use tree::{Foliage, TreeSpec};
    vec![
        TreeSpec { name: "T0", seed: SEED, foliage: Foliage::Volume },
        TreeSpec { name: "T1", seed: SEED, foliage: Foliage::Cards { len: 6.0, wid: 3.0, coverage: 2.5, shell: 9.0 } },
        TreeSpec { name: "T2", seed: SEED, foliage: Foliage::Cards { len: 12.0, wid: 5.0, coverage: 2.5, shell: 18.0 } },
    ]
}

fn materials() -> MatTable {
    let mut t = MatTable::new();
    // Placeholder colours for a geometry check; not palette proposals.
    let amp = 0.08;
    t.set(tree::M_LEAF[0], [98, 140, 58], CLASS_FOLIAGE, amp);
    t.set(tree::M_LEAF[1], [114, 152, 66], CLASS_FOLIAGE, amp);
    t.set(tree::M_LEAF[2], [86, 128, 52], CLASS_FOLIAGE, amp);
    t.set(tree::M_LOBE[0], [98, 140, 58], CLASS_FOLIAGE, amp);
    t.set(tree::M_LOBE[1], [114, 152, 66], CLASS_FOLIAGE, amp);
    t.set(tree::M_LOBE[2], [86, 128, 52], CLASS_FOLIAGE, amp);
    t.set(tree::M_CORE, [62, 96, 44], CLASS_FOLIAGE, amp);
    t.set(tree::M_BARK, [122, 100, 80], CLASS_OTHER, amp);
    t.set(M_GROUND, [110, 139, 61], CLASS_OTHER, amp);
    t.set(models::M_TILE[0], [160, 82, 58], CLASS_OTHER, amp);
    t.set(models::M_TILE[1], [147, 80, 47], CLASS_OTHER, amp);
    t.set(models::M_TILE[2], [168, 96, 74], CLASS_OTHER, amp);
    t.set(models::M_DECK, [58, 46, 40], CLASS_OTHER, amp);
    t.set(models::M_PLASTER, [230, 220, 200], CLASS_OTHER, amp);
    t.set(models::M_STONE[0], [154, 143, 128], CLASS_OTHER, amp);
    t.set(models::M_STONE[1], [138, 130, 117], CLASS_OTHER, amp);
    t.set(models::M_STONE[2], [164, 154, 138], CLASS_OTHER, amp);
    t.set(models::M_QUOIN[0], [176, 162, 140], CLASS_OTHER, amp);
    t.set(models::M_QUOIN[1], [168, 152, 128], CLASS_OTHER, amp);
    t.set(models::M_RUBBLE, [120, 110, 100], CLASS_OTHER, amp);
    t.set(models::M_MORTAR, [200, 192, 176], CLASS_OTHER, amp);
    t
}

fn lighting() -> Lighting {
    // Sun at 35 degrees elevation, azimuth 145 degrees from +z toward +x (behind the default
    // cameras, which look along +z, and to the image's left).
    let el = 35f64.to_radians();
    let az = 145f64.to_radians();
    let (se, ce) = dm::sin_cos(el);
    let (sa, ca) = dm::sin_cos(az);
    Lighting { sun: [ce * sa, se, ce * ca], sun_rgb: [1.40, 1.32, 1.18], amb_rgb: [0.22, 0.25, 0.31], sky_rgb: [0.55, 0.70, 0.90] }
}

fn grid_hash(g: &Grid) -> u64 {
    let mut b = Vec::with_capacity(g.data.len() * 2);
    for &m in &g.data {
        b.extend_from_slice(&m.to_le_bytes());
    }
    vx_core::xxh64(&b, 0)
}

fn world_of(g: &Grid, place: IVec3, ground: u16, extent: Extent) -> VoxelWorld {
    VoxelWorld::build(extent, &SceneSource::new(g, place, ground)).expect("world build")
}

fn count_extent(g: &Grid) -> Extent {
    Extent::from_chunks(g.origin / 64, [g.dims[0] as u32 / 64, g.dims[1] as u32 / 64, g.dims[2] as u32 / 64]).expect("extent")
}

fn render_extent(lod: u32) -> Extent {
    let hx = 32 >> lod;
    let ys = [8u32, 5, 3][lod as usize];
    Extent::from_chunks(IVec3::new(-hx, -1, -hx), [2 * hx as u32, ys, 2 * hx as u32]).expect("extent")
}

fn theta(vfov_deg: f64, h: u32) -> f64 {
    2.0 * dm::tan(vfov_deg.to_radians() * 0.5) / h as f64
}

struct Ctx {
    out: PathBuf,
    threads: usize,
    ss: u32,
    render: bool,
    only: Option<String>,
    mats: MatTable,
    light: Lighting,
    renders: Vec<J>,
    files: Vec<J>,
}

impl Ctx {
    fn write_png(&mut self, name: &str, w: u32, h: u32, color: ColorType, data: &[u8]) {
        let bytes = encode8(w, h, color, data, &EncodeOptions::default()).expect("png encode");
        let p = self.out.join(name);
        std::fs::write(&p, &bytes).expect("write png");
        self.files.push(J::obj().put("file", J::s(name)).put("xxh64", J::Str(format!("{:016x}", vx_core::xxh64(&bytes, 0)))));
    }

    #[allow(clippy::too_many_arguments)]
    fn shot(&mut self, world: &VoxelWorld, anchor_vox: V3, lod: u32, view: &View, focus_m: f64, note: &str, extra: J) {
        if !self.render {
            return;
        }
        if let Some(f) = &self.only {
            if !view.name.contains(f.as_str()) {
                return;
            }
        }
        let voxel_m = VOXEL_M * (1u32 << lod) as f64;
        let r = render(world, anchor_vox, voxel_m, view, &self.mats, &self.light, self.threads);
        let base = view.name.clone();
        self.write_png(&format!("{base}.png"), r.w, r.h, ColorType::Rgb, &r.rgb);
        self.write_png(&format!("{base}_mask.png"), r.w, r.h, ColorType::Gray, &r.mask);
        let th = theta(view.vfov_deg, view.h);
        let m_per_px = focus_m * th;
        self.renders.push(
            J::obj()
                .put("name", J::s(&base))
                .put("lod", J::U(lod as u64))
                .put("voxel_m", J::Num(voxel_m))
                .put("eye_m_rel_anchor", J::Arr(view.eye_m.iter().map(|&x| J::Num(x)).collect()))
                .put("yaw_deg", J::Num(view.yaw_deg))
                .put("pitch_deg", J::Num(view.pitch_deg))
                .put("vfov_deg", J::Num(view.vfov_deg))
                .put("size", J::Arr(vec![J::U(view.w as u64), J::U(view.h as u64)]))
                .put("supersampling", J::U(view.ss as u64))
                .put("focus_distance_m", J::Num(focus_m))
                .put("m_per_px_at_focus", J::Num(m_per_px))
                .put("px_per_voxel_at_focus", J::Num(voxel_m / m_per_px))
                .put("mask_px_object_background_other", J::Arr(vec![J::U(r.px_object), J::U(r.px_background), J::U(r.px_other)]))
                .put("note", J::s(note))
                .put("extra", extra),
        );
    }
}

fn counts_json(label: &str, c: &Counts, extra: J) -> J {
    J::obj().put("label", J::s(label)).put("counts", c.to_json()).put("extra", extra)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    assert!(args.len() >= 2, "usage: vxproto-fidelity OUT_DIR [--no-render] [--threads N] [--ss N] [--sil-rows N] [--lobes-json]");
    let out = PathBuf::from(&args[1]);
    std::fs::create_dir_all(&out).expect("create out dir");
    let mut threads = 2usize;
    let mut ss = 3u32;
    let mut do_render = true;
    let mut skip_trees = false;
    let mut only: Option<String> = None;
    let mut peel = peel_thr();
    let mut sil_rows = 540u32;
    let mut lobes_json = false;
    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "--no-render" => do_render = false,
            "--skip-trees" => skip_trees = true,
            "--only" => {
                only = Some(args[i + 1].clone());
                i += 1;
            }
            "--peel-thr" => {
                peel = args[i + 1].parse().expect("peel");
                i += 1;
            }
            "--threads" => {
                threads = args[i + 1].parse().expect("threads");
                i += 1;
            }
            "--ss" => {
                ss = args[i + 1].parse().expect("ss");
                i += 1;
            }
            "--sil-rows" => {
                sil_rows = args[i + 1].parse().expect("sil-rows");
                assert!(sil_rows > 0 && (sil_rows * 16) % 9 == 0, "--sil-rows must give a whole 16:9 width");
                i += 1;
            }
            "--lobes-json" => lobes_json = true,
            a => panic!("unknown argument {a}"),
        }
        i += 1;
    }
    let mut ctx = Ctx { out: out.clone(), threads, ss, render: do_render, only, mats: materials(), light: lighting(), renders: Vec::new(), files: Vec::new() };
    let mut count_rows: Vec<J> = Vec::new();
    let mut gen_rows: Vec<J> = Vec::new();
    let mut hashes: Vec<J> = Vec::new();
    let mut lobe_rows: Vec<J> = Vec::new();

    // ------------------------------------------------------------------ trees
    for spec in trees().into_iter().filter(|_| !skip_trees) {
        for (pi, off) in PLACEMENTS.iter().enumerate() {
            let mut g = Grid::new(IVec3::ZERO, [384, 448, 384]);
            let base = [192.0 + off[0] as f64, off[1] as f64, 192.0 + off[2] as f64];
            let info = tree::build_tree(&mut g, base, &spec);
            let w = world_of(&g, IVec3::ZERO, 0, count_extent(&g));
            let c = count(&w);
            let label = format!("{}_p{}", spec.name, pi);
            hashes.push(J::obj().put("label", J::s(&label)).put("grid_xxh64", J::Str(format!("{:016x}", grid_hash(&g)))).put("content_hash", J::Str(format!("{:016x}", c.content_hash))));
            let mats_json = J::Arr(g.material_counts().iter().map(|(m, n)| J::Arr(vec![J::U(*m as u64), J::U(*n)])).collect());
            count_rows.push(counts_json(&label, &c, J::obj().put("lod", J::U(0)).put("placement_offset_vox", J::Arr(off.iter().map(|&x| J::Int(x)).collect())).put("material_voxels", mats_json)));
            eprintln!("{label}: voxels {} bricks {} bytes {}", c.voxels, c.bricks, c.total_bytes());
            if pi != 0 {
                continue;
            }
            let lobe_r: Vec<f64> = info.lobes.iter().map(|l| l.1).collect();
            if lobes_json {
                let rel = |c: V3| J::Arr((0..3).map(|a| J::Num((c[a] - base[a]) * VOXEL_M)).collect());
                let ls = J::Arr(info.lobes.iter().map(|l| J::obj().put("centre_m_rel_trunk_base", rel(l.0)).put("radius_m", J::Num(l.1 * VOXEL_M))).collect());
                lobe_rows.push(J::obj().put("label", J::s(spec.name)).put("lobes", ls));
            }
            let (rmean, rsd) = mean_sd(&lobe_r);
            let canopy_w = (info.canopy_x.1 - info.canopy_x.0).max(info.canopy_z.1 - info.canopy_z.0);
            let cc_y_m = (info.canopy_y.0 + info.canopy_y.1) as f64 * 0.5 * VOXEL_M;
            gen_rows.push(
                J::obj()
                    .put("label", J::s(spec.name))
                    .put("foliage", J::Str(format!("{:?}", spec.foliage)))
                    .put("seed", J::Str(format!("{:#x}", spec.seed)))
                    .put("height_m", J::Num(info.height_vox as f64 * VOXEL_M))
                    .put("canopy_x_m", J::Num((info.canopy_x.1 - info.canopy_x.0) as f64 * VOXEL_M))
                    .put("canopy_z_m", J::Num((info.canopy_z.1 - info.canopy_z.0) as f64 * VOXEL_M))
                    .put("canopy_y_m", J::Arr(vec![J::Num(info.canopy_y.0 as f64 * VOXEL_M), J::Num(info.canopy_y.1 as f64 * VOXEL_M)]))
                    .put("lobes", J::U(info.lobes.len() as u64))
                    .put("lobe_diameter_m_mean_sd", J::Arr(vec![J::Num(2.0 * rmean * VOXEL_M), J::Num(2.0 * rsd * VOXEL_M)]))
                    .put("lobe_over_canopy_width", J::Num(2.0 * rmean / canopy_w as f64))
                    .put("leaves_target", J::U(info.leaves_target))
                    .put("leaves_placed", J::U(info.leaves_placed))
                    .put("leaves_buried_skipped", J::U(info.leaves_buried))
                    .put("leaf_voxels", J::U(info.leaf_voxels))
                    .put("mean_voxels_per_placed_leaf", J::Num(info.leaf_voxels as f64 / info.leaves_placed.max(1) as f64))
                    .put("core_voxels", J::U(info.core_voxels))
                    .put("lobe_voxels", J::U(info.lobe_voxels))
                    .put("bark_voxels", J::U(info.bark_voxels))
                    .put("trunk_flare_x", J::Num(info.flare_x))
                    .put("trunk_flare_z", J::Num(info.flare_z))
                    .put("trunk_flare_h1_vox", J::Int(info.flare_h1))
                    .put("trunk_width_base_x_vox", J::Int(info.width_base_x))
                    .put("trunk_width_h1_x_vox", J::Int(info.width_h1_x)),
            );
            // LOD1 / LOD2 by ADR 0020 §9 (vx_voxel::lod_parent).
            let g1 = g.lod_down();
            let g2 = g1.lod_down();
            for (k, gk) in [(1u32, &g1), (2u32, &g2)] {
                let wk = world_of(gk, IVec3::ZERO, 0, count_extent(gk));
                let ck = count(&wk);
                let lk = format!("{}_p0_lod{}", spec.name, k);
                hashes.push(J::obj().put("label", J::s(&lk)).put("grid_xxh64", J::Str(format!("{:016x}", grid_hash(gk)))).put("content_hash", J::Str(format!("{:016x}", ck.content_hash))));
                let mj = J::Arr(gk.material_counts().iter().map(|(m, n)| J::Arr(vec![J::U(*m as u64), J::U(*n)])).collect());
                count_rows.push(counts_json(&lk, &ck, J::obj().put("lod", J::U(k as u64)).put("material_voxels", mj)));
                eprintln!("{lk}: voxels {} bricks {} bytes {}", ck.voxels, ck.bricks, ck.total_bytes());
            }
            if !do_render {
                continue;
            }
            // Silhouette view at matched apparent lobe size (D = 195 px on 960 x 540, 60 deg),
            // tree-only world (no ground): sky behind the whole canopy, bark is "other".
            let d_lobe_m = 2.0 * rmean * VOXEL_M;
            let th540 = theta(60.0, 540);
            let d_sil = d_lobe_m / (195.0 * th540);
            let anchor0 = base;
            // `--sil-rows N` keeps the camera and scales the frame to N rows (16:9): D = 195 N / 540.
            let sil_name = if sil_rows == 540 { format!("tree_{}_sil_lod0", spec.name) } else { format!("tree_{}_sil_lod0_r{}", spec.name, sil_rows) };
            let sil_note = if sil_rows == 540 { "silhouette view, tree-only world, lobe D matched to 195 px" } else { "silhouette view, tree-only world, same camera as the 540-row view, frame scaled to --sil-rows" };
            let sil = View { name: sil_name, eye_m: [0.0, cc_y_m, -d_sil], yaw_deg: 0.0, pitch_deg: 0.0, vfov_deg: 60.0, w: sil_rows * 16 / 9, h: sil_rows, ss: ctx.ss };
            ctx.shot(&w, anchor0, 0, &sil, d_sil, sil_note, J::obj().put("lobe_D_px_target", J::Num(195.0 * sil_rows as f64 / 540.0)).put("lobe_D_m", J::Num(d_lobe_m)).put("canopy_centre_y_m", J::Num(cc_y_m)));
            drop(w);
            // Scene renders with ground: LOD0, then LOD1 / LOD2 for T1 and T2.
            let levels: Vec<(u32, &Grid)> = if spec.name == "T0" { vec![(0, &g)] } else { vec![(0, &g), (1, &g1), (2, &g2)] };
            for (k, gk) in levels {
                let place = IVec3::new(-(192 >> k), 0, -(192 >> k));
                let rw = world_of(gk, place, M_GROUND, render_extent(k));
                let anchor = [0.0, 0.0, 0.0];
                let e20 = View { name: format!("tree_{}_eye20_lod{}", spec.name, k), eye_m: [0.0, 1.7, -20.0], yaw_deg: 0.0, pitch_deg: 8.0, vfov_deg: 60.0, w: 960, h: 540, ss: ctx.ss };
                ctx.shot(&rw, anchor, k, &e20, 20.0, "eye level 1.7 m, 20 m from the trunk", J::obj().put("lobe_D_px_at_20m", J::Num(d_lobe_m / (20.0 * th540))));
                if k == 0 {
                    let e6 = View { name: format!("tree_{}_eye6_lod0", spec.name), eye_m: [0.0, 1.7, -6.0], yaw_deg: 0.0, pitch_deg: 25.0, vfov_deg: 60.0, w: 960, h: 540, ss: ctx.ss };
                    ctx.shot(&rw, anchor, 0, &e6, 6.0, "eye level 1.7 m, 6 m from the trunk, looking up 25 deg", J::obj().put("lobe_D_px_at_6m", J::Num(d_lobe_m / (6.0 * th540))));
                    // Builder oblique: 1280 x 720 (LOW's internal lines), 60 deg, focal distance
                    // 7.79 m gives 1.25 cm per internal pixel (ADR 0023 rev 3 §4 default preset).
                    let df = 0.0125 / theta(60.0, 720);
                    let (sp, cp) = dm::sin_cos(25f64.to_radians());
                    let b = View { name: format!("tree_{}_builder_lod0", spec.name), eye_m: [0.0, cc_y_m + df * sp, -df * cp], yaw_deg: 0.0, pitch_deg: -25.0, vfov_deg: 60.0, w: 1280, h: 720, ss: ctx.ss };
                    ctx.shot(&rw, anchor, 0, &b, df, "builder oblique, pitch -25 deg, focus = canopy centre at 1.25 cm/px", J::obj().put("focus_point_m", J::Arr(vec![J::Num(0.0), J::Num(cc_y_m), J::Num(0.0)])));
                }
            }
        }
    }

    // ------------------------------------------------------------------ roof
    let roof_spec = models::RoofSpec { seed: SEED ^ 0x500F, pitch_deg: 45.0, courses: 13, course_p: 12, width: 180, tile_pitch: 18, tile_t: 2, deck_t: 2, support: false };
    for (pi, off) in PLACEMENTS.iter().enumerate() {
        let mut g = Grid::new(IVec3::ZERO, [256, 192, 192]);
        let o = [38.0 + off[0] as f64, 8.0 + off[1] as f64, 40.0 + off[2] as f64];
        let info = models::build_roof(&mut g, o, &roof_spec);
        let w = world_of(&g, IVec3::ZERO, 0, count_extent(&g));
        let c = count(&w);
        let label = format!("ROOF_p{pi}");
        hashes.push(J::obj().put("label", J::s(&label)).put("grid_xxh64", J::Str(format!("{:016x}", grid_hash(&g)))).put("content_hash", J::Str(format!("{:016x}", c.content_hash))));
        let area = roof_spec.width as f64 * VOXEL_M * roof_spec.slope_len() as f64 * VOXEL_M;
        count_rows.push(counts_json(&label, &c, J::obj().put("lod", J::U(0)).put("roof_area_m2", J::Num(area)).put("bytes_per_m2", J::Num(c.total_bytes() as f64 / area))));
        eprintln!("{label}: voxels {} bricks {} bytes {}", c.voxels, c.bricks, c.total_bytes());
        if pi == 0 {
            gen_rows.push(
                J::obj()
                    .put("label", J::s("ROOF"))
                    .put("spec", J::Str(format!("{roof_spec:?}")))
                    .put("tiles_inside", J::U(info.tiles))
                    .put("tile_pitch_mean_vox", J::Num(info.pitch_mean))
                    .put("tile_pitch_sd_vox", J::Num(info.pitch_sd))
                    .put("tile_pitch_cv", J::Num(info.pitch_cv))
                    .put("butt_offset_sd_vox", J::Num(info.delta_sd_vox))
                    .put("butt_offset_sd_course", J::Num(info.delta_sd_course))
                    .put("protruding_share", J::Num(info.prot_share))
                    .put("slope_len_m", J::Num(info.slope_len_vox as f64 * VOXEL_M))
                    .put("roof_voxels", J::U(info.roof_voxels)),
            );
            let g1 = g.lod_down();
            let g2 = g1.lod_down();
            for (k, gk) in [(1u32, &g1), (2u32, &g2)] {
                let ck = count(&world_of(gk, IVec3::ZERO, 0, count_extent(gk)));
                count_rows.push(counts_json(&format!("ROOF_p0_lod{k}"), &ck, J::obj().put("lod", J::U(k as u64)).put("bytes_per_m2", J::Num(ck.total_bytes() as f64 / area))));
            }
        }
    }
    if do_render {
        let mut g = Grid::new(IVec3::ZERO, [256, 256, 192]);
        let spec = models::RoofSpec { support: true, ..roof_spec };
        models::build_roof(&mut g, [38.0, 96.0, 40.0], &spec);
        let rw = world_of(&g, IVec3::new(-128, 0, -40), M_GROUND, render_extent(0));
        let (sa, ca) = dm::sin_cos(45f64.to_radians());
        let half = roof_spec.slope_len() as f64 * 0.5;
        let anchor = [0.0, 96.0 + half * sa + 4.0 * ca, half * ca - 4.0 * sa];
        let (s20, c20) = dm::sin_cos(20f64.to_radians());
        for d in [3.0, 10.0] {
            let v = View { name: format!("roof_{}m_lod0", d as i64), eye_m: [0.0, d * s20, -d * c20], yaw_deg: 0.0, pitch_deg: -20.0, vfov_deg: 60.0, w: 960, h: 540, ss: ctx.ss };
            ctx.shot(&rw, anchor, 0, &v, d, "roof patch, camera 20 deg above the horizontal through the patch centre (25 deg off the roof normal)", J::obj().put("anchor_vox", J::Arr(anchor.iter().map(|&x| J::Num(x)).collect())));
        }
    }

    // ------------------------------------------------------------------ wall
    let wall_spec = models::WallSpec { seed: SEED ^ 0x3A11, lx: 160, lr: 64, h: 144, tw: 24, plaster_t: 2, face_d: 8, course: 16, peel_thr: peel };
    for (pi, off) in PLACEMENTS.iter().enumerate() {
        let mut g = Grid::new(IVec3::ZERO, [192, 192, 128]);
        let o = [16 + off[0], off[1], 16 + off[2]];
        let info = models::build_wall(&mut g, o, &wall_spec);
        let w = world_of(&g, IVec3::ZERO, 0, count_extent(&g));
        let c = count(&w);
        let label = format!("WALL_p{pi}");
        hashes.push(J::obj().put("label", J::s(&label)).put("grid_xxh64", J::Str(format!("{:016x}", grid_hash(&g)))).put("content_hash", J::Str(format!("{:016x}", c.content_hash))));
        let face_area = (wall_spec.lx + wall_spec.tw + wall_spec.lr) as f64 * VOXEL_M * wall_spec.h as f64 * VOXEL_M;
        count_rows.push(counts_json(&label, &c, J::obj().put("lod", J::U(0)).put("outside_face_area_m2", J::Num(face_area)).put("bytes_per_m2_outside_face", J::Num(c.total_bytes() as f64 / face_area))));
        eprintln!("{label}: voxels {} bricks {} bytes {}", c.voxels, c.bricks, c.total_bytes());
        if pi == 0 {
            gen_rows.push(
                J::obj()
                    .put("label", J::s("WALL"))
                    .put("spec", J::Str(format!("{wall_spec:?}")))
                    .put("stones_main", J::U(info.stones_main))
                    .put("stones_return", J::U(info.stones_return))
                    .put("stones_exposed", J::U(info.stones_exposed))
                    .put("exposed_share_of_visible_wall", J::Num(info.exposed_share))
                    .put("exposed_share_lower_half", J::Num(info.exposed_share_lower_half))
                    .put("block_pitch_mean_vox", J::Num(info.block_pitch_mean))
                    .put("block_pitch_sd_vox", J::Num(info.block_pitch_sd))
                    .put("quoins_height_a_b_vox", J::Arr(info.quoins.iter().map(|q| J::Arr(vec![J::Int(q.0), J::Int(q.1), J::Int(q.2)])).collect()))
                    .put("voxels", J::U(info.voxels)),
            );
            let g1 = g.lod_down();
            let g2 = g1.lod_down();
            for (k, gk) in [(1u32, &g1), (2u32, &g2)] {
                let ck = count(&world_of(gk, IVec3::ZERO, 0, count_extent(gk)));
                count_rows.push(counts_json(&format!("WALL_p0_lod{k}"), &ck, J::obj().put("lod", J::U(k as u64)).put("bytes_per_m2_outside_face", J::Num(ck.total_bytes() as f64 / face_area))));
            }
        }
    }
    if do_render {
        let mut g = Grid::new(IVec3::ZERO, [192, 192, 128]);
        models::build_wall(&mut g, [16, 0, 16], &wall_spec);
        let rw = world_of(&g, IVec3::new(-16, 0, -16), M_GROUND, render_extent(0));
        let (s40, c40) = dm::sin_cos(40f64.to_radians());
        for (d, pitch) in [(3.0, 5.0), (10.0, 3.0)] {
            let v = View { name: format!("wall_{}m_lod0", d as i64), eye_m: [1.0 - d * s40, 1.7, -d * c40], yaw_deg: 40.0, pitch_deg: pitch, vfov_deg: 60.0, w: 960, h: 540, ss: ctx.ss };
            ctx.shot(&rw, [0.0, 0.0, 0.0], 0, &v, d, "wall corner, eye level 1.7 m, yaw 40 deg toward the main face", J::obj());
        }
    }

    // ------------------------------------------------------------------ outputs
    let write = |p: &Path, j: &J| std::fs::write(p, j.to_string_pretty()).expect("write json");
    write(&out.join("counts.json"), &J::Arr(count_rows));
    write(&out.join("generators.json"), &J::Arr(gen_rows));
    write(&out.join("renders.json"), &J::Arr(ctx.renders.clone()));
    write(&out.join("manifest.json"), &J::obj().put("worlds", J::Arr(hashes)).put("pngs", J::Arr(ctx.files.clone())));
    if lobes_json {
        write(&out.join("lobes.json"), &J::Arr(lobe_rows));
    }
}

/// Peel threshold for the wall's exposed-stone field (style data; tuned once so the realised
/// share lands inside the advisory band 0.10-0.15, then fixed).
fn peel_thr() -> f64 {
    0.5
}
