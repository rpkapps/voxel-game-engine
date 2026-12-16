import sys, numpy as np
from PIL import Image
sys.path.insert(0, '/tmp/claude-0/s/285910156668/scratchpad/timelapse/build/scripts')
from artstats import srgb_to_linear, linear_to_oklab
img = np.asarray(Image.open(sys.argv[1]).convert('RGB')).astype(np.float64) / 255
for spec in sys.argv[2:]:
    name, box = spec.split('=')
    x0, y0, x1, y1 = map(int, box.split(','))
    lab = linear_to_oklab(srgb_to_linear(img[y0:y1, x0:x1]).reshape(-1, 3))
    L, a, b = lab.mean(0); C = np.hypot(lab[:,1], lab[:,2]); h = np.degrees(np.arctan2(lab[:,2], lab[:,1])) % 360
    print(f"{name:10s} L={L:.3f} C_med={np.median(C):.3f} h_med={np.median(h):.0f} h_p10-90={np.percentile(h,10):.0f}-{np.percentile(h,90):.0f}")
