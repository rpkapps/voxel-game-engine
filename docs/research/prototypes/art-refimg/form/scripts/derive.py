"""derive.py OUT_JSON: converts the R-OI form measurements to metres, LOD0/1/2 voxels and
readability distances (ADR 0023 rev 3 section 4: d_max = s / (8 theta), theta = 2 tan(30 deg)/H,
H = 720/1080/1440), classifies each element (A/B/C, section 5 of the task) and collects the
script outputs (JSON files in this folder) into one results file. Run from the form folder:
    python3 -I scripts/derive.py results.json
Every px value below names its source: a script JSON ([MEAS]) or an image region read by eye on a
zoomed crop ([OBS]). Scales:
  ref1 facade plane: 1 DH = 128.5 px (door apex y [removed] +- 1, bottom [removed] +- 2; [MEAS profile.py]),
       1 DH = 2.1 m (ADR 0023 rev 3 section 13 default door [ALLOC ADR 0023]; ADR 0024's clearance
       rules may raise it; ADR 0024 section 7 rule 11 gives no number: clear height comes from the
       character record, section 13, which is unset). Every metre value scales linearly with the
       door default; sensitivity 2.0 and 2.2 m.
  ref1 ridge/chimney plane: tile pitch 26-27 px at the ridge vs 29-30 at the eave -> ridge about
       1.13x farther; chimney scale = facade scale / 1.13 [INF].
  ref1 trees behind the house: facade scale gives LOWER BOUNDS on widths (farther objects look
       smaller). A HEIGHT above the wall base projected to the facade plane is
       H_est = rho H + (1 - rho) h_cam (rho = facade depth / tree depth < 1), a lower bound only if
       the camera is below the treetop (h_cam < H; camera height not measured); independent-check
       correction CF-8, 2026-12-16.
  ref4 parapet plane: merlon width 34 px = 0.36 DH = 0.756 m [ASSUMPTION: R-TB's merlon size
       (ADR 0023 section 13) applies to this tower].
  ref2, ref3: scale-free only (ratios); any metre value there is an [ASSUMPTION] stated per row.
"""
import json, math, sys, os, hashlib
sys.path.insert(0, os.path.dirname(os.path.abspath(sys.argv[0])))
import derive_extra as X

def _rf12(key):
    """Ruling R-F12 (2026-12-16): reference-frame coordinates were removed from the repository copy
    of this script. They load from a JSON file outside the repository named by $R_OI_COORDS."""
    import json as _json, os as _os
    path = _os.environ.get("R_OI_COORDS")
    if not path:
        raise SystemExit("R-F12: %s was removed from this copy; set R_OI_COORDS to the JSON file "
                         "outside the repository that holds it" % key)
    with open(path) as f:
        return _json.load(f)[key]


H = {"LOW": 720, "MID": 1080, "HIGH": 1440}
THETA = {k: 2 * math.tan(math.radians(30)) / v for k, v in H.items()}
VOX = {"LOD0": 0.025, "LOD1": 0.05, "LOD2": 0.10}
# LOD extents (independent-check correction CF-1, 2026-12-16). 01/05's convention as ADR 0020
# section 12 states it: theta_px = vfov / res_y (vx-lod's PROVISIONAL presets: vfov 60 deg, res_y
# 1440, q = 2 / 1 / 0.5 px per voxel at hand-off on LOW / MID / HIGH), d_k = 0.025 * 2^k / (q theta_px);
# "LOD k is used from d_k out to d_{k+1}, and LOD 0 also covers [0, d_0]", so LOD 0 spans [0, d_1]
# and LOD 1 starts at d_1 (not at d_0 = 17.2 / 34.4 / 68.8 m). 02's LOD0 extent is taken as quoted
# by ARCHITECTURE section 5.2's TODO (7.8 / 23.4 / 31.2 m); it was not re-derived (the convention is
# open, ARCHITECTURE section 11 item 7).
THETA_PX = math.radians(60) / 1440
QPX = {"LOW": 2.0, "MID": 1.0, "HIGH": 0.5}
D_K = {t: [round(0.025 * 2 ** k / (q * THETA_PX), 2) for k in range(4)] for t, q in QPX.items()}
LOD0_END = {"01/05": {t: D_K[t][1] for t in QPX}, "02": {"LOW": 7.8, "MID": 23.4, "HIGH": 31.2}}
DH_PX, DH_PX_ERR = 128.5, 3.0
DH_M = 2.1
M_PX_FACADE = DH_M / DH_PX
M_PX_RIDGE = M_PX_FACADE * 1.13
MERLON_M = 0.36 * DH_M
M_PX_PARAPET = MERLON_M / 34.0

