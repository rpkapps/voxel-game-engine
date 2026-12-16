"""crop.py IN OUT X0 Y0 X1 Y1 SCALE: nearest-neighbour zoom of a region of one of OUR renders."""
import sys
from PIL import Image
a = sys.argv
im = Image.open(a[1]).convert("RGB").crop((int(a[3]), int(a[4]), int(a[5]), int(a[6])))
s = int(a[7])
im.resize((im.width * s, im.height * s), Image.NEAREST).save(a[2])
