import sys
for i in range(1,6):
    p=f"/tmp/claude-0/s/285910156668/scratchpad/features/extras/check/data/pts_c{i}.csv"
    pts=[int(l.split(',')[0]) for l in open(p) if l.strip()]
    d=[b-a for a,b in zip(pts,pts[1:])]
    print(i, len(pts), "pts sorted:", pts==sorted(pts), "deltas:", sorted(set(d)))