def load(p):
    return json.load(open(p)) if os.path.exists(p) else None

def trunk_profile():
    """Width profile of ref3's trunk (trunk_r3.json rows: y, x_left, x_right, width) from the base
    row y [removed] ([removed] px) up to the narrowest visible row y [removed] ([removed] px): widths at quarter heights and
    the taper rate (px of width per px of height) per quarter (CF-10)."""
    t = load("trunk_r3.json")
    if not t:
        return None
    w = {r[0]: r[3] for r in t}
    yb, yt = _rf12('form/scripts/derive.py:TRUNK_ROWS')
    ys = [round(yb - q * (yb - yt) / 4) for q in range(5)]
    widths = [w[y] for y in ys]
    rates = [round((widths[i] - widths[i + 1]) / (ys[i] - ys[i + 1]), 2) for i in range(4)]
    return {"rows_y": ys, "height_above_base_px": [yb - y for y in ys], "height_over_base_width": [round((yb - y) / widths[0], 2) for y in ys],
            "width_px": widths, "base_over_width": [round(widths[0] / x, 2) for x in widths],
            "taper_px_per_px_by_quarter_bottom_to_top": rates,
            "reading": "continuous taper, fastest in the lowest quarter; no discrete flare step; one trunk measured once (n = 1)",
            "tag": "MEAS trunk_width.py + DERIVED derive.py"}


TRUNK_PROFILE = trunk_profile()

E = []  # elements
REG = _rf12('form/scripts/derive.py:REGIONS')  # element id -> region [x0, y0, x1, y1] (R-F12)
# ref3's trunk in px: base, one upper diameter up, narrowest visible width, visible height, right-edge
# slope (px/px); removed with its profile (R-F12, review finding F1)
TP = _rf12('form/scripts/derive.py:TRUNK_PX')

def el(id, img, region, what, tag, px, plane, cls, smallest_dim=None, note="", real=None, bound=None):
    """px: [lo, hi] in px of the dimension `what`. plane: facade|ridge|parapet|behind_facade|
    front_of_facade|none. smallest_dim: [lo, hi] px of the smallest cross-dimension (for class)."""
    E.append(dict(id=id, img=img, region=region, what=what, tag=tag, px=px, plane=plane, cls=cls,
                  smallest_dim_px=smallest_dim, note=note, real=real, bound=bound))

# ------------------------------------------------------------------ ref1 facade plane
el("door_clear_height", "ref1", REG["door_clear_height"], "door clear height to the arch apex = 1 DH", "MEAS profile.py (x=[removed])", [125.5, 131.5], "facade", "A")
el("door_width", "ref1", REG["door_width"], "door width: leaf 86 px, outer frame 100 px", "MEAS profile.py (y=[removed])", [86, 100], "facade", "A",
   note="0.67-0.78 DH; R-TB measured 0.63-0.67 DH on its doors (ADR 0023 section 13)")
el("wall_eave_height", "ref1", REG["wall_eave_height"], "wall base (y [removed]) to eave (y [removed])", "OBS + MEAS profile.py", [330, 340], "facade", "A",
   note="2.6 DH: a tall one-storey cottage wall")
el("string_course_height", "ref1", REG["string_course_height"], "string course block height (top [removed] to shadow [removed])", "MEAS profile.py (x [removed] band)", [13, 15], "facade", "A",
   note="top at 1.96 DH above the wall base")
el("string_course_block_length", "ref1", REG["string_course_block_length"], "string course block length (head joints at x [removed])", "MEAS profile.py (y=[removed])", [34, 55], "facade", "A", smallest_dim=[13, 15])
el("quoin_height_left", "ref1", REG["quoin_height_left"], "left corner quoin heights (bed joints y [removed]; base [removed])", "MEAS joints1d.py (x=[removed])", [29, 59], "facade", "A",
   note="8 quoins eave to base; median 44 px; one split at y [removed]")
