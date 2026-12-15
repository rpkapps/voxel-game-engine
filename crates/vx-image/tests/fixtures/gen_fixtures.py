#!/usr/bin/env python3
"""Generates independent PNG and zlib test fixtures for vx-image.

Everything here is written with the Python standard library only (struct, zlib, random); none of
vx-image's code is involved, so the fixtures are an independent reference:

* PNG encoding (chunk layout, CRCs via zlib.crc32, scanline filters 0-4, sub-byte packing,
  16-bit big-endian samples, Adam7 interlacing) is implemented below from the PNG specification.
* zlib streams come from CPython's zlib module (the zlib C library) with many level / strategy /
  window / memLevel combinations, including stored, fixed-Huffman, Huffman-only and RLE output.

Output (next to this script):
  png/<name>.png      PNG files (valid ones and deliberately malformed ones)
  zlib/<name>.z       zlib streams
  pnm/<name>.p?m      binary PGM/PPM (P5/P6) and PFM files written with struct
  manifest.txt        one line per fixture with the expected decode result, see below.

Manifest lines (space separated):
  png <name> ok <width> <height> <color_type> <bit_depth> <interlace> <n_samples> <crc_samples> <crc_rgba8> <crc_rgba16>
  png <name> err
  zlib <name> <decompressed_length> <crc32_of_decompressed>
  pnm <name> <width> <height> <channels> <maxval> <crc_samples>      (samples as uint16 LE)
  pfm <name> <width> <height> <channels> <scale> <crc_samples>       (f32 bits LE, top row first)

CRCs are zlib.crc32 (hex). "samples" are the stored sample values in full-image order (Adam7
undone), each as uint16 little-endian. rgba8 / rgba16 follow vx-image's documented expansion
rules (bit replication for depths < 8 / 16; round-to-nearest for 16 -> 8; tRNS keys compared on
raw values; palette alpha per entry), each value as uint8 / uint16 little-endian.

Run:  python3 gen_fixtures.py        (deterministic: fixed seeds; rewrites the outputs)
"""

import os
import random
import struct
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))
PNG_DIR = os.path.join(HERE, "png")
ZLIB_DIR = os.path.join(HERE, "zlib")

ADAM7 = [(0, 0, 8, 8), (4, 0, 8, 8), (0, 4, 4, 8), (2, 0, 4, 4), (0, 2, 2, 4), (1, 0, 2, 2), (0, 1, 1, 2)]
CHANNELS = {0: 1, 2: 3, 3: 1, 4: 2, 6: 4}


def chunk(kind, data):
    return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data) & 0xFFFFFFFF)


def paeth(a, b, c):
    p = a + b - c
    pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
    if pa <= pb and pa <= pc:
        return a
    if pb <= pc:
        return b
    return c


def filter_row(ftype, row, prior, bpp):
    out = bytearray(len(row))
    for i, x in enumerate(row):
        a = row[i - bpp] if i >= bpp else 0
        b = prior[i]
        c = prior[i - bpp] if i >= bpp else 0
        if ftype == 0:
            p = 0
        elif ftype == 1:
            p = a
        elif ftype == 2:
            p = b
        elif ftype == 3:
            p = (a + b) // 2
        else:
            p = paeth(a, b, c)
        out[i] = (x - p) & 0xFF
    return bytes(out)


