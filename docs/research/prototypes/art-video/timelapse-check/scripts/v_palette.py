"""Per-phase OKLab statistics on 320x180 frames every 0.5 s (own OKLab implementation, Ottosson 2020 matrices).
Chromatic: C >= 0.03. Hue bins of 30 deg over chromatic pixels (pixel-weighted, all frames pooled).
Warm-light share per frame: L >= 0.55, C >= 0.05, hue 45-100 deg (same thresholds as the build report).
usage: python3 -I v_palette.py data/rgb320_half.raw data/cuts.json data/palette.json"""
import sys, json
import numpy as np
fr = np.memmap(sys.argv[1], dtype=np.uint8, mode='r').reshape(-1, 180, 320, 3)
cuts = json.load(open(sys.argv[2]))
def oklab(rgb8):
    c = rgb8.astype(np.float32) / 255
    lin = np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)
    r, g, b = lin[..., 0], lin[..., 1], lin[..., 2]
    l = np.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b)
    m = np.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b)
    s = np.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b)
    L = 0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s
    A = 1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s
    B = 0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s
    return L, A, B
dips = cuts['dips_start_end_minluma']
def in_dip(t):
    return any(a - 0.5 <= t <= b + 0.5 for a, b, _ in dips)
phases = {'build': (0.5, 331.4), 'W1_day': (332.0, 614.5), 'W2_dusk': (616.3, 669.4), 'W3_night': (670.9, 789.0)}
res = {}
for name, (t0, t1) in phases.items():
    Ls, Cs, hist, warm = [], [], np.zeros(12), []
    j0, j1 = int(np.ceil(t0 * 2)), int(t1 * 2)
    for j in range(j0, j1 + 1, 2):
        if in_dip(j / 2):
            continue
        L, A, B = oklab(np.asarray(fr[j]))
        C = np.hypot(A, B); H = np.degrees(np.arctan2(B, A)) % 360
        Ls.append(np.median(L)); Cs.append(np.median(C))
        ch = C >= 0.03
        hist += np.histogram(H[ch], bins=np.arange(0, 361, 30))[0]
        warm.append(((L >= 0.55) & (C >= 0.05) & (H >= 45) & (H <= 100)).mean())
    hs = hist / hist.sum()
    res[name] = {'n_frames': len(Ls), 'L_p50_of_frame_medians': float(np.median(Ls)), 'C_p50_of_frame_medians': float(np.median(Cs)),
                 'hue_share_30deg_bins': [round(float(v), 3) for v in hs],
                 'share_300_360': round(float(hs[10] + hs[11]), 3), 'share_240_300': round(float(hs[8] + hs[9]), 3),
                 'warm_share_median_pct': round(float(np.median(warm)) * 100, 4), 'warm_share_p90_pct': round(float(np.percentile(warm, 90)) * 100, 4)}
    print(name, res[name], flush=True)
json.dump(res, open(sys.argv[3], 'w'), indent=1)