el("quoin_face_width_left", "ref1", REG["quoin_face_width_left"], "left quoin face width (corner x [removed] to inner joint x [removed])", "MEAS joints1d.py (rows [removed])", [34, 48], "facade", "A")
el("quoin_height_right", "ref1", REG["quoin_height_right"], "right corner quoin heights (joints y [removed])", "MEAS joints1d.py (x=[removed])", [32, 48], "facade", "A",
   note="8-9 quoins; median 40 px")
el("voussoir_size", "ref1", REG["voussoir_size"], "door-arch voussoirs (e.g. [removed]; [removed]; [removed])", "OBS enhanced crop r1_arch_enh.png", [25, 35], "facade", "A",
   note="5-7 visible; right half hidden by vines and UI; count low confidence")
el("exposed_stone_single", "ref1", REG["exposed_stone_single"], "single exposed stones in plaster (e.g. [removed])", "OBS enhanced crop", [12, 20], "facade", "A")
el("exposed_stone_patch_stone", "ref1", REG["exposed_stone_patch_stone"], "stones inside the base patch left of the door", "OBS enhanced crop r1_patch_enh.png", [20, 30], "facade", "A")
el("roof_tile_pitch_eave", "ref1", REG["roof_tile_pitch_eave"], "tile pitch along the course near the eave (rows [removed]: medians 29-31.5)", "MEAS tile_joints.py", [28, 31], "facade", "A",
   smallest_dim=[2, 4], real=[0.15, 0.30], note="pitch = tile width + gap; whole-roof median 27 px (ridge 26, eave 30: perspective); thickness read from edge shadows 2-4 px [OBS, blur-limited]; real: plain clay tiles about 0.165 m wide to slates about 0.30 m [ASSUMPTION, R-VA section 4.1 used 17 cm and 20-30 cm]")
el("roof_tile_thickness", "ref1", REG["roof_tile_thickness"], "tile lower-edge shadow/rim thickness", "OBS crops r1_roofL/R (2x)", [2, 4], "facade", "B",
   note="blur-limited upper bound; ADR 0023 section 4 requires >= 2 voxels on a >= 2-voxel deck")
el("cone_tile_width_front", "ref1", REG["cone_tile_width_front"], "conical tower roof: tile width at the cone's front centre (joints x [removed])", "MEAS joints1d.py (y=[removed])", [39, 41], "facade", "A",
   note="about 1.3x the main roof's eave tiles; cone course 28-33 px along the slant (6-7 courses over 198 px silhouette)")
el("chimney_course", "ref1", REG["chimney_course"], "chimney course pitch (bed joints y [removed])", "MEAS joints1d.py (x=[removed])", [16, 24], "ridge", "A",
   note="2 stones per course on the front face (1 head joint per course); stone length 20-30 px")
el("chimney_stone_length", "ref1", REG["chimney_stone_length"], "chimney stone length (front face)", "MEAS joints1d.py rows [removed]", [20, 30], "ridge", "A")
el("chimney_stack_width", "ref1", REG["chimney_stack_width"], "chimney stack front-face width", "OBS crop r1_chimney.png", [43, 54], "ridge", "A")
el("rose_flower", "ref1", REG["rose_flower"], "climbing-rose flower diameter (x [removed] at y [removed]; y [removed] at x [removed])", "MEAS profile.py", [11, 19], "facade", "B",
   real=[0.05, 0.10], note="real climbing-rose flowers about 5-10 cm [ASSUMPTION, common horticultural range; check against a cultivar list]")
el("vine_stem", "ref1", REG["vine_stem"], "bare vine/rose stem width (vertical FWHM 3-4 px at x [removed], stem about 25 deg from horizontal)", "MEAS profile.py", [3, 4], "facade", "C",
   bound="upper (blur-limited)", real=[0.005, 0.02])
el("wallbase_bush_leaf", "ref1", REG["wallbase_bush_leaf"], "leaf length at the rim of the bush right of the door", "OBS crop r1_rightbush5x.png", [5, 8], "facade", "C",
   smallest_dim=[2, 3], real=[0.03, 0.08], note="real shrub leaves 3-8 cm [ASSUMPTION]")
