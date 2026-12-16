# Independent check of the R-OI form study and the R-OI fidelity prototype

Date 2026-12-16. Cloud container of AGENTS.md §3 (4-core Xeon, no GPU, shared VM; every command
ran under `nice -n 10`, `CARGO_BUILD_JOBS=2`). **No wall-time or timing measurement was taken.**
An agent cannot judge taste: this check never says that any render "looks like" a reference, "is
cozy" or "matches the reference"; it checks numbers, code paths, citations and wording only.

Relayed owner request (the only user voice in this task): "eye-level blur is fine, keep it subtle".

Checked artefacts (none modified):
- Form study `/tmp/claude-0/s/285910156668/scratchpad/refimg/form/report.md`, `results.json`,
  `silhouette.py` (SHA-256 `6a658152…63860b`, as the study states).
- Prototype `/tmp/claude-0/s/285910156668/scratchpad/refimg/proto/report.md` and its sources
  (`src/main.rs`, `counts.rs`, `grid.rs`, `render.rs`, `scripts/memory.py`; hashes match the
  report's prefixes).
- Repository `/home/user/voxel-game-engine` at fe25d17 (read only; `git status` clean before and
  after). The prototype was built against the snapshot at e02129e
  (`/tmp/claude-0/s/285910156668/scratchpad/refimg/snap`, read only; no file newer than the
  prototype's Cargo.toml).
- Inputs `src/ref1..4.webp`: SHA-256 all OK against `SHA256SUMS`.

Everything this check produced is under
`/tmp/claude-0/s/285910156668/scratchpad/refimg/check-form/`. Reference-derived images (decoded
PNGs, crops, overlays) stay there (`png/`, `crops/`, `silref/`); none were copied anywhere else.

Evidence tags: [MEAS R-OI] computed by a script listed in §5; [OBS R-OI] seen in an image (its
region x0,y0,x1,y1 was removed from this copy under ruling R-F12); [INF R-OI] inference; [DERIVED
R-OI] arithmetic shown; [ASSUMPTION R-OI].

## 1. Verdict

**pass_with_findings.** All counts, bytes, memory shares and unit conversions reproduce exactly.
The prototype is deterministic across builds, runs and thread counts, and its traversal agrees
with vx-raycast's reference mode on every ray tested. Most re-measurements agree with the form
study. There are three medium findings:
- CF-1: the LOD0 extent in the form study's readability verdict.
- CF-2: the prototype's silhouette verdicts hold only at one pixel density.
- CF-3: the form study's stair-step calibration confuses px per voxel with voxels per diameter.

The remaining findings are low or nits. No rule violation was found:
- no reference-derived image is in the repository;
- the prototype is not a workspace member;
- neither report makes a timing or taste claim;
- the prototype copies no reference model.

## 2. Findings

| ID | Severity | Claim checked | Problem | Evidence | Fix |
|---|---|---|---|---|---|
| CF-1 | medium | Form §5 readability row (report line 431): "Tiles stay readable past the LOD0 hand-off on every tier (17.2 / 34.4 / 68.8 m under 01/05) … Leaves … partly on LOW under 01/05 (17.2 m). There LOD1 must carry them (class C)". | ADR 0020 §12 defines 01/05's convention: "LOD k is used from d_k out to d_{k+1}, and LOD 0 also covers [0, d_0]". Under that definition LOD0 ends at d_1 = 34.4 / 68.8 / 137.6 m, not at d_0, so LOD1 starts at 34.4 m on LOW. Leaf d_max (12–21 / 18–31 / 23–41 m) then lies inside LOD0 on every tier, and LOD1 never has to carry leaves under 01/05. Tiles (36–40 / 54–59 / 71–79 m) outlast LOD0 only on LOW. The error comes from rev 3 §4 ("On LOW under 01/05, LOD1 starts at 17.2 m"). The prototype's G8 caught it; the form study's gap list (§11) does not include it. The 02 statements were not checked (ARCHITECTURE §11 item 7: convention open). | [DERIVED R-OI] ADR 0020 lines 545–548 (d_k = 0.025·2^k/(q·θ), θ = 60°/1440, q = 2/1/0.5); vx-lod presets; rev 3 line 620; form `results.json` d_max fields (reproduced by `cf_conv.py`, 0 mismatches). | Restate the row with LOD0 = [0, d_1] under 01/05: leaves are inside LOD0 on every tier; tiles pass LOD0 on LOW only. Add a §11 gap mirroring the prototype's G8 (rev 3 §4's "LOD1 starts at 17.2 m" contradicts ADR 0020 §12). |
| CF-2 | medium | Prototype §7, §8 and G5: "Stair-steps … show up in the shading instead"; T0's "silhouette is already smooth, so its gap is shading and normals (O7), not stair-stepped outlines"; G5 "judge O7 on terrace banding in shading, since the outline is already smooth"; §8 "T1 is too smooth at the cluster scale, T2 too rough … The advisory band sits between T1 and T2 at D/32–D/16". | Every silhouette number was measured at one pixel density: a 540-row frame, 1.54 px per voxel. The same view at the MID and HIGH tiers' row counts gives much larger outline excess. Outline stair-steps become visible on T0 at 4.6 px per voxel. The T1 and T2 verdicts against the band change too: at 1080 rows T1 is inside the band at D/32 and just below it at D/16; at 1620 rows T1 is above the band at D/64 and D/32 and inside it at D/16. The prototype's numbers also depend on the supersampling. Still valid: the like-for-like comparison at matched D ≈ 195 px, and "the profile shape differs" (our rise 1.3–1.7× from D/64 to D/16 for T0 at x2 and x3 and for T1 and T2 at all three densities, against 3.7–6.0× for the references; T0 at x1 rises 5.6×, from a near-zero base). | [MEAS R-OI silxout/scale_summary.json]. Same camera, scaled frame (variant reproduces the 540-row PNGs byte for byte). E_oc at D/64, D/32, D/16: (1) x1, 960×540, 1.54 px/voxel, ss 3: T0 0.001 / 0.004 / 0.008; T1 0.092 / 0.115 / 0.138; T2 0.310 / 0.402 / 0.459 (the prototype's table, reproduced). (2) x2, 1920×1080, 3.08 px/voxel, ss 3: T0 0.011 / 0.013 / 0.019; T1 0.218 / 0.263 / 0.290; T2 0.550 / 0.710 / 0.817. (3) x3, 2880×1620, 4.61 px/voxel, ss 2: T0 0.025 / 0.030 / 0.036; T1 0.292 / 0.349 / 0.380; T2 0.703 / 0.878 / 1.009. Supersampling: x1 with ss 2 gives T2 0.243 / 0.301 / 0.341, so ss 2 biases x3 low, not high. [OBS R-OI silxout/zoom/T0_x3_edge.png: 1-voxel steps of about 4–5 px along the T0 outline]. | Label every silhouette number with px per voxel and frame rows. Add rows at the tiers' row counts (1080 and 1440). Restate the T0 and G5 sentences as "at 1.5–2 px per voxel"; at 3–4.6 px per voxel the T0 outline excess is 0.011–0.036, so B-SMOOTH (O7) should judge outlines as well as shading. State the T1 and T2 versus band verdict as specific to the 540-row density. Re-measure the blur kept fractions (G6) at tier resolution (not measured here). |
| CF-3 | medium | Form §3.2 (lines 172–178): "a plain voxel canopy at 4–8 px per voxel already shows a stair-step E of 0.1–0.2 at D/32". §6 O14 (c): "stair-step roughness of the same order (0.1–0.2 at 4–8 px per voxel) mixes in". | The self-test disc has D = 300 px at every density, so 4 and 8 px per voxel mean a disc only 75 and 37.5 voxels across. The test confounds px per voxel with voxels per D. A 3.17 m lobe at 2.5 cm is about 127 voxels across. At 4.6 px per voxel the smooth T0 canopy measures 0.030 at D/32, not 0.1–0.2: 3–6 times lower. So the stair-step baseline that §6 holds against O14 (c) is overstated for 3 m clumps. | [MEAS R-OI] form `sil/selftest.json` `calibration_voxelised_disc_D300`; this check's x2 and x3 T0 rows (CF-2). | Parametrise the calibration by voxels per D and px per voxel separately, or calibrate on a voxelised 127-voxel lobe. Restate §6's (c) bullet with the measured T0 baseline (about 0.01–0.04 at 3–4.6 px per voxel). |
| CF-4 | low | `silhouette.py` usage note: bias about 3%; §3.2 heading "Silhouette roughness (scale-free)". | The 3% bias holds for smooth wavy outlines. For right-angle, voxel-like features, 1+E is 12–14% low: about 1 px is lost per 90° corner to the σ0 = 1 px smoothing. Results are not scale-free once features approach pixel scale; the same noise cloud gives different values at different D. | [MEAS R-OI siltest/siltest.json] (1) Disc: 0 / 0 / 0 (correct). (2) Square, s = 300: 0.003 / 0.012 / 0.023 against 0.007 / 0.014 / 0.028 expected. (3) Comb w6 h12: E 1.57–1.65 against 2.0. (4) Comb w10 h5: E 0.29–0.31 against 0.5. (5) Two-scale sine: 1+E about 2.8% low at r = 20. (6) Cloud: D = 100 gives 0.028 / 0.070 / 0.111; D = 200 gives 0.057 / 0.118 / 0.168; D = 400 gives 0.054 / 0.149 / 0.203. | Document the corner bias. Call the metric "scale-free for features ≥ several px" and keep the rule of matched px per D, which the study already states in §10. |
| CF-5 | low | Form §3.2: r1_green 0.063 / 0.224 / 0.377 is "near-canopy" leaf roughness; §7 band 0.30–0.45 at D/16; the references "rise 3.7–6.0×". | The r1_green ROI is a treeline of two or more crowns. The notch between crowns adds boundary at D/16. Excluding it lowers D/16 by 28% and the rise to 4.7×. The prototype's conclusion (our profile is flatter) survives. | [MEAS R-OI silref/r1_green_nogap.json: 0.058 / 0.205 / 0.273 with region [removed] set to "other"]; [OBS R-OI silref/r1_green.png]. | Mark r1_green as a multi-crown ROI, or add a single-crown ROI. Widen or footnote the band's D/16 upper part. |
| CF-6 | low | Form §2: "ADR 0023 §13 / ADR 0024 §7 rule 11 give a default door of 2.1 m". | Only ADR 0023 rev 3 §13 gives 2.1 m (as a default that "ADR 0024's clearance rules may raise"). ADR 0024 §7 rule 11 gives no number: clear height comes from the character record (§13), which is unset. | [OBS R-OI] ADR 0024 rev 3 §7 rule 11 and §13 text. | Cite ADR 0023 §13 alone. State that every metre value scales with the door default and changes if the character record raises it. |
| CF-7 | low | Form gap 9: "update AD-1 (iii)/(iv) to match". Prototype G6 cites AD-1 (iii) only. | Under the owner's ruling the eye-level DoF stays untilted, so AD-1 (iv) (tilt 0 outside the builder view) needs no change. AD-12's first-person clause does conflict, and neither study names it. The committed interim note in ADR 0023 (lines 476–479 and 638–639) overrides AD-1 (iii)'s and AD-12's first-person limits and keeps AD-1 (iv). Both proposals are otherwise consistent with "eye-level blur is fine, keep it subtle": untilted, capped, character in focus. | [OBS R-OI] `results.json` `gaps[8]`; proto report line 438; `/home/user/voxel-game-engine/docs/adr/0023-art-direction.md` lines 467, 476–479, 638–639. | Gap 9: "update AD-1 (iii) and AD-12; AD-1 (iv) unchanged". G6: add AD-12. |
| CF-8 | low | Form §2 and §5: heights of trees behind the facade "are lower bounds". | Projecting to the facade plane underestimates height only if the camera is below the object's top: H_est = ρH + (1−ρ)h_cam with ρ < 1. A camera above the treetop makes it an overestimate. Leaf and lobe sizes are true lower bounds, since they are widths in a plane behind the facade. | [DERIVED R-OI] pinhole projection. | State the condition (camera height below the treetop, plausible from the facade's perspective but not measured), or give a two-sided range. |
| CF-9 | low | Prototype §7: D = 195 px "matched" to the references. | 195 px is the nominal lobe diameter at the canopy-centre plane. The front lobes are nearer: apparent lobes in the T0 silhouette render are about 205–260 px, so the radii in px are slightly small relative to the visible lobes. Small effect; the match is approximate. | [OBS R-OI run1/tree_T0_sil_lod0.png lobes]; renders.json focus distance 7.601 m. | Say "nominal D at the canopy centre (apparent 205–260 px)". |
| CF-10 | low | Form gap 6: trunk flare band 1.3–1.5. | The band rests on one trunk (ref3), measured once. That trunk tapers continuously (about 3.5× over about 1.1 base widths) rather than having a discrete flare. | [MEAS R-OI] this check: base [removed] px at y = [removed], [removed] px one upper diameter up, so 1.38 (the study's value reproduced); narrowest [removed] px. | Label the band as n = 1 and describe the taper profile. |
| CF-11 | nit | Form §3.2 r1_autumn ROI. | The "v1.7.12a" label was forced to background with `--set-bg`, which makes an artificial straight edge. Treating it as "other" changes the values by at most 0.02. | [MEAS R-OI silref/r1_autumn_labelother.json: 0.094 / 0.223 / 0.363 against 0.103 / 0.222 / 0.384]. | Use "other" (`--exclude`) for overlays such as UI text. |
| CF-12 | nit | Prototype line 203 "0.68–0.94×"; G9 "ADR 0020 does not allow brick sharing"; form §6 "leaves (length ≥ 6–11 …)". | The ring growth computes to 0.674–0.942, so the low end rounds to 0.67. On brick sharing, the body text (lines 215–219) is exact: serialised blobs reject repeated brick_ids and no sharing rule exists. G9's "does not allow" is too strong for the GPU pool, where sharing is undefined rather than forbidden. On leaf lengths, the bush leaf measures 5.0–9.2 voxels, so "≥ 6–11" does not cover it. | [DERIVED R-OI cf_mem.py]; ADR 0020 §4; `results.json` `bush_leaf_orange`. | "0.67–0.94×"; "ADR 0020 defines no brick sharing (serialised blobs reject it)"; "length ≥ 5–11". |

## 3. Verdict per claim checked

### 3.1 Form study (34 claims)

| # | Claim | Verdict | Evidence |
|---|---|---|---|
| F-01 | Input SHA-256 values | confirmed | `sha256sum -c` OK, 4 files |
| F-02 | DH = 128.5 ± 3 px (ref1 door clear height) | confirmed | apex y ≈ [removed], threshold y ≈ [removed] → 128 ± 2 px [MEAS cf_prof.py] |
| F-03 | Door leaf 86 px, frame 100 px | partly | leaf 78–84 px, frame about 100–106 px [MEAS cf_prof.py]; my leaf is a little narrower |
| F-04 | Roof courses 18 px, 13 ± 1 courses | confirmed | autocorrelation peak 16–19 px; about 13 courses over y [removed] [MEAS cf_period.py] |
| F-05 | Eave tile pitch 28–31 px, ridge 26 px | confirmed | 28.4–29.1 px eave, about 26 px ridge [MEAS cf_period.py] |
| F-06 | String course 13–15 px tall at 1.96 DH | confirmed | 13–14 px; top y ≈ [removed] → 1.957 DH [MEAS cf_prof.py] |
| F-07 | Left quoins: 8, heights 29–59 px | confirmed | 8–9 quoins, 30–57 px [MEAS cf_prof.py; OBS crops] |
| F-08 | Chimney courses 16–24 px | confirmed | 16–28 px, autocorrelation 22.3 px, 2 stones per course [MEAS] |
| F-09 | ref4 merlons 32–36 px, pitch 51–55, crenels 15–20 | confirmed | 32–36 / 51–54 / 17–20 px [MEAS cf_prof.py] |
| F-10 | Snow cap 4.5–7.5 px | confirmed where measurable | FWHM about 5.1 px at x = [removed]; elsewhere the bright background makes it ambiguous |
| F-11 | Trunk flare 1.38 | confirmed (value); see CF-10 | [removed] → [removed] px [MEAS] |
| F-12 | Leaf length and aspect (r1 green tree 11.2 px, aspect 1.95; r1 bush 10.5, 1.90; ref3 19.0) | confirmed within about ±25% | independent LoG method: 12.1 (8.1–17.3) and 1.96; 12.9 and 2.11; 15.0 (10.8–21.1) [MEAS cf_logscale.py] |
| F-13 | Autumn lobes about 200 px, 4–6 per canopy | confirmed (size); count 3–5 visible | trunks hidden: one tree or several uncertain [OBS] |
| F-14 | ref4 cliff facets 80–130 px | partly | 80–170 px by eye; the upper end may be larger [OBS crops] |
| F-15 | Metres, DH, LOD0/1/2 voxels and d_max LOW/MID/HIGH for all 42 metric elements | confirmed | 336 values, 0 mismatches [MEAS cf_conv.py]; parapet plane uses the ref4 scale 0.756 m / 34 px |
| F-16 | θ = 1.604 / 1.069 / 0.802 mrad and d_max = s/(8θ) as in ADR 0023 rev 3 §4 | confirmed | [DERIVED] 2·tan 30° / H |
| F-17 | DH metres cited to ADR 0023 §13 and ADR 0024 §7 rule 11 | partly wrong | CF-6 |
| F-18 | Readability against the LOD0 hand-off (line 431) | wrong under ADR 0020 §12 | CF-1 |
| F-19 | A/B/C classes follow the stated rule (A ≥ 4 voxels; C < 2 in some dimension) | confirmed (nit) | all 42 rows checked against LOD0 sizes; vine and ivy stems are C on the study's real-width estimate (0.2–1.2 voxels; displayed ≤ 1.8–2.7 is an upper bound); nit in CF-12 |
| F-20 | LOD consequences (plates and aligned poles persist and double; isolated voxels vanish; diagonal lines break; joints vanish when the mortar id is larger) | confirmed | ADR 0020 §9 (≥ 2 of 8; majority, ties to the smallest id); ADR 0023 §8 item 3 bands; the prototype's LOD1/LOD2 recounts agree |
| F-21 | LOD1 and LOD2 sizes in §6's table | confirmed | e.g. tiles 18.3–20.3 → 9.2–10.2 → 4.6–5.1; tower courses 9.8–12.5 → 2.45–3.1 [DERIVED] |
| F-22 | silhouette.py reproduces r1_green 0.063 / 0.224 / 0.377 | confirmed | 0.0627 / 0.2241 / 0.3773 [MEAS] |
| F-23 | Disc gives E = 0 | confirmed | 0 / 0 / 0 [MEAS siltest] |
| F-24 | Bias about 3% | partly | true for smooth outlines; 12–14% for right angles (CF-4) |
| F-25 | "Scale-free" | partly | CF-4 |
| F-26 | r1_green is near-canopy leaf roughness; band and 3.7–6.0× rise | partly | CF-5 |
| F-27 | r1_autumn ROI | minor issue | CF-11 |
| F-28 | Stair-step calibration ("0.1–0.2 at 4–8 px per voxel") | wrong for 3 m lobes | CF-3 |
| F-29 | Overlays segment the canopy correctly | confirmed | [OBS silref/r1_green.png, r1_autumn.png] |
| F-30 | Gap 9 DoF (AD-1 (iii)/(iv)) | partly | CF-7 |
| F-31 | Tree heights behind the facade are lower bounds | conditional | CF-8 |
| F-32 | No timing claims | confirmed | grep: only "No wall-time measurement was taken" (line 700) |
| F-33 | No taste claims | confirmed | grep: only the disclaimer (line 28) |
| F-34 | No reference-derived image in the repository | confirmed | `git ls-files`: the only image files are the 85 vx-image PNG test fixtures; no untracked or ignored images; no doc names `refimg` |

### 3.2 Prototype (28 claims)

| # | Claim | Verdict | Evidence |
|---|---|---|---|
| P-01 | Builds from its sources | confirmed | exact copy in `protocopy/`, `cargo +1.97.0 build --release --offline --locked`, exit 0 (2 dead-code warnings) |
| P-02 | Run output reproducible | confirmed | counts.json, generators.json, renders.json and manifest.json byte-identical to theirs (`cmp`) |
| P-03 | Determinism of renders across builds and runs | confirmed | all 40 PNG SHA-256 values identical to theirs and to `determinism/png_sha256_run1.txt` |
| P-04 | Independent of thread count | confirmed | my `--threads 1` run (`run2_t1/`) against the default 2 threads: all 4 JSON files and 40 PNGs identical |
| P-05 | Voxel, surface, brick, palette and byte counts (18 dumps: ROOF and WALL p0/p1/p2/lod1/lod2, T0 p0/lod1, T1 p0/p1/lod1/lod2, T2 p0/lod2) | confirmed | independent counter written from the ADR 0020 text, run on raw u16 grids from the dump variant; every field equal [MEAS recount/*.json] |
| P-06 | Report tables match counts.json | confirmed | e.g. +96% / +128%; 99.7% / 99.9% of payload bricks ≤ 4 materials; dedup 4.2% / 1.2% / 1.0%, roof 23–36%, wall 72–90%; leaf growth ×2.157 / 3.968 and ×2.202 / 4.401; tint drift values; nit in CF-12 |
| P-07 | B8P accounting follows ADR 0020 §3 and §4 | confirmed | u32 header; 64 B occupancy omitted when full; u16 palette padded to 4 B; 0/1/2/4/8-bit index; inline uniform bricks; 16 B header + 128 B masks + 8 B per brick, padded to 16 B; payloads padded to 16 B; 8 B entries |
| P-08 | LOD1 and LOD2 grids follow ADR 0020 §9 | confirmed | recount of the lod1 and lod2 dumps equal; LOD grids built outside VoxelWorld (ADR 0020 §10 panics on lod > 0, as the report says) |
| P-09 | Renders use vx-raycast's exact traversal | confirmed | `render.rs` calls `vx_raycast::cast` (mode B); face normal from `face` = 2a + (step < 0); mode B against `cast_reference` (mode V): 0 mismatches on 11 views × 518,400 rays (trees eye20 T0 LOD0, T1 and T2 LOD0/1/2; roof and wall at 3 m and 10 m) [MEAS modecmp/*.log] |
| P-10 | Ring sizes R = 24 / 45 / 88 and memory shares | confirmed | independent `cf_mem.py` from ADR 0020 §12: trees per ring 123 / 492 / 1967 …; T0 26.3 / 34.0 / 41.1%; T1 46.5 / 60.2 / 72.9%; T2 51.3 / 66.4 / 80.4%; 5.59 / 10.96 / 12.72 B per column |
| P-11 | Pools and caps cited | confirmed | ARCHITECTURE §8.3 VRAM 0.60 / 1.60 / 5.0 GB and RAM 0.6 / 1.5 / 4.0 GB; ACCEPTANCE ME-3 ≤ 3.0 B per surface voxel and ≤ 16 B per column |
| P-12 | d0-disc comparison (18.6 / 74 / 297 trees; 2.7 / 4.1 / 5.2%; 6.6 / 5.7 / 5.4×) | confirmed | [DERIVED cf_mem.py] |
| P-13 | Brick sharing not provided by ADR 0020 | confirmed (body); nit (G9 wording) | ADR 0020 §4 rejects repeated brick_ids; brick_ref exists for copy-on-write; CF-12 |
| P-14 | Render observations (§6) | confirmed | all 20 renders and 20 masks viewed (`sheets/A–D.png`, `sheets/masks.png`, sil views, zooms). Confirmed observations: T0 terrace rings; T1 and T2 breakup and T2 card strokes; roof striping, dark head slots and sawtooth edge; quoins, peel and the isolated dark stone (wall_3m 695,168,718,222; wall_10m); LOD2 blocks and merged branch arms; dark shadowed undersides. Masks classify foliage, other and sky as stated |
| P-15 | Silhouette table values (x1) | confirmed | re-run of silhouette.py on run1 PNGs: 0.0014 / 0.004 / 0.0079; 0.0921 / 0.1149 / 0.1378; 0.3101 / 0.4022 / 0.4591 |
| P-16 | "Stair-steps … in shading, not outlines"; T0 "silhouette already smooth"; G5 | overreach | CF-2 |
| P-17 | T1 "too smooth", T2 "too rough", band between them | holds at 540 rows only | CF-2 |
| P-18 | Our roughness profile is flatter than the references' | confirmed at all three densities | rise D/64→D/16: T0 at x1 5.6× (near-zero base), then 1.74× and 1.47×; T1 1.50× / 1.33× / 1.30×; T2 1.48× / 1.49× / 1.44×; references 3.7–6.0× (4.7× for r1_green without the notch) |
| P-19 | D = 195 px matched | approximate | CF-9 |
| P-20 | G8 LOD ranges per ADR 0020 §12 | confirmed | CF-1 evidence |
| P-21 | ADR citations | confirmed | ADR 0005 dedup row and foliage 1.72 B per surface voxel; ADR 0007 O2 default "clipmap LOD bricks in the B8P format … at every level"; ADR 0023 §7 / C1 ≤ 4 materials per brick; ADR 0024 §7 rules 4, 5, 10; ADR 0023 §8 items 1 / 3 / 6 / 7; AD-13 (vii); ADR 0020 §10 panic |
| P-22 | Material ids sit in §8 item 3's bands | confirmed | leaves 4100–4102, core 4110, bark 4120: all in the piece band 4096–61439 |
| P-23 | Leaf cards are flagged against §9's "coarse foliage material" principle | confirmed | G1 proposes (c) with cards as a rev-4 candidate; B-VEG decides |
| P-24 | Not a workspace member | confirmed | its Cargo.toml has its own `[workspace]` and path dependencies into the snapshot; the repository's workspace members are `crates/*` |
| P-25 | No copied reference model | confirmed | generators are procedural (seeded lobes, cards, tile and stone lattices); no reference image or mesh is read by the sources |
| P-26 | No timings | confirmed | grep finds none; the report states it |
| P-27 | No taste claims | confirmed | only the disclaimer (line 10) and "for the owner" |
| P-28 | G6 DoF proposal and the owner's "eye-level blur is fine, keep it subtle" | consistent (AD-12 omitted) | untilted, capped, off the character; CF-7 |

Checked: 62 claims (34 form, 28 prototype).

## 4. Scale test of the prototype's silhouettes (new data for CF-2 and CF-3)

The dump variant (`protodump/`) is the prototype with three additions:
- a grid dump;
- a ray-by-ray mode comparison;
- `VXCHECK_SILSCALE=k`, which multiplies the silhouette view's width and height by k.

Nothing else changes: the camera, the 60° vfov, the world and the shading are the same. At k = 1
it reproduces the prototype's three silhouette PNGs and masks byte for byte [MEAS cmp].

| Frame | px per voxel | ss | T0 E_oc | T1 E_oc | T2 E_oc |
|---|---|---|---|---|---|
| 960×540 (prototype) | 1.54 | 3 | 0.001 / 0.004 / 0.008 | 0.092 / 0.115 / 0.138 | 0.310 / 0.402 / 0.459 |
| 960×540 | 1.54 | 2 | 0.002 / 0.004 / 0.009 | 0.092 / 0.116 / 0.135 | 0.243 / 0.301 / 0.341 |
| 1920×1080 (the MID tier's rows) | 3.08 | 3 | 0.011 / 0.013 / 0.019 | 0.218 / 0.263 / 0.290 | 0.550 / 0.710 / 0.817 |
| 2880×1620 (above HIGH's 1440) | 4.61 | 2 | 0.025 / 0.030 / 0.036 | 0.292 / 0.349 / 0.380 | 0.703 / 0.878 / 1.009 |

Radii are D/64, D/32 and D/16 with D = 195k px. No radius is pixel-limited. The 1440-row HIGH case
lies between the last two rows (4.1 px per voxel at 7.6 m) [DERIVED]. No reference measurement
exists at D = 390–585 px, so these rows do not replace the matched-D comparison. They show that our
numbers, and the T0 "smooth outline" reading, depend on the frame's pixel density.

## 5. Commands

All commands ran from `/tmp/claude-0/s/285910156668/scratchpad/refimg/check-form` under
`nice -n 10`, with `CARGO_TARGET_DIR=.../check-form/target` and `CARGO_BUILD_JOBS=2`. Python ran as
`python3 -I` with scripts in `scripts/`. No interpreter or build tool ran from inside an input
directory.

```
cargo +1.97.0 build --release --offline --locked --manifest-path protocopy/Cargo.toml   # and protodump/
./target/release/vxproto-fidelity run1                       # defaults --threads 2 --ss 3
./target/release/vxproto-fidelity run2_t1 --threads 1
cmp run1/{counts,generators,renders,manifest}.json <theirs>; sha256sum run1/*.png  (r1.sha, r2.sha)
VXCHECK_DUMP=$PWD/dump VXCHECK_ONLY=<the 18 names of P-05> ./target/release/vxproto-dump dumprun --no-render
python3 -I scripts/cf_b8p.py dump/<name> --json recount/<name>.json                    # 18 dumps
VXCHECK_MODECMP=1 ./target/release/vxproto-dump modecmp --ss 1 --only eye20          # modecmp/trees.log
VXCHECK_MODECMP=1 ./target/release/vxproto-dump modecmp --skip-trees --ss 1          # modecmp/models.log
python3 -I scripts/cf_mem.py run1/counts.json; python3 -I scripts/cf_conv.py ../form/results.json
python3 -I scripts/cf_siltest.py /…/form/silhouette.py siltest
./target/release/vxproto-dump silx1 --only sil                                       # byte-identical to run1
VXCHECK_SILSCALE=2 ./target/release/vxproto-dump silx2 --only sil
VXCHECK_SILSCALE=3 ./target/release/vxproto-dump silx3 --only sil --ss 2
./target/release/vxproto-dump silx1ss2 --only sil --ss 2
python3 -I /…/form/silhouette.py silx{2,3}/tree_T*_sil_lod0_x{2,3}.png --roi 0 0 W H --mask <mask> \
    --ref-length 390|585 --radii 0.015625,0.03125,0.0625 --json silxout/T*_x*.json   # scale_summary.json
python3 -I scripts/cf_crop.py silx3/tree_T0_sil_lod0_x3.png silxout/zoom/T0_x3_edge.png 720 660 960 900 3
python3 -I scripts/cf_prof.py | cf_period.py | cf_logscale.py | cf_crop.py   (re-measurements, png/ and crops/)
git -C /home/user/voxel-game-engine status --porcelain; git ls-files | grep -iE '\.(webp|png|jpe?g|gif|bmp)$'
```

## 6. Not checked

- Timing of anything: not measured, by rule.
- GPU behaviour: the prototype is CPU only.
- The 02 hand-off convention's LOD extents (ARCHITECTURE §11 item 7: open).
- The blur kept fractions at the tiers' resolutions.
- The colour study's R/H figures, which belong to another study.
- Whether any variant reads as hand-crafted or close to the references: the owner's call.
