#!/usr/bin/env python3
"""Derive the eye-level 'subtle' DoF evidence and the proposed caps from the aggregated fits.
Every number printed is read from the JSON inputs or computed here; the rules are stated in RULE.

Revised after the independent check (check-colour/report.md, CC-1, CC-4, CC-13, CC-14):
- the cap rule is applied to all four edge-selection variants (in-focus or pipeline floor, with or
  without the |step| >= 0.15 silhouette filter); the proposed frame cap is the lowest result, and the
  range over variants is reported;
- each near-field region gets n and a distribution-free order-statistic interval for its median;
- ref4's left bushes are split at y [removed] (lower part: near field; upper part: far/mid field) and
  ref3's top-left canopy ends at y [removed] (dof_agg.py);
- region medians below E1's resolution (about 2 px) are flagged "not resolved", and the regions that
  set each image's in-focus floor are flagged (their medians are near 0 by construction);
- ref1 is classed as a low builder view in every analysis; the far rule is also shown with ref1's
  background counted, for the owner's information;
- thin-lens consequences of keeping the character sharp (AD-1 (iii)) are derived.
Usage: python3 -I dof_cap.py OUTDIR OUT.json"""
import json, math, os, sys
import numpy as np
O = sys.argv[1]
J = lambda n: json.load(open(os.path.join(O, n)))
VARIANTS = [('in-focus floor, |step| >= 0.15 (main)', 'dof_agg_finfocus_step015.json'),
            ('pipeline floor 0.65 px, |step| >= 0.15', 'dof_agg_f065_step015.json'),
            ('in-focus floor, |step| >= 0.06', 'dof_agg_finfocus.json'),
            ('pipeline floor 0.65 px, |step| >= 0.06', 'dof_agg_f065.json')]
AGG = {fn: J(fn) for _, fn in VARIANTS}
MAIN = VARIANTS[0][1]
sh = J('shading.json'); hand = J('edges_floor0.json')
RES_PX = 2.0  # E1 does not resolve R below about 2 px (synthetic validation: true R 0 reads 0.7-1.0 px)
FLOOR_REGIONS = {('ref1', 'house_facade'), ('ref4', 'castle'), ('ref3', 'arch_vista'), ('ref2', 'castle')}
RULE = ('frame cap ("subtle"): per variant, the largest multiple of 0.001 at or below the smallest eye-level near-field '
        'region median; the proposed cap is the lowest over the four variants, so it is at or below every eye-level '
        'near-field region median in every variant. Far-field default: per variant, the largest eye-level far/mid-field '
        'region median rounded to 0.001; the proposal is the largest over variants.')
groups = {
    'eye_level_near_field': [('ref3', 'canopy_top_left'), ('ref3', 'foreground_left_reeds'), ('ref3', 'foreground_bottom'),
                             ('ref4', 'foreground_right_bush'), ('ref4', 'bushes_left_lower')],
    'eye_level_far_mid_field': [('ref3', 'arch_vista'), ('ref4', 'castle'), ('ref4', 'midground_valley'),
                                ('ref4', 'bushes_left_upper')],
    'eye_level_focal_region': [('ref3', 'pond_and_banks')],
    'ref1_low_builder_background': [('ref1', 'background_trees_left'), ('ref1', 'background_trees_right')],
    'ref1_low_builder_focal_region': [('ref1', 'house_facade')],
    'ref2_tilt_shift': [('ref2', 'sky_top_band'), ('ref2', 'trees_bottom'), ('ref2', 'castle')],
}


def binom_cdf(k, n):
    return sum(math.comb(n, i) for i in range(0, k + 1)) / 2 ** n