el("wallbase_bush_diameter", "ref1", REG["wallbase_bush_diameter"], "bush right of the door: width", "OBS", [135, 145], "facade", "A")
el("lupin_spike_width", "ref1", REG["lupin_spike_width"], "lupin-like flower spike width", "OBS crop r1_lavender.png", [20, 24], "front_of_facade", "A",
   real=[0.05, 0.08], note="stands at the wall base, at most slightly in front: values are upper bounds by up to about 10-20%; real lupin spikes about 5-8 cm wide [ASSUMPTION]")
el("lupin_spike_length", "ref1", REG["lupin_spike_length"], "lupin-like spike visible length (base hidden)", "OBS", [90, 100], "front_of_facade", "A",
   bound="lower (base hidden)", real=[0.2, 0.6])
el("lupin_floret", "ref1", REG["lupin_floret"], "floret (petal chunk) size on the spike", "OBS", [6, 10], "front_of_facade", "B", real=[0.015, 0.02])
el("ground_flower", "ref1", REG["ground_flower"], "pink ground-flower head width (seen obliquely; 8-12 px tall)", "OBS crop r1_petals.png", [15, 25], "front_of_facade", "B",
   smallest_dim=[8, 12], bound="upper (in front of the wall: true size smaller by the unknown depth ratio, about 1.05-1.3)", real=[0.04, 0.08])
el("grass_blade_width", "ref1", REG["grass_blade_width"], "meadow grass blade width", "OBS crop r1_grass.png", [3, 6], "front_of_facade", "C",
   bound="upper (blur-limited and nearer than the wall)", real=[0.003, 0.01], note="real grass blades 3-10 mm [ASSUMPTION; R-VA used 0.5-1 cm]")
el("grass_blade_length", "ref1", REG["grass_blade_length"], "meadow grass blade visible length", "OBS", [30, 60], "front_of_facade", "C", smallest_dim=[3, 6], real=[0.2, 0.6])
# ------------------------------------------------------------------ ref1 trees behind the house (lower bounds)
el("tree_lobe_green", "ref1", REG["tree_lobe_green"], "green tree lobe diameter (circles r 90-100 px, lobes.py)", "OBS lobes.py", [180, 200], "behind_facade", "A", bound="lower")
el("tree_lobe_autumn", "ref1", REG["tree_lobe_autumn"], "autumn tree lobe diameter (lobes.py)", "OBS lobes.py", [196, 200], "behind_facade", "A", bound="lower")
el("bush_orange_diameter", "ref1", REG["bush_orange_diameter"], "large orange bush diameter", "OBS lobes.py", [265, 280], "behind_facade", "A", bound="lower")
el("tree_leaf_green", "ref1", REG["tree_leaf_green"], "leaf length, green tree (lit leaf blobs: median 11.2, IQR 9.2-16.2 px, n 139)", "MEAS leaf_blobs.py bright 6", [9.2, 16.2], "behind_facade", "C",
   smallest_dim=[4.5, 7.5], bound="lower", real=[0.05, 0.10], note="blob = lit core of a leaf; whole leaf >= blob; real deciduous leaves 5-10 cm [ASSUMPTION]")
el("bush_leaf_orange", "ref1", REG["bush_leaf_orange"], "leaf length, orange bush (lit blobs: median 10.5, IQR 7.6-14.1, n 66)", "MEAS leaf_blobs.py bright 6", [7.6, 14.1], "behind_facade", "C",
   smallest_dim=[4.4, 7.2], bound="lower", real=[0.03, 0.08])
el("tree_height_autumn", "ref1", REG["tree_height_autumn"], "autumn tree top (y [removed]) above the wall base (y [removed])", "OBS", [696, 776], "behind_facade_height", "A",
   bound="facade-plane equivalent: lower only if the camera is below the treetop (camera height not measured), otherwise upper")
# ------------------------------------------------------------------ ref4 parapet plane (merlon assumption)
el("merlon_width", "ref4", REG["merlon_width"], "merlon width (dark blocks [removed])", "MEAS profile.py (y=[removed])", [32, 36], "parapet", "A",
   note="defines the ref4 scale by assumption (0.36 DH = 0.756 m), so its metre value is circular")
