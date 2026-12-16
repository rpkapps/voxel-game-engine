import json, sys
S = json.load(open('/tmp/claude-0/s/285910156668/scratchpad/refimg/colour/out/refstats.json'))
M = json.load(open('/tmp/claude-0/s/285910156668/scratchpad/refimg/check-colour/out/indep.json'))
def theirs(s):
    return dict(luma_p1=s['luma_pct']['p1'], luma_p50=s['luma_pct']['p50'], luma_p99=s['luma_pct']['p99'],
                chroma_p50=s['chroma_pct']['p50'], chroma_p99=s['chroma_pct']['p99'], chromatic_share=s['chromatic_share'],
                hue_window_90=s['hue_window_90'], hue_window_start=s['hue_window_start_deg'],
                lit_minus_shadow_b=s['lit_minus_shadow_b'], fine_over_global=s['fine_over_global'],
                mid_over_fine=s['mid_over_fine'], clip_white=s['clip_white'])
rows = []
for rid in ('ref1', 'ref2', 'ref3', 'ref4'):
    for res in ('native', 'at_1920'):
        t = theirs(S['images'][rid][res]); m = M['images'][rid][res]
        for k in t:
            rows.append((rid, res, k, t[k], round(m[k], 4), round(m[k] - t[k], 5)))
    tp = S['images'][rid]['phase']; mp = M['images'][rid]['phase']
    for k in ('L_p50', 'C_p50', 'warm_share'):
        rows.append((rid, 'phase', k, tp[k], round(mp[k], 4), round(mp[k] - tp[k], 5)))
    for k in ('180_240', '240_300'):
        rows.append((rid, 'phase', 'share_' + k, tp['share_' + k], round(mp['shares'][k], 4), round(mp['shares'][k] - tp['share_' + k], 5)))
    rows.append((rid, '1920', 'masked_share', S['images'][rid]['masked_share_1920'], round(M['images'][rid]['masked_share_1920'], 4), None))
for r in rows:
    print('%-5s %-8s %-20s %-10s %-10s %s' % r)
