#!/usr/bin/env python3
"""Print the report's markdown tables from the JSON outputs (so no number is transcribed by hand).
Usage: python3 -I tables.py OUTDIR"""
import json, os, sys
O = sys.argv[1]
J = lambda n: json.load(open(os.path.join(O, n)))
rs = J('refstats.json'); sh = J('shading.json')
IM = ('ref1', 'ref2', 'ref3', 'ref4')


def f(v, n=4):
    return 'n/a' if v is None else (f'{v:.{n}f}' if isinstance(v, float) else str(v))


print('### T1 statistics at 1920 wide (native in brackets where it differs in the shown precision)\n')
rows = [('Luma p1', 'luma_pct', 'p1', 2), ('Luma p50', 'luma_pct', 'p50', 2), ('Luma p99', 'luma_pct', 'p99', 2),
        ('Chroma p50', 'chroma_pct', 'p50', 4), ('Chroma p99', 'chroma_pct', 'p99', 4)]
print('| Statistic | ' + ' | '.join(IM) + ' |'); print('|---' * 5 + '|')
for name, k1, k2, n in rows:
    cells = []
    for r in IM:
        a = rs['images'][r]['at_1920'][k1][k2]; b = rs['images'][r]['native'][k1][k2]
        cells.append(f(a, n) + ('' if round(a, n) == round(b, n) else f' ({f(b, n)})'))
    print(f'| {name} | ' + ' | '.join(cells) + ' |')
for name, k, n in (('Lit - shadow tercile b', 'lit_minus_shadow_b', 4), ('Fine / global', 'fine_over_global', 4),
                   ('Mid / fine', 'mid_over_fine', 4), ('Best 90 deg hue window', 'hue_window_90', 4),
                   ('Hue window start (deg)', 'hue_window_start_deg', 0), ('Edge sharpness top', 'edge_sharpness_top', 3),
                   ('Edge sharpness bottom', 'edge_sharpness_bottom', 3), ('Focal band index', 'focal_band_index', 0),
                   ('Clipped white share', 'clip_white', 6), ('Clipped black share', 'clip_black', 6),
                   ('Chromatic share (C >= 0.03)', 'chromatic_share', 4)):
    cells = []
    for r in IM:
        a = rs['images'][r]['at_1920'].get(k); b = rs['images'][r]['native'].get(k)
        if isinstance(a, float):
            cells.append(f(a, n) + ('' if b is None or round(a, n) == round(b, n) else f' ({f(b, n)})'))
        else:
            cells.append(f(a))
    print(f'| {name} | ' + ' | '.join(cells) + ' |')
print('| Sharpness by band (top to bottom) | ' + ' | '.join(
    '[' + ', '.join('-' if v is None else f'{v:.2f}' for v in rs['images'][r]['at_1920']['sharpness_by_band']) + ']' for r in IM) + ' |')
print()
print('### T2 band verdicts (1920 values; outside_by > 0 above the band, < 0 below)\n')
print('| Image | Statistic | Value | Band | Inside | Outside by |'); print('|---' * 6 + '|')
for r in IM:
    for k, v in rs['images'][r]['bands'].items():
        print(f"| {r} | {k} | {v['value']} | {v['band']} | {v['inside']} | {v['outside_by']} |")
print()
print('### T3 phase statistics (320 x 180) and warm points (full resolution)\n')
keys = ('L_p50', 'C_p50', 'chromatic_share', 'share_0_60', 'share_60_120', 'share_120_180', 'share_180_240', 'share_240_300',
        'share_300_360', 'warm_share')
print('| Image | phase class | ' + ' | '.join(keys) + ' |'); print('|---' * (len(keys) + 2) + '|')
for r in IM:
    p = rs['images'][r]['phase']
    print(f"| {r} | {', '.join(rs['images'][r]['scene_class']['phase'])} | " + ' | '.join(f(p.get(k)) for k in keys) + ' |')
print()
print('### T4 shading pairs\n')
print('Boxes are in patches.json. Where box variants exist (added after the independent check), the last column gives the '
      'range over the main pair and its variants: shade / lit Y; hue shift (deg). A hue shift is undefined (marked) when '
      'either side has C < 0.01.\n')