def pack_row(samples, depth):
    """samples: list of ints for one row (all channels interleaved)."""
    if depth == 16:
        return b"".join(struct.pack(">H", s) for s in samples)
    if depth == 8:
        return bytes(samples)
    out = bytearray((len(samples) * depth + 7) // 8)
    for i, s in enumerate(samples):
        bit = i * depth
        out[bit // 8] |= s << (8 - depth - bit % 8)
    return bytes(out)


def filtered_data(w, h, ct, depth, interlace, samples, rng, filter_mode):
    ch = CHANNELS[ct]
    bits_pp = ch * depth
    bpp = max(1, bits_pp // 8)
    passes = ADAM7 if interlace else [(0, 0, 1, 1)]
    out = bytearray()
    row_counter = 0
    for (x0, y0, dx, dy) in passes:
        pw = (w - x0 + dx - 1) // dx if w > x0 else 0
        ph = (h - y0 + dy - 1) // dy if h > y0 else 0
        if pw == 0 or ph == 0:
            continue
        prior = bytes((pw * bits_pp + 7) // 8)
        for j in range(ph):
            y = y0 + j * dy
            row_samples = []
            for i in range(pw):
                x = x0 + i * dx
                base = (y * w + x) * ch
                row_samples.extend(samples[base:base + ch])
            raw = pack_row(row_samples, depth)
            if filter_mode == "cycle":
                ft = row_counter % 5
            elif filter_mode == "random":
                ft = rng.randrange(5)
            else:
                ft = filter_mode
            row_counter += 1
            out.append(ft)
            out += filter_row(ft, raw, prior, bpp)
            prior = raw
    return bytes(out)


def scale8(v, d):
    if d == 16:
        return (v * 255 + 32767) // 65535
    return v * 255 // ((1 << d) - 1)


def scale16(v, d):
    if d == 16:
        return v
    return v * 65535 // ((1 << d) - 1)


def expand(w, h, ct, depth, samples, palette, trns, scale, pal_scale):
    ch = CHANNELS[ct]
    out = []
    maxv = scale((1 << depth) - 1, depth)
    for p in range(w * h):
        s = samples[p * ch:(p + 1) * ch]
        if ct == 0:
            a = 0 if (trns is not None and trns == s[0]) else maxv
            g = scale(s[0], depth)
            out += [g, g, g, a]
        elif ct == 4:
            g = scale(s[0], depth)
            out += [g, g, g, scale(s[1], depth)]
        elif ct == 2:
            a = 0 if (trns is not None and list(trns) == list(s)) else maxv
            out += [scale(s[0], depth), scale(s[1], depth), scale(s[2], depth), a]
        elif ct == 6:
            out += [scale(v, depth) for v in s]
        else:
            r, g, b = palette[s[0]]
            a = trns[s[0]] if (trns is not None and s[0] < len(trns)) else 255
            out += [pal_scale(r), pal_scale(g), pal_scale(b), pal_scale(a)]
    return out


def crc_of(values, fmt):
    return zlib.crc32(b"".join(struct.pack(fmt, v) for v in values)) & 0xFFFFFFFF


def build_png(w, h, ct, depth, interlace, samples, palette=None, trns=None, rng=None,
              filter_mode="cycle", level=6, strategy=zlib.Z_DEFAULT_STRATEGY, idat_splits=1,
              extra_before_idat=False):
    raw = filtered_data(w, h, ct, depth, interlace, samples, rng, filter_mode)
    comp = zlib.compressobj(level, zlib.DEFLATED, 15, 8, strategy)
    z = comp.compress(raw) + comp.flush()
    out = b"\x89PNG\r\n\x1a\n"
    out += chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, depth, ct, 0, 0, interlace))
    if extra_before_idat:
        out += chunk(b"gAMA", struct.pack(">I", 45455))
        out += chunk(b"tEXt", b"Comment\x00generated by gen_fixtures.py")
    if palette is not None:
        out += chunk(b"PLTE", b"".join(bytes(e) for e in palette))
    if trns is not None:
        if ct == 0:
            out += chunk(b"tRNS", struct.pack(">H", trns))
        elif ct == 2:
            out += chunk(b"tRNS", struct.pack(">HHH", *trns))
        else:
            out += chunk(b"tRNS", bytes(trns))
    # Split the zlib stream into idat_splits IDAT chunks (some possibly empty).
    cuts = sorted(rng.randrange(len(z) + 1) for _ in range(idat_splits - 1)) if idat_splits > 1 else []
    prev = 0
    for c in cuts + [len(z)]:
        out += chunk(b"IDAT", z[prev:c])
        prev = c
    if extra_before_idat:
        out += chunk(b"tIME", struct.pack(">HBBBBB", 2026, 12, 15, 12, 0, 0))
    out += chunk(b"IEND", b"")
    return out


def main():
    os.makedirs(PNG_DIR, exist_ok=True)
    os.makedirs(ZLIB_DIR, exist_ok=True)
    manifest = []
    rng = random.Random(20261215)
    sizes = [(1, 1), (3, 2), (7, 5), (8, 8), (9, 9), (17, 13), (33, 5), (5, 33)]
    combos = [(0, d) for d in (1, 2, 4, 8, 16)] + [(2, 8), (2, 16), (3, 1), (3, 2), (3, 4), (3, 8),
                                                  (4, 8), (4, 16), (6, 8), (6, 16)]
    strategies = [(6, zlib.Z_DEFAULT_STRATEGY), (9, zlib.Z_DEFAULT_STRATEGY), (1, zlib.Z_DEFAULT_STRATEGY),
                  (0, zlib.Z_DEFAULT_STRATEGY), (6, zlib.Z_FIXED), (6, zlib.Z_HUFFMAN_ONLY), (6, zlib.Z_RLE),
                  (6, zlib.Z_FILTERED)]
    k = 0
    for ct, depth in combos:
        for interlace in (0, 1):
            for variant in range(2):
                w, h = sizes[(k * 3 + variant) % len(sizes)]
                if variant == 1:
                    w, h = rng.choice([(17, 13), (33, 5), (5, 33), (9, 9)])
                k += 1
                ch = CHANNELS[ct]
                palette = None
                trns = None
                if ct == 3:
                    n_pal = rng.randrange(1, (1 << depth) + 1)
                    palette = [tuple(rng.randrange(256) for _ in range(3)) for _ in range(n_pal)]
                    samples = [rng.randrange(n_pal) for _ in range(w * h)]
                    if variant == 0:
                        trns = [rng.randrange(256) for _ in range(rng.randrange(1, n_pal + 1))]
                else:
                    maxv = (1 << depth) - 1
                    if variant == 0:
                        samples = [rng.randrange(maxv + 1) for _ in range(w * h * ch)]
                    else:
                        # Smooth content: gradients, so filters and matches matter.
                        samples = []
                        for y in range(h):
                            for x in range(w):
                                for c in range(ch):
                                    samples.append(((x * 37 + y * 11 + c * 50) * maxv // 400) % (maxv + 1))
                    if ct in (0, 2) and variant == 0:
                        # Key on a value that occurs in the image (first pixel) so tRNS matters.
                        trns = samples[0] if ct == 0 else tuple(samples[0:3])
                if ct == 2 and variant == 1:
                    # Suggested palette in a truecolour image (allowed by the spec, ignored).
                    palette = [(1, 2, 3), (4, 5, 6)]
                level, strategy = strategies[k % len(strategies)]
                filter_mode = "cycle" if variant == 0 else "random"
                splits = 1 + (k % 4)
                name = "ct%d_d%d_i%d_v%d" % (ct, depth, interlace, variant)
                data = build_png(w, h, ct, depth, interlace, samples, palette, trns, rng, filter_mode, level,
                                 strategy, splits, extra_before_idat=(k % 3 == 0))
                with open(os.path.join(PNG_DIR, name + ".png"), "wb") as f:
                    f.write(data)
                rgba8 = expand(w, h, ct, depth, samples, palette, trns, scale8, lambda v: v)
                rgba16 = expand(w, h, ct, depth, samples, palette, trns, scale16, lambda v: v * 257)
                manifest.append("png %s ok %d %d %d %d %d %d %08x %08x %08x" % (
                    name, w, h, ct, depth, interlace, len(samples), crc_of(samples, "<H"),
                    crc_of(rgba8, "<B"), crc_of(rgba16, "<H")))

    # Malformed PNG files, all derived from one valid file.
    w, h = 6, 4
    samples = [rng.randrange(256) for _ in range(w * h * 3)]
    good = build_png(w, h, 2, 8, 0, samples, rng=rng)
    sig, rest = good[:8], good[8:]

    def chunks_of(b):
        out, p = [], 0
        while p < len(b):
            n = struct.unpack(">I", b[p:p + 4])[0]
            out.append((b[p + 4:p + 8], b[p + 8:p + 8 + n]))
            p += 12 + n
        return out

    cs = chunks_of(rest)

    def assemble(chs):
        return sig + b"".join(chunk(k_, d_) for k_, d_ in chs)

    idat = [d for k_, d in cs if k_ == b"IDAT"][0]
    raw = zlib.decompress(idat)
    bad = {
        "bad_signature": b"\x89PNG\r\n\x1a\x0b" + rest,
        "bad_crc": good[:-5] + bytes([good[-5] ^ 1]) + good[-4:],
        "truncated_mid_idat": good[:len(good) // 2],
        "missing_iend": assemble(cs[:-1]),
        "ihdr_not_first": assemble([cs[1], cs[0]] + cs[2:]),
        "bad_color_depth": assemble([(b"IHDR", struct.pack(">IIBBBBB", w, h, 4, 2, 0, 0, 0))] + cs[1:]),
        "bad_interlace": assemble([(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 2))] + cs[1:]),
        "zero_width": assemble([(b"IHDR", struct.pack(">IIBBBBB", 0, h, 8, 2, 0, 0, 0))] + cs[1:]),
        "idat_too_short": assemble([cs[0], (b"IDAT", zlib.compress(raw[:-3]))] + cs[2:]),
        "idat_too_long": assemble([cs[0], (b"IDAT", zlib.compress(raw + b"\x00" * 19))] + cs[2:]),
        "bad_filter_type": assemble([cs[0], (b"IDAT", zlib.compress(b"\x05" + raw[1:]))] + cs[2:]),
        "bad_zlib_checksum": assemble([cs[0], (b"IDAT", idat[:-1] + bytes([idat[-1] ^ 0xFF]))] + cs[2:]),
        "unknown_critical_chunk": assemble([cs[0], (b"ABCD", b"x")] + cs[1:]),
        "duplicate_ihdr": assemble([cs[0], cs[0]] + cs[1:]),
        "plte_in_gray": assemble([(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 0, 0, 0, 0)),
                                  (b"PLTE", b"\x00\x00\x00")] + cs[1:]),
        "indexed_without_plte": assemble([(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 3, 0, 0, 0))] + cs[1:]),
        "non_consecutive_idat": assemble([cs[0], (b"IDAT", idat[:5]), (b"tEXt", b"a\x00b"),
                                          (b"IDAT", idat[5:])] + cs[2:]),
        "trns_rgb_wrong_length": assemble([cs[0], (b"tRNS", b"\x00\x01")] + cs[1:]),
        "iend_not_empty": assemble(cs[:-1] + [(b"IEND", b"x")]),
    }
    # Indexed image whose data references palette entry 3 of a 2-entry palette.
    idx = [0, 1, 3, 1] * 6
    bad["palette_index_out_of_range"] = build_png(6, 4, 3, 8, 0, idx, palette=[(0, 0, 0), (9, 9, 9)], rng=rng)
    for name, data in bad.items():
        with open(os.path.join(PNG_DIR, "bad_" + name + ".png"), "wb") as f:
            f.write(data)
        manifest.append("png bad_%s err" % name)

    # zlib streams from the reference library.
    zrng = random.Random(7)
    words = [b"voxel", b"engine", b"deflate", b"chunk", b"light", b"shadow", b"the", b"of", b"and", b"a"]
    text = b" ".join(zrng.choice(words) for _ in range(4000))
    noise = bytes(zrng.randrange(256) for _ in range(3000))
    runs = b"".join(bytes([zrng.randrange(4)]) * zrng.randrange(1, 300) for _ in range(200))
    mixed = b"".join(zrng.choice([text[:zrng.randrange(1, 2000)], noise[:zrng.randrange(1, 500)],
                                  runs[:zrng.randrange(1, 900)]]) for _ in range(25))
    corpora = {"empty": b"", "byte": b"Q", "text": text, "noise": noise, "runs": runs, "mixed": mixed}
    configs = [
        ("l0", 0, 15, 8, zlib.Z_DEFAULT_STRATEGY),
        ("l1", 1, 15, 8, zlib.Z_DEFAULT_STRATEGY),
        ("l6", 6, 15, 8, zlib.Z_DEFAULT_STRATEGY),
        ("l9", 9, 15, 9, zlib.Z_DEFAULT_STRATEGY),
        ("fixed", 6, 15, 8, zlib.Z_FIXED),
        ("huffonly", 6, 15, 8, zlib.Z_HUFFMAN_ONLY),
        ("rle", 6, 15, 8, zlib.Z_RLE),
        ("filtered", 6, 15, 8, zlib.Z_FILTERED),
        ("win9_mem1", 6, 9, 1, zlib.Z_DEFAULT_STRATEGY),
        ("win12", 9, 12, 8, zlib.Z_DEFAULT_STRATEGY),
    ]
    for cname, data in corpora.items():
        for (sname, level, wbits, mem, strategy) in configs:
            c = zlib.compressobj(level, zlib.DEFLATED, wbits, mem, strategy)
            # Flush in the middle too, which produces extra (possibly empty stored) blocks.
            half = len(data) // 2
            z = c.compress(data[:half]) + c.flush(zlib.Z_SYNC_FLUSH) + c.compress(data[half:]) + c.flush()
            name = "%s_%s" % (cname, sname)
            with open(os.path.join(ZLIB_DIR, name + ".z"), "wb") as f:
                f.write(z)
            manifest.append("zlib %s %d %08x" % (name, len(data), zlib.crc32(data) & 0xFFFFFFFF))

    # Netpbm and PFM files.
    pdir = os.path.join(HERE, "pnm")
    os.makedirs(pdir, exist_ok=True)
    prng = random.Random(99)

    def write_pnm(name, magic, w, h, ch, maxval, header_ws):
        samples = [prng.randrange(maxval + 1) for _ in range(w * h * ch)]
        fmt = ">%dB" if maxval < 256 else ">%dH"
        body = struct.pack(fmt % len(samples), *samples)
        header = header_ws % (magic, w, h, maxval)
        with open(os.path.join(pdir, name), "wb") as f:
            f.write(header.encode("ascii") + body)
        manifest.append("pnm %s %d %d %d %d %08x" % (name, w, h, ch, maxval, crc_of(samples, "<H")))

    write_pnm("rgb8.ppm", "P6", 13, 7, 3, 255, "%s\n%d %d\n%d\n")
    write_pnm("rgb8_comments.ppm", "P6", 5, 9, 3, 200, "%s # c1\n# c2\n %d\t%d\r\n# c3\n%d\n")
    write_pnm("gray16.pgm", "P5", 11, 4, 1, 1023, "%s %d %d %d ")
    write_pnm("gray8_max1.pgm", "P5", 6, 6, 1, 1, "%s\n%d %d\n%d\n")
    write_pnm("rgb16.ppm", "P6", 3, 3, 3, 65535, "%s\n%d %d\n%d\n")

    def write_pfm(name, magic, w, h, ch, scale, little):
        vals = [prng.uniform(-1000.0, 1000.0) for _ in range(w * h * ch)]
        vals[0] = float("inf")
        vals[1] = -0.0
        bits = [struct.unpack("<I", struct.pack("<f", v))[0] for v in vals]  # rounded to f32
        rows = [bits[r * w * ch:(r + 1) * w * ch] for r in range(h)]
        body = b"".join(struct.pack(("<%dI" if little else ">%dI") % len(r), *r) for r in reversed(rows))
        header = "%s\n%d %d\n%s\n" % (magic, w, h, ("-" if little else "") + scale)
        with open(os.path.join(pdir, name), "wb") as f:
            f.write(header.encode("ascii") + body)
        manifest.append("pfm %s %d %d %d %s %08x" % (name, w, h, ch, scale, crc_of(bits, "<I")))

    write_pfm("rgb_le.pfm", "PF", 4, 3, 3, "1.0", True)
    write_pfm("gray_be.pfm", "Pf", 5, 2, 1, "2.5", False)

    with open(os.path.join(HERE, "manifest.txt"), "w") as f:
        f.write("# Generated by gen_fixtures.py (CPython %s, zlib %s). Do not edit.\n"
                % (".".join(map(str, __import__("sys").version_info[:3])), zlib.ZLIB_RUNTIME_VERSION))
        f.write("\n".join(manifest) + "\n")


if __name__ == "__main__":
    main()