el("merlon_pitch", "ref4", REG["merlon_pitch"], "merlon pitch (51-55 px)", "MEAS profile.py (y=[removed])", [51, 55], "parapet", "A")
el("crenel_width", "ref4", REG["crenel_width"], "crenel (gap) width", "MEAS profile.py (y=[removed])", [15, 20], "parapet", "A")
el("merlon_height", "ref4", REG["merlon_height"], "merlon face height below its snow cap (y [removed])", "MEAS profile.py (x [removed])", [16, 20], "parapet", "A")
el("snow_cap_merlon", "ref4", REG["snow_cap_merlon"], "snow cap thickness on merlons (FWHM about 6 px)", "MEAS profile.py (x [removed])", [4.5, 7.5], "parapet", "A",
   note="+-1.5 px blur/compression; ADR 0023 section 10 range 5-20 cm")
el("tower_course", "ref4", REG["tower_course"], "tower masonry course pitch (joints 11-14 px apart at x [removed])", "MEAS joints1d.py", [11, 14], "parapet", "A")
el("tower_stone_length", "ref4", REG["tower_stone_length"], "tower stone length (head joints obscured by ivy; read by eye)", "OBS crop r4_tower.png", [25, 45], "parapet", "A")
el("ivy_stem", "ref4", REG["ivy_stem"], "ivy stem width (pale lines)", "OBS crop r4_ivy5x.png", [2, 3], "parapet", "C", bound="upper (blur-limited)", real=[0.005, 0.03])
el("cliff_facet_width", "ref4", REG["cliff_facet_width"], "faceted cliff under the tower: facet widths (about 80-130 px; the ordered list was removed, R-F12)", "OBS enhanced crop r4_cliff_enh.png", [80, 130], "parapet", "B",
   note="cliff face roughly at the tower's depth or nearer; planar facets need section 8 smoothing on slanted planes")
# ------------------------------------------------------------------ scale-free (ref2, ref3, ref4 foliage)
el("r3_leaf", "ref3", REG["r3_leaf"], "leaf length, right tree (lit blobs median 19.0, IQR 15.0-24.5 px, n 53; by eye 20-28 px)", "MEAS leaf_blobs.py bright 10", [15.0, 24.5], "none", "C", smallest_dim=[6.8, 10.1])
el("r3_lobe", "ref3", REG["r3_lobe"], "lit lobe of the right tree (circle r 118)", "OBS lobes.py", [216, 256], "none", "A")
el("r4_lobe", "ref4", REG["r4_lobe"], "snow-frosted lobe (circle r 88)", "OBS lobes.py", [166, 186], "none", "A")
el("r4_leaf", "ref4", REG["r4_leaf"], "leaf-scale dark gaps in the snow lobe (median 7.2, IQR 6.0-9.1 px; leaves by eye 10-14 px)", "MEAS leaf_blobs.py dark 8", [6.0, 14.0], "none", "C")
el("r3_trunk", "ref3", REG["r3_trunk"], "flared trunk: width %d px (y [removed]) to %d px (y [removed])" % (TP["min"], TP["base"]), "MEAS trunk_width.py", [TP["min"], TP["base"]], "none", "A")
el("r2_lancet", "ref2", REG["r2_lancet"], "lancet window height (e.g. [removed])", "OBS crop r2_castle_top.png", [28, 34], "none", "A")

