"""profile.py IMG axis(x|y) POS A B [W]: print luma Y' (Rec.709 on 8-bit sRGB) and RGB along a
line: axis=x -> along x at row POS for x in [A,B); axis=y -> along y at column POS for y in [A,B).
W = half-width of the averaging band perpendicular to the line (default 1 -> 3 px)."""
import sys
import numpy as np
from PIL import Image
img, ax, pos, a, b = sys.argv[1], sys.argv[2], *map(int, sys.argv[3:6])
w = int(sys.argv[6]) if len(sys.argv) > 6 else 1
A = np.asarray(Image.open(img).convert("RGB")).astype(float)
if ax == "x":
    seg = A[pos - w:pos + w + 1, a:b].mean(0)
else:
    seg = A[a:b, pos - w:pos + w + 1].mean(1)
Y = seg @ np.array([0.2126, 0.7152, 0.0722])
for i, (y, c) in enumerate(zip(Y, seg)):
    print(a + i, round(y, 1), [int(round(v)) for v in c])
