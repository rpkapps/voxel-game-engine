"""derive_extra.py: advisory fidelity targets, classification, DoF link and ADR gaps of the R-OI
form study, as data. Imported by derive.py (same folder); not run on its own. Every number here
is copied from a measured or derived value elsewhere in results.json (report.md sections 6-11).
Independent-check corrections (2026-12-16; check-form/report.md findings CF-1 to CF-12) are marked
with their finding id."""

FIDELITY_TARGETS = [
 {"element": "main roof tile width", "reference": "0.44-0.53 m", "advisory": "0.40-0.55 m (16-22 voxels)", "class": "A (edges B)"},
 {"element": "turret/cone tile vs main tile", "reference": "1.26-1.46x", "advisory": "1.2-1.5x", "class": "A"},
 {"element": "tile thickness / overlap step", "reference": "<= 0.033-0.065 m (blur-limited)", "advisory": "2-3 voxels on a >= 2-voxel deck", "class": "B"},
 {"element": "courses on a cottage roof slope", "reference": "13 +- 1", "advisory": "12-14", "class": "-"},
 {"element": "tile offset jitter", "reference": "SD 0.096 course pitch", "advisory": "SD about 0.1 course (whole-voxel offsets +-1 voxel)", "class": "A"},
 {"element": "tile size jitter", "reference": "CV <= 0.084 (estimator noise included)", "advisory": "CV 0.05-0.10", "class": "A"},
 {"element": "tile rotation jitter", "reference": "image-plane SD 5.4 deg, p5/p95 -9.1/+8.9 deg", "advisory": "SD 4-7 deg, |tilt| <= 10 deg, only once O7 shows tilt as rotation (rev 3 section 7 keeps 0)", "class": "B"},
 {"element": "ashlar course pitch", "reference": "0.25-0.44 m", "advisory": "0.25-0.45 m; on the lattice 16 voxels default, 8 for bands", "class": "A"},
 {"element": "stone length / course height", "reference": "about 1.2-4", "advisory": "1-4", "class": "A"},
 {"element": "quoins", "reference": "8-9 per 5.4-5.6 m corner; 0.47-0.96 m tall; face 0.56-0.78 m", "advisory": "height 0.45-1.0 m (18-40 voxels), face 0.55-0.80 m (22-32), heights varying up to 2:1", "class": "A"},
 {"element": "string course", "reference": "0.21-0.25 m, top at 1.96 DH", "advisory": "0.20-0.25 m (8-10 voxels) at the storey line", "class": "A"},
 {"element": "voussoirs", "reference": "0.41-0.57 m", "advisory": "0.40-0.60 m (16-24 voxels)", "class": "A/B"},
 {"element": "exposed stone on plastered wall", "reference": "0.115 (0.125 with broader exclusions)", "advisory": "0.10-0.15 of visible wall, clustered at the base and near openings", "class": "A"},
 {"element": "chimney", "reference": "2 stones per course on a 0.79-1.0 m face; courses 0.30-0.44 m", "advisory": "2 stones per course; courses 0.30-0.45 m", "class": "A"},
 {"element": "merlon proportions", "reference": "pitch/width 1.42-1.72; crenel/merlon 0.42-0.62", "advisory": "pitch/width 1.4-1.75; crenel/merlon 0.4-0.65", "class": "A"},
 {"element": "snow cap on tops", "reference": "0.10-0.17 m; 0.125-0.234 of element width", "advisory": "0.10-0.20 m (4-8 voxels)", "class": "A (finish id)"},
 {"element": "snow on foliage by facing", "reference": "0.85 near up; < 0.5 from 30 deg; 0.11 lower half", "advisory": ">= 0.8 facing up, about 0.5 at 30-45 deg, <= 0.15 sideways and down", "class": "P4 shading"},
 {"element": "lobes per canopy", "reference": "3-6 (by eye)", "advisory": "3-6", "class": "A"},
 {"element": "lobe / canopy width", "reference": "0.45-0.69", "advisory": "0.4-0.7", "class": "A"},
 {"element": "leaf length / lobe diameter", "reference": "0.027-0.113", "advisory": "0.03-0.11 (about 9-37 leaves across)", "class": "C"},
 {"element": "leaf aspect", "reference": "IQR 1.46-3.01", "advisory": "1.5-3", "class": "C"},
 {"element": "leaf length on a >= 3 m lobe", "reference": ">= 0.15-0.26 m (lower bound)", "advisory": ">= 0.15-0.30 m (>= 6-12 voxels)", "class": "C"},
 {"element": "near-canopy silhouette roughness (leaves >= 8 px)", "reference": "E_oc 0.058-0.094 / 0.205-0.224 / 0.273-0.377 at D/64, D/32, D/16 (ref1 green treeline 0.063 / 0.224 / 0.377; its single crown, inter-crown slot excluded, 0.058 / 0.205 / 0.273; autumn treeline 0.094 / 0.223 / 0.363) at D = 190-200 px", "advisory": "E_oc 0.05-0.12 / 0.18-0.27 / 0.25-0.45 (CF-5: D/16 lower edge 0.30 -> 0.25; D/16 values >= 0.36 come from treeline ROIs, where a narrow slot between crowns adds boundary; a single crown reads 0.27), measured at matched px per D (D about 190-200 px)", "class": "C"},
 {"element": "distant canopy silhouette (leaves unresolved)", "reference": "E_oc <= 0.059 at D/16 (CF-11: 0.055 -> 0.059 with the avatar as other)", "advisory": "<= 0.06 at D/16", "class": "A"},
 {"element": "trunk taper at the base (base / width 0.36 base widths up)", "reference": "1.38 (n = 1: one trunk, ref3, measured once; it tapers continuously, [removed] -> [removed] px over 1.09 base widths, 3.5x, faster near the base; no discrete flare step) (CF-10)", "advisory": "1.3-1.5 over the lowest third of a base width, then a continuous taper (n = 1, advisory)", "class": "B"},
 {"element": "grass blades (displayed)", "reference": "<= 0.05-0.10 m wide, 0.5-1.0 m long (upper bounds)", "advisory": "not a voxel target; O14", "class": "C"},
 {"element": "flower heads", "reference": "roses 0.18-0.31 m; ground flowers <= 0.25-0.41 m", "advisory": "0.15-0.40 m (6-16 voxels)", "class": "A/B"},
 {"element": "ivy and vine stems", "reference": "<= 0.044-0.067 m (upper bound)", "advisory": "2-3 voxels if built, else shading", "class": "C"},
 {"element": "cliff facets", "reference": "1.8-2.9 m (assumed scale)", "advisory": "1.5-3 m planar", "class": "B"},
 {"element": "vista castle detail", "reference": "8-10 spires; 0.10-0.15 lit openings per (opening height)^2; smallest repeat 8-10 px", "advisory": "smallest repeated element >= 8 internal px at the vista camera", "class": "A"},
]

