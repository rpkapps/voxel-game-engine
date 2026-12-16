#!/usr/bin/env python3
"""Writes the binary buffers of the hand-made glTF test files next to this script.

Standard library only. Run from anywhere: python3 make_bins.py. The .gltf files are written by
hand; this script only packs their buffers (little-endian, as glTF requires).

* triangle.bin (36 B): 3 FLOAT VEC3 positions (0,0,0), (1,0,0), (0,1.5,0).
* cube.bin (288 B): 8 interleaved vertices of 24 B (POSITION = corner (x, y, z) with
  x = i & 1, y = (i >> 1) & 1, z = (i >> 2) & 1; NORMAL = 0, unused), then 24 u16 indices
  (the four sides x = 0, x = 1, z = 0, z = 1 as two triangles each), then 12 u32 indices (the
  bottom y = 0 and top y = 1).
* quad_u8.bin (54 B): 4 positions (0,0,0), (1,0,0), (1,2,0), (0,2,0), then 6 u8 indices.
* transforms.bin (128 B): 5 records of 16 B (a FLOAT 99 that no accessor reads, then a POSITION
  read with byteStride 16 and accessor byteOffset 4), then 6 u16 indices (two triangles), then 3
  tightly packed positions (a primitive without indices). Coordinates are not dyadic, so the
  f32 values are rounded and the transforms' products are inexact.
"""

import os
import struct

HERE = os.path.dirname(os.path.abspath(__file__))


def quad(a, b, c, d):
    return [a, b, c, a, c, d]


def write(name, data):
    with open(os.path.join(HERE, name), "wb") as f:
        f.write(data)


write("triangle.bin", struct.pack("<9f", 0, 0, 0, 1, 0, 0, 0, 1.5, 0))

cube = b""
for i in range(8):
    cube += struct.pack("<6f", i & 1, (i >> 1) & 1, (i >> 2) & 1, 0, 0, 0)
sides = quad(0, 4, 6, 2) + quad(1, 3, 7, 5) + quad(0, 2, 3, 1) + quad(4, 5, 7, 6)
caps = quad(0, 1, 5, 4) + quad(2, 6, 7, 3)
cube += struct.pack("<24H", *sides) + struct.pack("<12I", *caps)
assert len(cube) == 288
write("cube.bin", cube)

write("quad_u8.bin", struct.pack("<12f", 0, 0, 0, 1, 0, 0, 1, 2, 0, 0, 2, 0) + bytes([0, 1, 2, 0, 2, 3]))

strided = [(0.1, 0.2, 0.3), (1.7, -0.4, 0.9), (0.25, 1.1, -0.6), (-0.8, 0.45, 1.35), (0.6, 0.6, 0.6)]
transforms = b"".join(struct.pack("<4f", 99, *p) for p in strided)
transforms += struct.pack("<6H", 0, 1, 2, 2, 3, 4)
transforms += struct.pack("<9f", 0, 0, 0, 1.5, 0, 0.5, 0.2, 2.2, -0.1)
assert len(transforms) == 128
write("transforms.bin", transforms)
