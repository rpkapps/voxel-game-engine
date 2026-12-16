"""Scratch views of the reference images with a coordinate grid (native px labels). Output stays in check-colour/view."""
import sys
from PIL import Image, ImageDraw
SRC = '/tmp/claude-0/s/285910156668/scratchpad/refimg/src'
def grid_view(rid, box, scale, out, step=100):
    im = Image.open(f'{SRC}/{rid}.webp').convert('RGB')
    x0, y0, x1, y1 = box
    c = im.crop(box)
    c = c.resize((int((x1 - x0) * scale), int((y1 - y0) * scale)), Image.LANCZOS)
    d = ImageDraw.Draw(c)
    for gx in range((x0 // step + 1) * step, x1, step):
        X = (gx - x0) * scale
        d.line([(X, 0), (X, c.size[1])], fill=(255, 0, 255), width=1)
        d.text((X + 2, 2), str(gx), fill=(255, 255, 0))
    for gy in range((y0 // step + 1) * step, y1, step):
        Y = (gy - y0) * scale
        d.line([(0, Y), (c.size[0], Y)], fill=(255, 0, 255), width=1)
        d.text((2, Y + 2), str(gy), fill=(255, 255, 0))
    c.save(out)
if __name__ == '__main__':
    rid = sys.argv[1]; box = [int(v) for v in sys.argv[2].split(',')]; scale = float(sys.argv[3]); out = sys.argv[4]
    step = int(sys.argv[5]) if len(sys.argv) > 5 else 100
    grid_view(rid, box, scale, out, step)
