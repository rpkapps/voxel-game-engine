import sys, numpy as np
d = np.load(sys.argv[1])
mad = d['mad']; meanY = d['meanY']; n = mad.size
print("frames with mad<0.3 (near-duplicate):", int((mad[1:] < 0.3).sum()), "of", n-1)
print("black frames meanY<5:", np.nonzero(meanY < 5)[0][[0, -1]] if (meanY < 5).any() else None, int((meanY<5).sum()))
W = 150  # 5 s windows
print("win_t  med_mad p90_mad dup_frac meanY")
for s in range(0, n, W):
    m = mad[max(1, s):s+W]
    print(f"{s/30:6.0f} {np.median(m):6.2f} {np.percentile(m,90):6.2f} {np.mean(m<0.3):5.2f} {meanY[s:s+W].mean():6.1f}")
