"""enhance.py IMG X0 Y0 X1 Y1 SCALE GAIN OUT [GRID]: local-contrast view for reading low-contrast
masonry: luma minus a 31-px box mean, times GAIN, plus 128; nearest zoom with a ruler (crop.py)."""
import sys, os, subprocess
import numpy as np
from PIL import Image
img, x0, y0, x1, y1, s, gain, out = sys.argv[1], *map(int, sys.argv[2:7]), float(sys.argv[7]), sys.argv[8]
g = sys.argv[9] if len(sys.argv) > 9 else "10"
A = np.asarray(Image.open(img).convert("RGB")).astype(float)
Y = A @ np.array([0.2126, 0.7152, 0.0722])
k = 31
p = np.pad(Y, k // 2, mode="edge")
c = np.cumsum(np.cumsum(np.pad(p, ((1, 0), (1, 0))), 0), 1)
m = (c[k:, k:] - c[:-k, k:] - c[k:, :-k] + c[:-k, :-k]) / (k * k)
E = np.clip((Y - m) * gain + 128, 0, 255).astype(np.uint8)
tmp = out + ".tmp.png"
Image.fromarray(E).convert("RGB").save(tmp)
here = os.path.dirname(os.path.abspath(sys.argv[0]))
subprocess.run([sys.executable, "-I", os.path.join(here, "crop.py"), tmp, str(x0), str(y0), str(x1), str(y1), str(s), out, g], check=True)
os.remove(tmp)
