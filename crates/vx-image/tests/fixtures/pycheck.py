#!/usr/bin/env python3
"""Independent checker used by vx-image's optional cross-check tests (tests/python_crosscheck.rs).

Standard library only. Two batch commands, each reading records from a binary input file and
writing one result line per record to an output file:

  zlib  <in> <out>   records: [u8 mode][u32le len][bytes]; mode 0 = zlib stream, 1 = raw deflate.
                     Decompressed with CPython's zlib (decompressobj, so trailing bytes are
                     allowed and reported). Line: "ok <len> <crc32 hex> <consumed>" or "err".
                     A stream that ends before its end marker counts as "err".
  png   <in> <out>   records: [u32le len][bytes]. Decoded by the small PNG decoder below
                     (written from the PNG specification; zlib only for inflate and CRC).
                     Line: "ok <w> <h> <color_type> <depth> <interlace> <n_samples> <crc32 hex>"
                     where the CRC is over the samples in full-image order as uint16 LE,
                     or "err <reason>".
"""

import struct
import sys
import zlib

ADAM7 = [(0, 0, 8, 8), (4, 0, 8, 8), (0, 4, 4, 8), (2, 0, 4, 4), (0, 2, 2, 4), (1, 0, 2, 2), (0, 1, 1, 2)]
CHANNELS = {0: 1, 2: 3, 3: 1, 4: 2, 6: 4}
DEPTHS = {0: (1, 2, 4, 8, 16), 2: (8, 16), 3: (1, 2, 4, 8), 4: (8, 16), 6: (8, 16)}


def records(path, with_mode):
    data = open(path, "rb").read()
    p = 0
    while p < len(data):
        mode = None
        if with_mode:
            mode = data[p]
            p += 1
        n = struct.unpack("<I", data[p:p + 4])[0]
        p += 4
        yield mode, data[p:p + n]
        p += n


def check_zlib(mode, blob):
    try:
        d = zlib.decompressobj(15 if mode == 0 else -15)
        out = d.decompress(blob)
        if not d.eof:
            return "err"
        consumed = len(blob) - len(d.unused_data)
        return "ok %d %08x %d" % (len(out), zlib.crc32(out) & 0xFFFFFFFF, consumed)
    except zlib.error:
        return "err"


def paeth(a, b, c):
    p = a + b - c
    pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
    if pa <= pb and pa <= pc:
        return a
    if pb <= pc:
        return b
    return c


def decode_png(blob):
    if blob[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError("signature")
    p = 8
    ihdr = None
    idat = b""
    while True:
        n, kind = struct.unpack(">I4s", blob[p:p + 8])
        body = blob[p + 8:p + 8 + n]
        crc = struct.unpack(">I", blob[p + 8 + n:p + 12 + n])[0]
        if zlib.crc32(kind + body) & 0xFFFFFFFF != crc:
            raise ValueError("crc")
        p += 12 + n
        if kind == b"IHDR":
            ihdr = struct.unpack(">IIBBBBB", body)
        elif kind == b"IDAT":
            idat += body
        elif kind == b"IEND":
            break
    w, h, depth, ct, _, _, interlace = ihdr
    if depth not in DEPTHS[ct]:
        raise ValueError("depth")
    ch = CHANNELS[ct]
    bits_pp = ch * depth
    bpp = max(1, bits_pp // 8)
    raw = zlib.decompress(idat)
    samples = [0] * (w * h * ch)
    passes = ADAM7 if interlace else [(0, 0, 1, 1)]
    off = 0
    for (x0, y0, dx, dy) in passes:
        pw = (w - x0 + dx - 1) // dx if w > x0 else 0
        ph = (h - y0 + dy - 1) // dy if h > y0 else 0
        if pw == 0 or ph == 0:
            continue
        rb = (pw * bits_pp + 7) // 8
        prior = bytearray(rb)
        for j in range(ph):
            ft = raw[off]
            row = bytearray(raw[off + 1:off + 1 + rb])
            off += 1 + rb
            for i in range(rb):
                a = row[i - bpp] if i >= bpp else 0
                b = prior[i]
                c = prior[i - bpp] if i >= bpp else 0
                if ft == 0:
                    pr = 0
                elif ft == 1:
                    pr = a
                elif ft == 2:
                    pr = b
                elif ft == 3:
                    pr = (a + b) // 2
                elif ft == 4:
                    pr = paeth(a, b, c)
                else:
                    raise ValueError("filter")
                row[i] = (row[i] + pr) & 0xFF
            prior = row
            y = y0 + j * dy
            for i in range(pw):
                x = x0 + i * dx
                for c_ in range(ch):
                    k = i * ch + c_
                    if depth == 16:
                        v = (row[2 * k] << 8) | row[2 * k + 1]
                    elif depth == 8:
                        v = row[k]
                    else:
                        bit = k * depth
                        v = (row[bit // 8] >> (8 - depth - bit % 8)) & ((1 << depth) - 1)
                    samples[(y * w + x) * ch + c_] = v
    if off != len(raw):
        raise ValueError("size")
    crc = zlib.crc32(struct.pack("<%dH" % len(samples), *samples)) & 0xFFFFFFFF
    return "ok %d %d %d %d %d %d %08x" % (w, h, ct, depth, interlace, len(samples), crc)


def main():
    cmd, inp, outp = sys.argv[1], sys.argv[2], sys.argv[3]
    lines = []
    if cmd == "zlib":
        for mode, blob in records(inp, True):
            lines.append(check_zlib(mode, blob))
    elif cmd == "png":
        for _, blob in records(inp, False):
            try:
                lines.append(decode_png(blob))
            except Exception as e:  # any failure is a decode error for the comparison
                lines.append("err %s" % type(e).__name__)
    else:
        raise SystemExit("unknown command")
    with open(outp, "w") as f:
        f.write("\n".join(lines) + "\n")


if __name__ == "__main__":
    main()
