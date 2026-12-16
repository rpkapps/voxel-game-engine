"""Hand-picked material patches: mean OKLab L, median chroma C, median hue; draws boxes for checking.
Run: python3 -I patches2.py IN.jpg OUT_overlay.png name=x0,y0,x1,y1 ..."""
import sys, os
import numpy as np
from PIL import Image, ImageDraw
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from artstats import srgb_to_linear, linear_to_oklab
im = Image.open(sys.argv[1]).convert('RGB'); a = np.asarray(im).astype(np.float64) / 255
ov = im.copy(); d = ImageDraw.Draw(ov)
for spec in sys.argv[3:]:
    name, box = spec.split('='); x0, y0, x1, y1 = map(int, box.split(','))
    lab = linear_to_oklab(srgb_to_linear(a[y0:y1, x0:x1]).reshape(-1, 3))
    C = np.hypot(lab[:, 1], lab[:, 2]); h = np.degrees(np.arctan2(lab[:, 2], lab[:, 1])) % 360
    ma, mb = lab[:, 1].mean(), lab[:, 2].mean()
    print(f"{name:12s} L={lab[:,0].mean():.3f} C_med={np.median(C):.3f} hue_of_mean={np.degrees(np.arctan2(mb, ma)) % 360:.0f} C_of_mean={np.hypot(ma, mb):.3f}")
    d.rectangle([x0, y0, x1, y1], outline=(255, 0, 255), width=3); d.text((x0, y0 - 12), name, fill=(255, 0, 255))
ov.save(sys.argv[2])
