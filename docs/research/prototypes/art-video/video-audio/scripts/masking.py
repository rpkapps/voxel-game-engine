"""Per-onset Bark-band ratio of percussive (transient) to harmonic (sustained, mostly music) energy,
and long-term spectra of SFX-candidate windows vs the harmonic bed.
Usage: python3 -I masking.py <name> <datadir> <sfx clusters comma-separated>"""
import json
import sys

import numpy as np

name, dd, sfxc = sys.argv[1], sys.argv[2], [int(c) for c in sys.argv[3].split(",")]
z = np.load("%s/%s.npz" % (dd, name))
EP = 10 ** (z["EPb"].astype(np.float64) / 10)
EH = 10 ** (z["EHb"].astype(np.float64) / 10)
fb = z["fb"]
d = json.load(open("%s/%s_clustered.json" % (dd, name)))
on = d["onsets"]
edges = [20, 100, 200, 300, 400, 510, 630, 770, 920, 1080, 1270, 1480, 1720, 2000, 2320, 2700, 3150, 3700,
         4400, 5300, 6400, 7700, 9500, 12000, 15500]
bands = [(edges[i], edges[i + 1]) for i in range(len(edges) - 1)]
bidx = [np.where((fb >= a) & (fb < b))[0] for a, b in bands]
bands = [b for b, ix in zip(bands, bidx) if len(ix)]
bidx = [ix for ix in bidx if len(ix)]
nfr = EP.shape[1]
rows = []
for o in on:
    i = o["i"]
    w = slice(max(i - 1, 0), min(i + 5, nfr))
    p = np.array([EP[ix, w].sum() for ix in bidx])
    h = np.array([EH[ix, w].sum() for ix in bidx])
    r = 10 * np.log10((p + 1e-30) / (h + 1e-30))
    k = int(np.argmax(r))
    o["bark_ratio_max_db"] = float(r[k])
    o["bark_ratio_max_band_hz"] = [bands[k][0], bands[k][1]]
    o["bark_bands_ratio_gt_0db"] = int((r > 0).sum())
    o["bark_bands_ratio_gt_6db"] = int((r > 6).sum())
    rows.append(r)
R = np.array(rows)
lab = np.array([o["cluster"] for o in on])
ts = np.array([o["t_attack_s"] for o in on])
print("%s: Bark bands used %d (%d-%d Hz)" % (name, len(bands), bands[0][0], bands[-1][1]))
for c in sorted(set(lab)):
    s = lab == c
    print(" cluster %d (n=%d): per-event max band ratio median %.1f dB (p10 %.1f, p90 %.1f); bands >0 dB median %d of %d; bands >6 dB median %d"
          % (c, s.sum(), np.median(R[s].max(1)), np.percentile(R[s].max(1), 10), np.percentile(R[s].max(1), 90),
             np.median((R[s] > 0).sum(1)), len(bands), np.median((R[s] > 6).sum(1))))
    # where is the event most exposed?
    kk = R[s].argmax(1)
    hist = np.bincount(kk, minlength=len(bands))
    top = np.argsort(hist)[::-1][:4]
    print("   most-exposed bands (count): " + ", ".join("%d-%d Hz (%d)" % (bands[t][0], bands[t][1], hist[t]) for t in top))
    med = np.median(R[s], axis=0)
    print("   median ratio per band: " + " ".join("%d:%+.0f" % (bands[j][0], med[j]) for j in range(len(bands))))
# long-term: harmonic bed spectrum over gameplay vs percussive spectrum in SFX windows
sfx = np.isin(lab, sfxc)
fr = np.zeros(nfr, bool)
for o in np.array(on)[sfx]:
    fr[max(o["i"] - 1, 0):min(o["i"] + 5, nfr)] = True
hb = np.array([EH[ix][:, :].sum() for ix in bidx]) / nfr
ps = np.array([EP[ix][:, fr].sum() for ix in bidx]) / max(fr.sum(), 1)
hs = np.array([EH[ix][:, fr].sum() for ix in bidx]) / max(fr.sum(), 1)
print(" SFX-window frames: %d of %d (%.1f %%)" % (fr.sum(), nfr, 100 * fr.mean()))
print(" band  | perc in SFX windows (dB rel. own max) | harm in same windows | harm bed whole trailer")
pm, hm = 10 * np.log10(ps.max()), 10 * np.log10(hb.max())
for j, b in enumerate(bands):
    print("  %5d-%5d  %6.1f  %6.1f  %6.1f   ratio perc/harm in SFX windows %+5.1f dB" % (
        b[0], b[1], 10 * np.log10(ps[j]) - pm, 10 * np.log10(hs[j]) - pm, 10 * np.log10(hb[j]) - hm,
        10 * np.log10(ps[j] / hs[j])))
json.dump(d, open("%s/%s_clustered.json" % (dd, name), "w"), indent=1)