print('| Id | Image | Material | Lit L, C, hue | Shade L, C, hue | Shade / lit Y | da | db | C ratio | Hue shift | Range over box variants |')
print('|---' * 11 + '|')
for p in sh['pairs']:
    li, sd = p['lit'], p['shade']
    hs = f"{p['hue_shift_deg']}" + (' (undefined: C < 0.01)' if min(li['C'], sd['C']) < 0.01 else '')
    rg = p.get('range_over_variants')
    rgs = (f"{rg['shade_over_lit_Y'][0]}-{rg['shade_over_lit_Y'][1]}; {rg['hue_shift_deg'][0]} to {rg['hue_shift_deg'][1]} "
           f"({len(p['variants'])} variants)") if rg else '-'
    print(f"| {p['id']} | {p['image']} | {p['material']} | {li['L']:.3f}, {li['C']:.4f}, {li['hue']:.0f} | {sd['L']:.3f}, {sd['C']:.4f}, {sd['hue']:.0f} | "
          f"{p['shade_over_lit_Y']} | {p['da']} | {p['db']} | {p['chroma_ratio']} | {hs} | {rgs} |")
print()
print('### T5 DoF: accepted automatic E1 fits per named region (R = disc radius, px; R/H = R / native height)\n')
for fn in ('dof_agg_f065.json', 'dof_agg_f065_step015.json', 'dof_agg_finfocus.json', 'dof_agg_finfocus_step015.json'):
    if not os.path.exists(os.path.join(O, fn)):
        continue
    a = J(fn)
    print(f"#### {fn} (floors {a['floors']}; min step {a['min_step']})\n")
    print('| Image | Region | Box | n | R p25 / median / p75 | R/H median | R/H p75 |'); print('|---' * 7 + '|')
    for r in IM:
        for k, v in a['images'][r]['named'].items():
            if v['n'] == 0:
                print(f"| {r} | {k} | {v['box']} | 0 | - | - | - |"); continue
            print(f"| {r} | {k} | {v['box']} | {v['n']} | {v['R_p25']} / {v['R_median']} / {v['R_p75']} | {v['R_over_H_median']} | {v['R_over_H_p75']} |")
    print()
    print('| Image | Row-band median R (px), top to bottom | n per band |'); print('|---' * 3 + '|')
    for r in IM:
        b = a['images'][r]['row_bands']
        print(f"| {r} | {[x.get('R_median') for x in b]} | {[x['n'] for x in b]} |")
    print()
print('### T6 hand-picked edges (E1, floor 0)\n')
e = J('edges_floor0.json')
print('| Image | Edge | Kind | sigma_total | R disc | R/H | r2 | line rms | step | Accepted (r2 >= 0.97, line rms <= max(1, 0.35 sigma)) |'); print('|---' * 10 + '|')
for r, items in e['edges'].items():
    for m in items:
        ok = m['r2'] >= 0.97 and m['line_rms_px'] <= max(1.0, 0.35 * m['sigma_total'])
        print(f"| {r} | {m['name']} | {m['kind']} | {m['sigma_total']} | {m['R_disc_fit']} | {m['R_disc_over_H']} | {m['r2']} | {m['line_rms_px']} | {m['step_dL']} | {'yes' if ok else 'no'} |")
print()
cap = J('dof_cap.json')
print('### T7 DoF cap rule per edge-selection variant (dof_cap.json)\n')
print('| Variant | Near-field region medians, min-max (R/H) | Frame cap by the rule | Far/mid max (R/H) | Far default by the rule | Far rule if ref1 background counted |')
print('|---' * 6 + '|')
for v in cap['rule_per_variant']:
    print(f"| {v['variant']} | {v['near_min']}-{v['near_max']} | {v['cap_near']} | {v['far_max']} | {v['cap_far']} | {v['cap_far_if_ref1_background_counted']} |")
print()
print(f"Proposed frame cap (lowest over variants): {cap['proposed_cap_near_over_H']} (range over variants {cap['cap_near_range_over_variants']}); "
      f"far-field default: {cap['proposed_cap_far_over_H']} (range {cap['cap_far_range_over_variants']}). Pooled near-field edges: n {cap['near_field_pooled']['n']}, "
      f"median {cap['near_field_pooled']['median_R_over_H']}; median of region medians {cap['near_field_pooled']['region_medians_median']}. "
      f"Owner sweep points: {cap['owner_sweep_points_over_H']}.\n")
print('### T8 eye-level and builder regions, main variant (in-focus floor, |step| >= 0.15)\n')
print('R sorted in px. Interval: distribution-free order-statistic interval for the median (order statistics k and n+1-k, '
      'coverage = 1 - 2 P(Bin(n, 1/2) <= k-1)). "Not resolved": median R < 2 px, below what E1 resolves. "Floor region": '
      'the image\'s in-focus floor was taken from this region, so its median is near 0 by construction.\n')
