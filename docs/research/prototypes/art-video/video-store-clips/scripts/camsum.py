"""Summarise camera_cN.txt: frames where global shift > 0.25 px or |zoom| > 0.05 %/frame."""
import re
D = "/tmp/claude-0/s/285910156668/scratchpad/features/extras/data"
for c in range(1, 6):
    rows = []
    for line in open("%s/camera_c%d.txt" % (D, c)).read().splitlines()[1:]:
        a, q, z = line.split("|")
        p = a.split()
        i = int(re.match(r"\s*(\d+)-", a).group(1))
        nums = [float(x) for x in a.split("-", 1)[1].split()[1:]]
        gdx, gdy, pk = nums
        zz = float(z.split()[0])
        rows.append((i, gdx, gdy, pk, zz))
    mv = [r for r in rows if (r[1] ** 2 + r[2] ** 2) ** .5 > 0.25 or abs(r[4]) > 0.05]
    print("clip %d: pairs=%d, moving pairs=%d, sum dx=%.1f dy=%.1f, max |shift|=%.2f px/f, max |zoom|=%.3f %%/f" % (
        c, len(rows), len(mv), sum(r[1] for r in rows), sum(r[2] for r in rows),
        max((r[1] ** 2 + r[2] ** 2) ** .5 for r in rows), max(abs(r[4]) for r in rows)))
    print("   moving:", " ".join("%d(%.1f,%.1f,z%.2f)" % (r[0], r[1], r[2], r[4]) for r in mv))