def median_interval(rs):
    """Distribution-free interval for the median from order statistics (k, n+1-k): the largest k whose
    coverage 1 - 2 P(Bin(n, 1/2) <= k-1) is at least 0.90; k = 1 if none reaches 0.90."""
    n = len(rs)
    if n == 0:
        return None
    best = 1
    for k in range(1, n // 2 + 1):
        if 1 - 2 * binom_cdf(k - 1, n) >= 0.90:
            best = k
    k = best
    return dict(k=k, order_stats=[k, n + 1 - k], R_px=[rs[k - 1], rs[n - k]],
                coverage=round(1 - 2 * binom_cdf(k - 1, n), 4))


res = dict(inputs=[f'{fn} ({nm})' for nm, fn in VARIANTS], rule=RULE, resolution_px=RES_PX,
           floor_regions=sorted('/'.join(x) for x in FLOOR_REGIONS), groups={})
for g, items in groups.items():
    rows = []
    for rid, reg in items:
        H = AGG[MAIN]['images'][rid]['size'][1]
        m = AGG[MAIN]['images'][rid]['named'][reg]
        row = dict(image=rid, region=reg, box=m['box'], n=m['n'], R_median_px=m.get('R_median'), R_p75_px=m.get('R_p75'),
                   R_over_H_median=m.get('R_over_H_median'), R_over_H_p75=m.get('R_over_H_p75'), R_sorted_px=m.get('R_sorted'),
                   resolved=(m.get('R_median') is not None and m['R_median'] >= RES_PX),
                   sets_in_focus_floor=(rid, reg) in FLOOR_REGIONS,
                   per_variant_R_over_H_median={nm: AGG[fn]['images'][rid]['named'][reg].get('R_over_H_median') for nm, fn in VARIANTS},
                   per_variant_n={nm: AGG[fn]['images'][rid]['named'][reg]['n'] for nm, fn in VARIANTS})
        if g == 'eye_level_near_field' and m['n']:
            mi = median_interval(m['R_sorted'])
            mi['R_over_H'] = [round(mi['R_px'][0] / H, 5), round(mi['R_px'][1] / H, 5)]
            row['median_interval'] = mi
        rows.append(row)
    res['groups'][g] = rows

# rule per variant
per_var = []
for nm, fn in VARIANTS:
    near = [AGG[fn]['images'][r]['named'][g]['R_over_H_median'] for r, g in groups['eye_level_near_field']]
    far = [AGG[fn]['images'][r]['named'][g]['R_over_H_median'] for r, g in groups['eye_level_far_mid_field']]
    ref1bg = [AGG[fn]['images'][r]['named'][g]['R_over_H_median'] for r, g in groups['ref1_low_builder_background']]
    per_var.append(dict(variant=nm, file=fn, near_min=min(near), near_max=max(near), far_max=max(far),
                        cap_near=float(np.floor(min(near) * 1000 + 1e-9) / 1000), cap_far=float(round(max(far), 3)),
                        cap_far_if_ref1_background_counted=float(round(max(far + ref1bg), 3))))
res['rule_per_variant'] = per_var
caps = [v['cap_near'] for v in per_var]
res['proposed_cap_near_over_H'] = min(caps)              # frame cap: CoC radius / H anywhere in an eye-level frame
res['cap_near_range_over_variants'] = [min(caps), max(caps)]
res['proposed_cap_far_over_H'] = max(v['cap_far'] for v in per_var)   # far-field default (thin-lens asymptote)
res['cap_far_range_over_variants'] = [min(v['cap_far'] for v in per_var), max(v['cap_far'] for v in per_var)]
res['cap_far_if_ref1_background_counted_range'] = [min(v['cap_far_if_ref1_background_counted'] for v in per_var),
                                                   max(v['cap_far_if_ref1_background_counted'] for v in per_var)]
for name, v in (('near', res['proposed_cap_near_over_H']), ('far', res['proposed_cap_far_over_H'])):
    res[f'proposed_cap_{name}_px'] = {str(h): round(float(v * h), 2) for h in (720, 1080, 1440, 2160)}
res['AD1_iii_0p5px_over_H'] = {str(h): round(0.5 / h, 6) for h in (720, 1080, 1440, 2160)}
# pooled near-field median (main): calibration point for the owner's sweep, not a target
pool = []
for rid, reg in groups['eye_level_near_field']:
    H = AGG[MAIN]['images'][rid]['size'][1]
    pool += [r / H for r in AGG[MAIN]['images'][rid]['named'][reg]['R_sorted']]
res['near_field_pooled'] = dict(n=len(pool), median_R_over_H=round(float(np.median(pool)), 5),
                                region_medians_median=round(float(np.median([r['R_over_H_median'] for r in res['groups']['eye_level_near_field']])), 5))
res['owner_sweep_points_over_H'] = sorted(set([0.002, 0.003, 0.004, round(float(np.median(pool)), 3)]))

# thin-lens consequences (CC-14). r(d)/H = a |1 - s/d|, a = CoC radius / H at infinity (the far asymptote),
# s = focus distance. Near field: r reaches the cap C at d/s = 1 / (1 + C/a). Character at d_c sharp to
# eps = 0.5 px / H needs s/d_c within [1 - eps/a, 1 + eps/a]. Beyond the focus r rises to a: d = 2s gives a/2.
tl = dict(model='thin lens, CoC radius / screen height r(d) = a |1 - s/d|; a = asymptote at infinity; s = focus distance', cases=[])
for a in (0.001, 0.002):
    for C in (0.002, 0.003, 0.004):
        if C <= a:
            continue
        tl['cases'].append(dict(a_far=a, cap=C, near_depth_fraction_at_cap=round(1 / (1 + C / a), 3)))
tl['character_focus_tolerance'] = []
for a in (0.001, 0.002):
    for Hpx in (1080, 2160):
        eps = 0.5 / Hpx
        tl['character_focus_tolerance'].append(dict(a_far=a, height_px=Hpx, eps_over_H=round(eps, 6),
                                                    focus_over_character_depth=[round(1 - eps / a, 3), round(1 + eps / a, 3)]))
tl['far_field_fraction_of_a_with_character_focus'] = {f'd = {k} s': round(1 - 1 / k, 3) for k in (1.5, 2, 4, 10)}
tl['rev3_first_person_rule_check'] = []
for a in (0.001, 0.002):
    for Hpx in (1080, 2160):
        eps = 0.5 / Hpx
        tl['rev3_first_person_rule_check'].append(dict(
            a_far=a, height_px=Hpx, far_asymptote_px=round(a * Hpx, 2),
            meets_0p5px_at_all_depths_beyond_focus=a <= eps,
            depth_beyond_which_0p5px_is_exceeded_over_s=(round(1 / (1 - eps / a), 3) if a > eps else None)))
res['thin_lens'] = tl
# tilt-shift contrast and hand-picked edges
b = sh['bokeh_ref2']
H2 = AGG[MAIN]['images']['ref2']['size'][1]
res['ref2_bokeh'] = dict(n=b['n'], radius_px_p5_p50_p95=[b['radius_px']['p5'], b['radius_px']['p50'], b['radius_px']['p95']],
                         radius_px_max=b['radius_px']['max'], radius_over_H=b['radius_over_H'],
                         radius_max_over_H=round(b['radius_px']['max'] / H2, 4))
res['hand_edges_accepted'] = [dict(image=r, name=m['name'], kind=m['kind'], R_px=m['R_disc_fit'], R_over_H=m['R_disc_over_H'])
                              for r, items in hand['edges'].items() for m in items
                              if m['r2'] >= 0.97 and m['line_rms_px'] <= max(1.0, 0.35 * m['sigma_total'])]
# in-focus band: row bands whose median R <= 2 px with n >= 3 (main run)
inf = {}
for rid, d in AGG[MAIN]['images'].items():
    inf[rid] = [dict(band=i, rows=bd['rows'], R_median=bd.get('R_median'), n=bd['n']) for i, bd in enumerate(d['row_bands'])
                if bd['n'] >= 3 and bd.get('R_median') is not None and bd['R_median'] <= 2.0]
res['in_focus_bands'] = inf
print(json.dumps({k: v for k, v in res.items() if k not in ('groups', 'in_focus_bands')}, indent=1))
for g, rows in res['groups'].items():
    print(g)
    for r in rows:
        print('   ', r['image'], r['region'], 'n', r['n'], 'med', r['R_over_H_median'], 'resolved', r['resolved'],
              'floor', r['sets_in_focus_floor'], r.get('median_interval'), r['per_variant_R_over_H_median'])
json.dump(res, open(sys.argv[2], 'w'), indent=1)