def conv(e):
    lo, hi = e["px"]
    sc = {"facade": M_PX_FACADE, "front_of_facade": M_PX_FACADE, "behind_facade": M_PX_FACADE,
          "behind_facade_height": M_PX_FACADE, "ridge": M_PX_RIDGE, "parapet": M_PX_PARAPET}.get(e["plane"])
    if sc is None:
        return
    m = [lo * sc, hi * sc]
    e["m"] = [round(x, 3) for x in m]
    e["m_DH2.0_2.2"] = [round(lo * sc * 2.0 / 2.1, 3), round(hi * sc * 2.2 / 2.1, 3)]
    if e["plane"] in ("facade", "front_of_facade", "behind_facade", "behind_facade_height", "ridge"):
        e["m_incl_DH_px_error"] = [round(lo * sc * DH_PX / (DH_PX + DH_PX_ERR), 3), round(hi * sc * DH_PX / (DH_PX - DH_PX_ERR), 3)]
    e["DH"] = [round(x / DH_M, 3) for x in m]
    e["voxels"] = {k: [round(x / v, 1) for x in m] for k, v in VOX.items()}
    e["d_max_m"] = {k: [round(x / (8 * t), 1) for x in m] for k, t in THETA.items()}
    # readable beyond the end of LOD 0 (CF-1): "yes" if the whole d_max range lies past it, "no" if
    # none of it does, "partly" otherwise
    e["readable_beyond_lod0"] = {cv: {k: ("yes" if e["d_max_m"][k][0] > end[k] else "no" if e["d_max_m"][k][1] <= end[k] else "partly")
                                      for k in THETA} for cv, end in LOD0_END.items()}
    if e.get("smallest_dim_px"):
        sm = [x * sc for x in e["smallest_dim_px"]]
        e["smallest_dim_m"] = [round(x, 3) for x in sm]
        e["smallest_dim_voxels"] = {k: [round(x / v, 2) for x in sm] for k, v in VOX.items()}
    if e.get("real"):
        r0, r1 = e["real"]
        e["stylisation_factor"] = [round(m[0] / r1, 2), round(m[1] / r0, 2)]

for e in E:
    conv(e)

# ------------------------------------------------------------------ ratios (scale-free)
lobes = load("lobes.json")
ratios = {
 "leaf_over_lobe": {
   "r1_green_tree": {"leaf_px_IQR": [9.2, 16.2], "lobe_px": [180, 200], "ratio": [round(9.2 / 200, 3), round(16.2 / 180, 3)], "tag": "MEAS leaf_blobs.py + OBS lobes.py"},
   "r1_orange_bush": {"leaf_px_IQR": [7.6, 14.1], "lobe_px": [265, 280], "ratio": [round(7.6 / 280, 3), round(14.1 / 265, 3)], "tag": "MEAS + OBS"},
   "r1_wallbase_bush": {"leaf_px": [5, 8], "lobe_px": [135, 145], "ratio": [round(5 / 145, 3), round(8 / 135, 3)], "tag": "OBS"},
   "r3_right_tree": {"leaf_px_IQR": [15.0, 24.5], "lobe_px": [216, 256], "ratio": [round(15 / 256, 3), round(24.5 / 216, 3)], "tag": "MEAS + OBS"},
   "r4_snow_lobe": {"leaf_px": [6.0, 14.0], "lobe_px": [166, 186], "ratio": [round(6 / 186, 3), round(14 / 166, 3)], "tag": "MEAS (gaps) + OBS (leaves)"},
 },
 "leaf_aspect_length_over_width": {"r1_green_bright": [1.56, 2.48], "r1_bush_bright": [1.46, 2.44], "r3_bright": [1.94, 3.01], "r4_dark_gaps": [1.51, 2.10],
                                   "note": "IQR of blob aspect; medians 1.95 / 1.90 / 2.46 / 1.71 [MEAS leaf_blobs.py]"},
 "lobe_over_canopy_width": {"r1_autumn_right": [round(196 / 440, 2), round(200 / 440, 2)], "r4_snow_lobe_tree": [round(166 / 270, 2), round(186 / 270, 2)],
                            "r3_right_tree": "<= 0.34 (canopy wider than the frame: >= 700 px)", "tag": "OBS lobes.py canopy boxes"},
 "lobes_per_canopy": {"r1_green_tree": ">= 2 visible at the top, 3-5 including the occluded lower crown", "r1_autumn_right": "4-6 (2 against the sky, more behind the tower)",
                      "r3_right_tree": "3-6 sub-lobes", "r4_trees": "3-6 per tree", "r2_trees": "1-4 puffs per tree", "tag": "OBS (by eye, low confidence)"},
 "trunk_r3": {"n_trunks": 1, "base_width_px": TP["base"], "width_one_upper_diameter_up_px": TP["one_up"], "flare_base_over_one_diameter_up": round(TP["base"] / TP["one_up"], 2),
              "profile": TRUNK_PROFILE,
              "min_visible_width_px": TP["min"], "base_over_min_width": round(TP["base"] / TP["min"], 2), "visible_height_px": TP["height"],
              "edge_slopes": "left edge near vertical (x [removed]), right edge about %.2f px/px (x [removed])" % TP["right_edge_slope"],
              "surface": "smooth, pale, with vertical grooves (strokes) running into the flare", "branching": "hidden by the canopy",
              "tag": "MEAS trunk_width.py + OBS"},
 "roof": {"courses_down_slope": "13 +- 1 (projected course pitch 18 px, IQR 16-19, uniform ridge to eave) [MEAS roof_tiles.py]",
          "tiles_across_at_eave": "about 31 (eave 920 px / 29.5 px) [DERIVED]", "tiles_across_at_ridge": "about 29 (760 px / 26.5 px) [DERIVED]",
          "tilt_sd_deg_image_plane": 5.4, "tilt_p5_p95_deg": [-9.1, 8.9], "offset_sd_px": 1.72, "offset_sd_over_course_pitch": round(1.72 / 18, 3),
          "width_cv": 0.084, "stagger": "running bond (half-tile stagger) [OBS overlays/r1_tile_joints.png]", "ridge": "plain, no ridge tiles distinguishable [OBS]",
          "cone_over_main_tile_width": [round(39 / 31, 2), round(41 / 28, 2)]},
 "merlons_r4": {"pitch_over_width": [round(51 / 36, 2), round(55 / 32, 2)], "crenel_over_merlon": [round(15 / 36, 2), round(20 / 32, 2)],
                "course_over_merlon_width": [round(11 / 36, 2), round(14 / 32, 2)], "snow_cap_over_merlon_width": [round(4.5 / 36, 3), round(7.5 / 32, 3)],
                "facet_over_merlon_pitch": [round(80 / 55, 2), round(130 / 51, 2)]},
 "castle_r2": {"height_px": 670, "width_px": 590, "spires_and_pinnacles": "8-10", "lit_openings": "about 40-60",
               "lancet_px": "28-34 tall x 8-10 wide", "left_wing_windows": "about 14 on a 215 px facade (two rows), pitch about 30 px",
               "height_over_lancet": [round(670 / 34, 1), round(670 / 28, 1)], "tag": "OBS crops r2_castle*.png; source of ref2 not stated",
               "metres_if_lancet_2.5_to_4_m": [round(670 * 2.5 / 34, 0), round(670 * 4.0 / 28, 0)],
               "assumption": "[ASSUMPTION] a gothic lancet light 2.5-4 m tall; check against a real-world typology source"},
 "pond_r3": {"lily_pad_width_px": "60-100 near y [removed] (foreshortened ellipses, 20-35 px tall)", "cattail_head_px": "10-12 wide x 25-35 tall near y [removed]",
             "pad_over_cattail_head_length": "about 2-3", "rocks": "rounded boulders, no planar facets (contrast with ref4's faceted cliff)", "tag": "OBS crops r3_pond_*.png"},
}