print('| Group | Image | Region | Box | n | R sorted (px) | Median R/H | Interval R/H (order stats; coverage) | Flags | Median R/H in the other variants |')
print('|---' * 10 + '|')
for g, rows in cap['groups'].items():
    for r in rows:
        mi = r.get('median_interval')
        ordn = lambda k: f"{k}{'st' if k == 1 else 'nd' if k == 2 else 'rd' if k == 3 else 'th'}"
        ivs = f"{mi['R_over_H'][0]}-{mi['R_over_H'][1]} ({ordn(mi['order_stats'][0])}-{ordn(mi['order_stats'][1])}; {mi['coverage']})" if mi else '-'
        flags = ', '.join(x for x, c in (('not resolved', not r['resolved']), ('floor region', r['sets_in_focus_floor'])) if c) or '-'
        others = ' / '.join(str(v) for k, v in list(r['per_variant_R_over_H_median'].items())[1:])
        print(f"| {g} | {r['image']} | {r['region']} | {r['box']} | {r['n']} | {r['R_sorted_px']} | {r['R_over_H_median']} | {ivs} | {flags} | {others} |")
print()
print('Other variants in order: pipeline floor with |step| >= 0.15; in-focus floor with |step| >= 0.06; pipeline floor with |step| >= 0.06.\n')
print('### T9 thin-lens consequences (dof_cap.json "thin_lens"; r(d)/H = a |1 - s/d|)\n')
tl = cap['thin_lens']
print('| a (far asymptote, R/H) | Cap C (R/H) | Near depth d/s where r reaches C |'); print('|---' * 3 + '|')
for c in tl['cases']:
    print(f"| {c['a_far']} | {c['cap']} | {c['near_depth_fraction_at_cap']} |")
print()
print('| a | Height (px) | 0.5 px as R/H | Focus s / character depth keeping the character <= 0.5 px |'); print('|---' * 4 + '|')
for c in tl['character_focus_tolerance']:
    print(f"| {c['a_far']} | {c['height_px']} | {c['eps_over_H']} | {c['focus_over_character_depth'][0]}-{c['focus_over_character_depth'][1]} |")
print()
print('| a | Height (px) | Far asymptote (px) | Asymptote <= 0.5 px (needed by rev 3 AD-1 (iii) first-person and vista rule, <= 0.5 px at all depths >= 2 m)? | 0.5 px exceeded beyond d / s = |'); print('|---' * 5 + '|')
for c in tl['rev3_first_person_rule_check']:
    print(f"| {c['a_far']} | {c['height_px']} | {c['far_asymptote_px']} | {'yes' if c['meets_0p5px_at_all_depths_beyond_focus'] else 'no'} | {c['depth_beyond_which_0p5px_is_exceeded_over_s']} |")
print()
print('With the focus on the character (s = character depth), the far field reaches these fractions of a: ' +
      '; '.join(f"{k}: {v}" for k, v in tl['far_field_fraction_of_a_with_character_focus'].items()) + '.\n')
print('### T10 threshold and box sensitivity: emitters (ref2), petals (ref1), flakes (ref4)\n')
em = sh['emissive_ref2']['threshold_sensitivity']
print('| Emitters: C min | L min | n | Frame share (%) | Hue of mean (deg) | Warm points (45-100 deg) |'); print('|---' * 6 + '|')
for e_ in em:
    print(f"| {e_['C_min']} | {e_['L_min']} | {e_['n']} | {round(100 * e_['frame_share'], 4)} | {e_['hue_of_mean']} | {e_['warm_points_45_100']} |")
print()
pt = J('petals.json')
print('| Petals: box | Hue lower bound | Lit L min | Shade L max | n lit / n shade | Hue shift (deg) | Shade / lit Y | db |'); print('|---' * 8 + '|')
for v in pt['variants']:
    print(f"| {v['box']} | {v['hue_lo']} | {v['lit_L_min']} | {v['shade_L_max']} | {v['n_lit']} / {v['n_shade']} | {v['hue_shift_deg']} | {v['shade_over_lit_Y']} | {v['db']} |")
print()
fk = J('flakes.json')
print('| Flakes: case | Box | n | Per megapixel | d_eq p10 / p50 / p90 (px) | C median | Hue median |'); print('|---' * 7 + '|')
rows_ = [('main (box from x [removed])', fk)] + [(k, v) for k, v in fk['sensitivity'].items() if isinstance(v, dict)]
for nm, v in rows_:
    print(f"| {nm} | {v['box']} | {v['n_flakes']} | {v['per_megapixel']} | {v['d_eq_p10_p50_p90']} | {v['C_median']} | {v['hue_median']} |")
print(f"\nFirst-version box: {fk['sensitivity']['original_box_left_strip_detections']} of its detections lie at x < [removed].")