PRINCIPLES = [
 "Foliage has three scales: a few big rounded clumps (about half the canopy across), each roughened by leaves about 1/10-1/30 of its width; below the leaf scale the outline is clean.",
 "Oversize what should be counted, never what is used: leaves, flowers and tiles well above real size; doors and storeys at human scale.",
 "Few, large, slightly irregular pieces: about 8-9 quoins per house corner, about 13 tile courses per roof; jitter about a tenth of a course in position and under a tenth in size.",
 "Plaster first, stone where wear would expose it: about an eighth of the wall, at the base and by the door.",
 "Accent elements get bigger units: turret tiles about a third larger than the main roof's.",
 "Snow follows facing: full on top, about half at 30-45 deg, sparse on sides and undersides; caps a fraction of the element width.",
 "Distance simplifies silhouettes: leaf roughness only where a leaf spans several pixels; far canopies become smooth puffs; far buildings read by silhouette and lit openings sized above the readability threshold.",
 "Trees stand on smooth trunks that widen continuously toward the base (one trunk, n = 1: 1.38x over the lowest third of a base width, 3.5x over the visible 1.1 base widths) with vertical grooves.",
 "Two rock grammars by scale: rounded small rocks, large planar cliff facets.",
]

CLASSIFICATION_RULE = {
 "A": "plain voxels: >= 4 voxels across the smallest dimension at LOD0",
 "B": "occupancy-representable, but the read depends on relief/curvature/slanted planes under about 2 voxels: needs section 8 smoothing (O7)",
 "C": "sub-voxel in some dimension (< 2 voxels): O14 candidate (a) traced shell, (b) instanced geometry, (c) voxels + shading (interim)",
 "lod_rule": "ADR 0020 section 9: parent occupied iff >= 2 of 8 children non-empty; majority material, ties to smallest id",
 "lod_consequences": ["1-voxel plates and aligned 1x1 poles persist and double in thickness per level",
                      "isolated voxels vanish; diagonal 1-voxel lines break up",
                      "1-voxel joints vanish at LOD1 with mortar ids above stone ids (0.011 LOD1, 0 LOD2): per-piece tints carry the read",
                      "finishes with ids below the core (snow cap 4-6.7 voxels) survive LOD1/LOD2 and are over-represented on side faces (0.12-0.17 at LOD2)"],
}