sil = {}
for k in ("r1_green", "r1_green_nogap", "r1_autumn", "r1_bush", "r3_canopy", "r4_far"):
    r = load(f"sil/{k}.json")
    if r:
        sil[k] = {"label": r["label"], "roi": r["roi"], "ref_length_px": r["ref_length_px"], "segmentation": r["segmentation"],
                  "radii": [{x: row[x] for x in ("frac", "px", "L0_px", "E_open", "E_close", "E_oc", "pixel_limited")} for row in r["radii"]],
                  "band_excess_oc": r["band_excess_oc"], "box_dimension": r["box"]["dimension"], "box_r2": r["box"]["r2"]}
sil_notes = {
 "r1_green": "treeline ROI of two or more crowns: a narrow slot between crowns (region [removed]) adds boundary at D/16 (independent-check finding CF-5)",
 "r1_green_nogap": "same ROI with the inter-crown slot ([removed]) set to other: single-crown reading (CF-5)",
 "r1_autumn": "UI overlays (icons [removed] and the version label [removed]) are other (--exclude), not background (CF-11); the junction between its crowns is a wide V that the D/16 closing follows",
 "r4_far": "channel avatar ([removed]) is other (--exclude), not background (CF-11)",
}
for k, v in sil_notes.items():
    if k in sil:
        sil[k]["note"] = v

res = {
 "study": "R-OI form and fidelity of the owner's reference images (2026-12-16)",
 "inputs": {"files": "ref1-ref4.webp (SHA-256 verified against SHA256SUMS)", "caveat": "YouTube-derived captures: re-encoded, chroma-subsampled, display-referred, unknown grading, possibly rescaled; widths under about 6 px are blur-limited upper bounds", "ref2_source": "not stated"},
 "scale": {"DH_px_ref1": DH_PX, "DH_px_err": DH_PX_ERR, "DH_m": DH_M, "DH_m_sensitivity": [2.0, 2.2], "m_per_px_facade": round(M_PX_FACADE, 5),
           "m_per_px_ridge": round(M_PX_RIDGE, 5), "merlon_m_assumed": round(MERLON_M, 3), "m_per_px_parapet_ref4": round(M_PX_PARAPET, 5),
           "DH_m_source": "ADR 0023 rev 3 section 13 default door 2.1 m [ALLOC ADR 0023]; ADR 0024's clearance rules may raise it; ADR 0024 section 7 rule 11 gives no number (clear height comes from the character record, section 13, unset). Every metre value scales linearly with the door default.",
           "theta_mrad": {k: round(v * 1000, 3) for k, v in THETA.items()}, "lod_voxel_m": VOX,
           "lod_extents_m": {"01/05": {"source": "ADR 0020 section 12; vx-lod PROVISIONAL presets (vfov 60 deg, res_y 1440, q = 2 / 1 / 0.5)",
                                       "theta_px_mrad": round(THETA_PX * 1000, 4), "d_k_m_k0_to_k3": D_K,
                                       "rule": "LOD k is used from d_k out to d_{k+1}; LOD 0 also covers [0, d_0]: LOD 0 = [0, d_1], LOD 1 = [d_1, d_2]",
                                       "lod0_end_m": LOD0_END["01/05"]},
                             "02": {"source": "as quoted by ARCHITECTURE section 5.2 TODO (t_hand(0)); not re-derived; convention open (ARCHITECTURE section 11 item 7)",
                                    "lod0_end_m": LOD0_END["02"]}}},
 "elements": E, "ratios": ratios, "silhouette": sil,
 "silhouette_blur_sensitivity": load("sil/blur_sensitivity.json"),
 "silhouette_selftest": load("sil/selftest.json"),
 "silhouette_stairstep_and_corner_calibration": load("sil/stairstep_calib.json"),
 "snow_on_foliage_r4": load("snow_lobe_r4.json"),
 "roof_tiles": {"courses": load("roof_tiles.json"), "joints_summary": (load("tile_joints.json") or {}).get("spacing_all"),
                "jitter": {k: v for k, v in (load("tile_jitter.json") or {}).items() if k != "per_course"}},
 "wall_share": {k: v for k, v in (load("wall_share.json") or {}).items()},
 "leaf_blobs": {os.path.basename(p)[:-5]: {k: load(p)[k] for k in ("roi", "mode", "thr", "length_px", "width_px", "aspect")}
                for p in sorted(os.path.join("leaves", f) for f in os.listdir("leaves") if f.endswith(".json"))},
 "classification_rule": X.CLASSIFICATION_RULE,
 "fidelity_targets_advisory": X.FIDELITY_TARGETS,
 "principles": X.PRINCIPLES,
 "dof_link": X.dof_link(load("sil/blur_sensitivity.json")),
 "gaps": X.GAPS,
 "input_sha256": {l.split()[1]: l.split()[0] for l in open(os.path.join("..", "src", "SHA256SUMS")) if l.strip()},
 "script_sha256": {f: hashlib.sha256(open(f, "rb").read()).hexdigest()
                   for f in ["silhouette.py"] + sorted(os.path.join("scripts", n) for n in os.listdir("scripts") if n.endswith(".py"))},
}
json.dump(res, open(sys.argv[1], "w"), indent=1)
print("elements", len(E))
for e in E:
    if "m" in e:
        print(f'{e["id"]:28s} {e["cls"]} px {e["px"]} m {e["m"]} vox0 {e["voxels"]["LOD0"]} vox1 {e["voxels"]["LOD1"]} vox2 {e["voxels"]["LOD2"]} dmax {e["d_max_m"]} sty {e.get("stylisation_factor")} small {e.get("smallest_dim_voxels", {}).get("LOD0")}')