GAPS = [
 {"adr_section": "ADR 0023 rev 3 section 4 (roof tile width)", "status": "partial",
  "finding": "ref1 main-roof tile pitch at the eave 28-31 px = 0.46-0.51 m (0.44-0.53 m over DH 2.0-2.2 m; 18-20 LOD0 voxels) [DERIVED R-OI from MEAS tile_joints.py]; turret cone tiles 0.64-0.67 m, 1.26-1.46x the main tiles [MEAS joints1d.py]. Rev 3's 35-50 cm (14-20 voxels) covers the main roof only at its upper edge and no cone tiles. Tile thickness <= 3.3-6.5 cm (blur-limited) is consistent with the >= 2-voxel rule.",
  "proposal": "Widen the advisory default to 35-55 cm (14-22 voxels) and add a per-roof-type tile factor as style data (turret/cone tiles 1.2-1.5x the main tile). Keep >= 2-voxel tiles on a >= 2-voxel deck."},
 {"adr_section": "ADR 0023 rev 3 section 4 course pitch / ADR 0024 section 7 lattice", "status": "partial",
  "finding": "Course pitches: ref1 chimney 0.30-0.44 m (12-18 voxels; ridge-plane scale [INF]); ref4 tower 0.25-0.31 m (10-12.5 voxels; scales with the assumed merlon size); ref1 string-course band 0.21-0.25 m (8.5-10). The lattice gives 8 or 16 voxels (0.20/0.40 m): the chimney fits 16, the band fits 8, the tower reading falls between (0.40 m is 1.3-1.6x it).",
  "proposal": "Keep the lattice (ADR 0024 owns it; no 12-voxel pitch, which would break y = 7 mod 8). Offer 16-voxel (default) and 8-voxel tower courses as presets and let the owner review choose; record that the reference's towers use finer courses than its house chimney."},
 {"adr_section": "ADR 0023 rev 3 section 7 (rotation, offset and size jitter)", "status": "partial",
  "finding": "ref1 tiles: image-plane tilt SD 5.4 deg (p5/p95 -9.1/+8.9 deg, n 96), lower-edge offset SD 0.096 course pitch, width CV <= 0.084 including estimator noise [MEAS tile_jitter.py, tile_joints.py]. Rev 3 sets rotation jitter 0 until O7 (below atan(1/L) = 2.9-3.2 deg a tilt of an 18-20-voxel tile is a single stair-step); the reference's tilts exceed that.",
  "proposal": "Keep rotation 0 for the interim; express jitter as whole-voxel offsets (SD about 1 voxel = 0.1 course) and size (CV 0.05-0.10). Add the tilt band (SD 4-7 deg, |tilt| <= 10 deg) as B-SMOOTH's roof style-scene input, adopted only if O7's method shows tilt as rotation."},
 {"adr_section": "ADR 0023 rev 3 section 9 (O14 vegetation)", "status": "gap",
  "finding": "Reference leaves are thin plates (class C) but large: >= 0.15-0.26 m long (>= 6-11 LOD0 voxels; >= 1.5-5x real) on >= 3 m clumps in ref1 [DERIVED lower bounds]; leaf/clump 0.03-0.11 over five trees and bushes (about 9-37 leaves across a clump), aspect 1.5-3, 3-6 clumps per canopy, clump/canopy 0.45-0.69 [MEAS leaf_blobs.py, OBS lobes.py]. Section 9 has no leaf or clump size. Under ADR 0020 section 9 a 1-voxel leaf plate thickens to 5 cm at LOD1 and is a 1-3-voxel lump by LOD2.",
  "proposal": "Add advisory style data to section 9: leaf length/clump 0.03-0.11, clump/canopy 0.4-0.7, 3-6 clumps per canopy, leaf aspect 1.5-3, leaf length >= 6-12 voxels at LOD0. B-VEG reports silhouette.py E_oc at D/64, D/32, D/16 for candidates (a), (b), (c) against the band, with the voxel stair-step baseline separated."},
 {"adr_section": "ADR 0023 rev 3 section 3.4 (advisory bands, AD-6)", "status": "gap",
  "finding": "Near canopies against the sky in ref1: two treelines E_oc 0.063-0.094 / 0.222-0.224 / 0.363-0.377 and one single crown 0.058 / 0.205 / 0.273 at D/64 / D/32 / D/16, box dimension 0.97-1.07 [MEAS silhouette.py; UI overlays excluded as other (CF-11); single crown with the inter-crown slot excluded (CF-5)]; distant canopies (ref4, leaves unresolved) 0.059 at D/16. No silhouette band exists. Voxel stair-steps on a rendered smooth canopy (R-OI prototype T0, perspective, 127-voxel lobes) give about 0.004 at D/32 at 1.5 px per voxel and 0.01-0.04 over the three radii at 3-4.6 px per voxel [MEAS sil_ours.py; check-form T0_x3]; an axis-aligned 2-D voxelised disc gives 0.06-0.19 at D/32 at 3-8 px per voxel with 75-150 voxels across D [MEAS stairstep_calib.py], an orthographic worst case (CF-3).",
  "proposal": "Add an advisory silhouette band: E_oc 0.05-0.12 / 0.18-0.27 / 0.25-0.45 where leaves span >= 8 px (single crowns sit near 0.27 at D/16, multi-crown outlines up to about 0.38), <= 0.06 at D/16 for distant canopies; measured with silhouette.py (or an engine port with its own tests) on --mask AOV captures at matched px per D, stating px per voxel and frame rows (the metric is scale-free only for features of several px, CF-4). Advisory only; the owner judges."},
 {"adr_section": "ADR 0023 rev 3 section 4 trunk row and section 9 trees", "status": "gap",
  "finding": "Rev 3 fixes only trunks >= 10 cm. One trunk (ref3, n = 1, measured once) widens 1.38x over its lowest [removed] px (0.36 base widths: [removed] -> [removed] px) and tapers continuously to [removed] px at [removed] px above the base (3.5x over 1.09 base widths), faster near the base ([removed] px of width per px of height in the lowest quarter of the visible height, [removed] in the three quarters above): a continuous taper, not a discrete flare step (CF-10); asymmetric, smooth and pale with vertical grooves [MEAS trunk_width.py, DERIVED derive.py, OBS]; ref4 shows forked branching; ref2 twisted bare trees. No metric trunk size is available (ref3 has no scale).",
  "proposal": "Add tree-rule style data, advisory and labelled n = 1: a base widening of 1.3-1.5 over the lowest third of a base width, then a continuous taper; asymmetric root flare; grooves as >= 2-voxel relief or P4 shading; list the trunk base among B-SMOOTH's style scenes (class B). More trunks should be measured before the band is used as more than a hint."},
 {"adr_section": "ADR 0023 rev 3 section 10 (snow)", "status": "covered",
  "finding": "ref4 merlon snow caps 0.10-0.17 m (4-6.7 voxels; 0.125-0.234 of merlon width) [MEAS profile.py; ASSUMPTION scale], inside section 10's 5-20 cm. Foliage snow falls from 0.85 coverage near up to below 0.5 from 30 deg and 0.11 on the lower half [MEAS snow_lobe.py], consistent with the normal-y-driven P4 channel. As a finish with an id below the core, a 4-voxel cap survives LOD1/LOD2 (section 8 table).",
  "proposal": "No rule change. Record the coverage-vs-facing curve as an advisory band for the dynamic snow channel (>= 0.8 facing up, about 0.5 at 30-45 deg, <= 0.15 sideways and down)."},
 {"adr_section": "ADR 0023 rev 3 section 8 item 6 and section 9 (ivy, vines, thin stems)", "status": "partial",
  "finding": "Ivy and rose stems read <= 0.044-0.067 m (<= 1.8-2.7 voxels; blur-limited upper bounds; real 0.5-3 cm). Section 9 builds ivy as foliage voxels; a 1-voxel stem persists and doubles in thickness per LOD level where aligned (10 cm at LOD2, above the reference's upper bound) and breaks up where diagonal (ADR 0020 section 9).",
  "proposal": "Build stems at >= 2 voxels (5 cm, at the reference's upper bound) or as host shading; ivy leaves as foliage voxels; add an ivy-on-masonry case to B-VEG and to the B-LOD-MAT fixtures."},
 {"adr_section": "ADR 0023 rev 3 section 5 (camera and DoF table), AD-1 (iii) and AD-12 (AD-1 (iv) unchanged)", "status": "conflict",
  "finding": "Rev 3: third person 'off by default', first person 'deep focus'. The owner's standing ruling (2026-12-16; relayed 'eye-level blur is fine, keep it subtle') allows a subtle eye-level DoF with an untilted focal plane; tilt-shift stays overhead-builder only. Blur sensitivity on ref1's green treeline: Gaussian sigma 1/2/3/4 px (0.09/0.18/0.27/0.36 of the median leaf) keeps 0.89/0.59/0.24/0.12 of the leaf-scale excess at D/32 [MEAS blur_sensitivity.py]. The references' blur amplitude was not measured in this study.",
  "proposal": "Rev 4 rewrites the third- and first-person rows: subtle eye-level DoF, untilted focal plane, never tilt-shift (and, proposed, never on the character); cap = the smaller of the references' measured eye-level blur (colour/shading analysis) and sigma about 0.1 projected leaf length where leaves span >= 8 px (about 0.0009 of screen height; equal-moment CoC disc radius about 0.0018); update AD-1 (iii)'s first-person clause and AD-12's first-person clause to the cap (the repository's interim note in ADR 0023 section 5 already overrides both until rev 4); AD-1 (iv) (focal-plane tilt 0 outside the builder view) stays unchanged, because the ruling keeps the eye-level focal plane untilted (CF-7); the owner judges the strength."},
 {"adr_section": "ADR 0023 rev 3 section 12 (castles and vistas)", "status": "partial",
  "finding": "ref2 (source not stated): 8-10 spires and pinnacles, about 40-60 lit openings, lancets 8-10 x 28-34 px (smallest repeated element at about the 8 px threshold), about 0.10-0.15 lit openings per (lancet height)^2 of the bounding box; canopies at that distance are smooth puffs [OBS]. Section 4 already says castle identity at distance comes from silhouette-scale features and lit windows; no density or framing number exists.",
  "proposal": "Add advisory vista data: frame hero castles so the smallest repeated element spans >= 8 internal px; opening density about 0.1-0.15 per (opening height)^2; 8-10 vertical accents on a hero castle; distant canopies smooth (E_oc <= 0.06)."},
 {"adr_section": "ADR 0023 rev 3 sections 4 and 7 (masonry detail rows) / ADR 0024 section 7 bond rules", "status": "gap",
  "finding": "No rows for quoins, string courses, voussoirs or exposed-stone share. ref1: 8-9 quoins per 5.4-5.6 m corner, 0.47-0.96 m tall, face 0.56-0.78 m; string course 0.21-0.25 m with its top at 1.96 DH; voussoirs 0.41-0.57 m; exposed stone 0.115 of the visible plastered wall (0.125 with broader exclusions), clustered at the base by the door [MEAS joints1d.py, wall_share.py; OBS].",
  "proposal": "Add advisory rows: quoins 0.45-1.0 m tall (18-40 voxels), face 0.55-0.80 m, heights varying up to 2:1; string course 8-10 voxels at the storey line; voussoirs 16-24 voxels; plastered-wall exposed-stone share 0.10-0.15 at the base and near openings (input to section 7's open opening-distance weathering item)."},
 {"adr_section": "ADR 0023 rev 3 section 4 (decorative oversizing)", "status": "partial",
  "finding": "Rev 3 cites 1.5-2.5x for roof tiles. Measured stylisation against assumed real sizes: tiles 1.5-3.4x (vs 15-30 cm), tree leaves >= 1.5-5.3x, rose flowers 1.8-6.2x, flower spike 4-8x (upper bound). Plants are oversized more than built pieces; the door stays at human size.",
  "proposal": "State oversizing per element family as advisory style data (built pieces about 1.5-3x, plants about 2-6x), never applied to functional dimensions; the owner judges at review."},
 {"adr_section": "ADR 0023 rev 3 section 13 (DH grammar)", "status": "covered",
  "finding": "ref1's door is 1 DH = 128.5 +- 3 px, width 0.67 (leaf) to 0.78 (frame) DH, near R-TB's 0.63-0.67; the string course top at 1.96 DH matches the storey height 1.65-2.0 DH; the eave at 2.6 DH implies a knee wall of about 0.6 DH [MEAS profile.py; INF].",
  "proposal": "No change; optionally add 'eave at about 2.5-2.7 DH on a one-and-a-half-storey cottage' as advisory grammar."},
 {"adr_section": "ADR 0023 rev 3 section 8 item 1 (B-SMOOTH style scenes)", "status": "partial",
  "finding": "Class B elements in the references: tile edges and overlaps (1.3-2.6 voxels), rose and flower heads with petal relief <= 1-2 voxels, the conical turret roof, trunk flare, voussoir radial joints, ref4's planar cliff facets (1.8-2.9 m) and ref3's rounded boulders. Section 8 lists masonry, roof tiles and faceted rock only.",
  "proposal": "Add a rounded-boulder scene and a conical turret roof to B-SMOOTH's style scenes next to the faceted rock."},
 {"adr_section": "ADR 0023 rev 3 section 4 (readability and LOD; 'LOD and joints' bullet) vs ADR 0020 section 12", "status": "conflict",
  "finding": "Rev 3 section 4 says 'On LOW under 01/05, LOD1 starts at 17.2 m'. ADR 0020 section 12 states 01/05's convention: d_k = 0.025 2^k / (q theta), theta = vfov / res_y; 'LOD k is used from d_k out to d_{k+1}, and LOD 0 also covers [0, d_0]'. With vx-lod's provisional presets (60 deg, 1440 rows, q = 2 / 1 / 0.5) LOD 0 therefore spans [0, d_1] = 34.4 / 68.8 / 137.5 m and LOD 1 starts at d_1, not at d_0 = 17.2 / 34.4 / 68.8 m [DERIVED R-OI derive.py]. Consequence for this study: under 01/05 tree leaves (d_max 12-21 / 18-31 / 23-41 m) stay inside LOD 0 on every tier and only the main roof tiles (36-40 m) outlast LOD 0, on LOW only. The R-OI fidelity prototype's G8 makes the same point for memory (ring cubes). 02's extents were not re-derived (convention open, ARCHITECTURE section 11 item 7) (CF-1).",
  "proposal": "Restate section 4's LOD ranges as ADR 0020 section 12 does (LOD 0 = [0, d_1] under 01/05), recompute its 'px at hand-off' figures (at d_1 on LOW a 40 cm course spans about 7.3 px and a 20 cm course about 3.6 px at LOD 0 [DERIVED: 0.40 / (34.4 x 1.604 mrad)]), and state which readability claims change: none of the leaf statements need LOD 1 under 01/05."},
]


def dof_link(blur):
    """Fraction of the unblurred leaf-scale excess kept per sigma (from blur_sensitivity.json)."""
    if not blur:
        return None
    base = blur["sigma_0px"]
    keys = list(base.keys())
    out = {}
    for s, row in blur.items():
        sig = float(s.split("_")[1][:-2])
        out[s] = {"sigma_over_median_leaf_11.2px": round(sig / 11.2, 3),
                  "kept_fraction": {k: round(row[k]["E_oc"] / base[k]["E_oc"], 3) for k in keys if base[k]["E_oc"] > 0}}
    return {"source": "sil/blur_sensitivity.json (Gaussian on 8-bit sRGB, ref1 green treeline, ROI [removed])",
            "kept": out,
            "suggested_bound": "sigma <= about 0.1 projected leaf length where leaves span >= 8 px (about 1 px in this 1114-px-tall frame = 0.0009 screen height; equal-moment CoC disc radius 2 sigma = about 0.0018 screen height) [DERIVED R-OI]; final cap = min(this, the references' measured eye-level blur, not measured here); owner judges",
            "tag": "MEAS blur_sensitivity.py + DERIVED"}
