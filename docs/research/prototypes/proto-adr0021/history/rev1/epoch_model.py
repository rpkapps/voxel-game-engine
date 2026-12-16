#!/usr/bin/env python3
"""Executable model of ADR 0021 (vx-epoch): record, production, log, coalescing, consumers.

Run with: python3 -I epoch_model.py            (full run, about a few minutes)
          python3 -I epoch_model.py --quick    (shorter runs)

Standard library only. It simulates, at small scale:
  * a deterministic voxel world with ADR 0020 semantics: net diffs, representation rules decided
    once per apply (Uniform -> Node keeps ids B + i, Node -> Empty, Empty -> Node), a commit pass
    that retires then allocates lowest-free ids (same-pass reuse), u16-style generations with a
    configurable modulus, 4^3-block masks (here: one bit per voxel), the conservative exposure
    rule, logical chunk entries with an AADF-like Empty payload, `changed_entries`, and several
    applies per tick (T3 edits, T4 extraction / bake, T6 write-back), sliced bulk edits;
  * bodies (spawn at extraction, despawn at bake, a pose per tick) and audio events, as the M4
    parts that ADR 0021 section 3 defines now;
  * the producer of section 5, the log of section 6 (bounded by count and bytes, a producer that
    never waits, a stash, an image slot), the merge of section 8 and the consumers of section 7:
    a 120 Hz renderer with an upload budget (freeze, then accumulate), an audio-geometry consumer
    that drops from per-epoch application to coalescing, an audio-event worker feeding an SPSC
    ring, a VXP reader, and an offline recorder; with random lags and multi-second stalls.

It checks (a) atomicity, (b) sequential equivalence, (c) associativity, (d) bounded memory under a
stall, (e) simulation outputs independent of consumers, (f) audio events exactly once and in order
(or a counted gap after a stall beyond retention), plus image coherence, multi-apply equivalence
and an exhaustive per-key check of the merge algebra.
"""
import hashlib
import heapq
import itertools
import random
import sys
import time
from collections import deque

# --------------------------------------------------------------------------------------------
# XXH64 (the digest of ADR 0021 section 10), checked against vx-core's published vectors.
# --------------------------------------------------------------------------------------------
P1, P2, P3 = 11400714785074694791, 14029467366897019727, 1609587929392839161
P4, P5 = 9650029242287828579, 2870177450012600261
M64 = (1 << 64) - 1


def _rotl(x, r):
    return ((x << r) | (x >> (64 - r))) & M64


def _round(acc, lane):
    acc = (acc + lane * P2) & M64
    return (_rotl(acc, 31) * P1) & M64


def _merge_round(acc, val):
    acc ^= _round(0, val)
    return (acc * P1 + P4) & M64


def xxh64(data, seed=0):
    n, i = len(data), 0
    if n >= 32:
        v1, v2, v3, v4 = (seed + P1 + P2) & M64, (seed + P2) & M64, seed, (seed - P1) & M64
        while i + 32 <= n:
            v1 = _round(v1, int.from_bytes(data[i:i + 8], "little"))
            v2 = _round(v2, int.from_bytes(data[i + 8:i + 16], "little"))
            v3 = _round(v3, int.from_bytes(data[i + 16:i + 24], "little"))
            v4 = _round(v4, int.from_bytes(data[i + 24:i + 32], "little"))
            i += 32
        h = (_rotl(v1, 1) + _rotl(v2, 7) + _rotl(v3, 12) + _rotl(v4, 18)) & M64
        for v in (v1, v2, v3, v4):
            h = _merge_round(h, v)
    else:
        h = (seed + P5) & M64
    h = (h + n) & M64
    while i + 8 <= n:
        h ^= _round(0, int.from_bytes(data[i:i + 8], "little"))
        h = (_rotl(h, 27) * P1 + P4) & M64
        i += 8
    if i + 4 <= n:
        h ^= (int.from_bytes(data[i:i + 4], "little") * P1) & M64
        h = (_rotl(h, 23) * P2 + P3) & M64
        i += 4
    while i < n:
        h ^= (data[i] * P5) & M64
        h = (_rotl(h, 11) * P1) & M64
        i += 1
    h ^= h >> 33
    h = (h * P2) & M64
    h ^= h >> 29
    h = (h * P3) & M64
    h ^= h >> 32
    return h


def check_xxh64():
    g, buf = 2654435761, bytearray()
    for _ in range(222):
        buf.append(g >> 56)
        g = (g * 11400714785074694797) & M64
    vectors = [(0, 0, 0xEF46DB3751D8E999), (0, 2654435761, 0xAC75FDA2929B17EF),
               (1, 0, 0xE934A84ADB052768), (1, 2654435761, 0x5014607643A9B4C3),
               (14, 0, 0x8282DCC4994E35C8), (14, 2654435761, 0xC3BD6BF63DEB6DF0),
               (222, 0, 0xB641AE8CB691C174), (222, 2654435761, 0x20CB8AB7AE10C14A)]
    for n, seed, want in vectors:
        assert xxh64(bytes(buf[:n]), seed) == want, (n, seed)


# --------------------------------------------------------------------------------------------
# Geometry of the model world (small): chunks of 2^3 bricks, bricks of 2^3 voxels.
# One voxel stands for one N2 4^3 block, so the 8-bit block mask is one bit per voxel.
# --------------------------------------------------------------------------------------------
CX, CY, CZ = 4, 2, 4
BPC = 2            # bricks per chunk per axis
VPB = 2            # voxels per brick per axis
NB = BPC ** 3      # 8 bricks per chunk (512 in the engine)
NV = VPB ** 3      # 8 voxels (= blocks) per brick
FULL = (1 << NV) - 1
EXP, REP = 1, 2    # `kept` flags (section 2)

# Byte accounting in the model uses ADR 0021's measured Rust record sizes (section 2).
SZ_RETIRED, SZ_CHANGED, SZ_KEPT, SZ_ENTRY = 20, 36, 28, 24
SZ_BODY, SZ_GEOM_VOXEL, SZ_DESPAWN, SZ_EVENT = 40, 16, 8, 64   # model-only assumptions (M4 parts)


def morton3(x, y, z):
    m = 0
    for i in range(8):
        m |= (((x >> i) & 1) << (3 * i)) | (((y >> i) & 1) << (3 * i + 1)) \
            | (((z >> i) & 1) << (3 * i + 2))
    return m


def korder(k):
    return morton3(*k)


CHUNKS = sorted([(x, y, z) for x in range(CX) for y in range(CY) for z in range(CZ)], key=korder)
BRICKS = sorted([(x, y, z) for x in range(CX * BPC) for y in range(CY * BPC)
                 for z in range(CZ * BPC)], key=korder)
BRICK_SET = set(BRICKS)


def chunk_of(k):
    return (k[0] // BPC, k[1] // BPC, k[2] // BPC)


def n2(k):  # local index: x, then z, then y (ADR 0020 section 2's axis order)
    lx, ly, lz = k[0] % BPC, k[1] % BPC, k[2] % BPC
    return lx + BPC * lz + BPC * BPC * ly


def bricks_of(c):
    out = [None] * NB
    for ly in range(BPC):
        for lz in range(BPC):
            for lx in range(BPC):
                k = (c[0] * BPC + lx, c[1] * BPC + ly, c[2] * BPC + lz)
                out[n2(k)] = k
    return out


CHUNK_BRICKS = {c: bricks_of(c) for c in CHUNKS}


def vidx(vx, vy, vz):
    return vx + VPB * vz + VPB * VPB * vy


def face_layer(axis, sign):
    out = []
    for vx in range(VPB):
        for vy in range(VPB):
            for vz in range(VPB):
                c = (vx, vy, vz)[axis]
                if c == (VPB - 1 if sign > 0 else 0):
                    out.append(vidx(vx, vy, vz))
    return out


FACES = [(a, s, face_layer(a, s)) for a in range(3) for s in (1, -1)]


def content_of(mats):
    """Canonical content: ('U', m) for a full single-material brick, else ('P', payload bytes)."""
    if mats[0] != 0 and all(m == mats[0] for m in mats):
        return ("U", mats[0])
    return ("P", bytes([0xB8]) + bytes(mats))   # model payload: a header byte + one byte per voxel


def content_len(c):
    return len(c[1]) if c[0] == "P" else 0


# Each list holds a key at most once and no key is in both `changed` and `kept` (V1, V2), so a
# transition of any length is bounded by the extent: the bound of section 6 on consumer memory.
MAX_PAYLOAD = 1 + NV
VOXEL_UB = len(BRICKS) * (SZ_RETIRED + max(SZ_CHANGED + MAX_PAYLOAD, SZ_KEPT)) \
    + len(CHUNKS) * SZ_ENTRY


def voxel_size(e):
    return SZ_RETIRED * len(e.retired) + SZ_KEPT * len(e.kept) + SZ_ENTRY * len(e.entries) \
        + sum(SZ_CHANGED + content_len(r[5]) for r in e.changed)


# --------------------------------------------------------------------------------------------
# The world (ADR 0020 semantics, scaled down).
# --------------------------------------------------------------------------------------------
class World:
    def __init__(self, seed, gen_mod):
        self.gen_mod = gen_mod
        self.vox = {k: [0] * NV for k in BRICKS}
        rng = random.Random(seed)
        for k in BRICKS:
            for vy in range(VPB):
                for vz in range(VPB):
                    for vx in range(VPB):
                        X, Y, Z = k[0] * VPB + vx, k[1] * VPB + vy, k[2] * VPB + vz
                        h = 4 if X < 4 else 4 + ((X * 7 + Z * 13) % 3)
                        if X >= 12 and Z >= 12:
                            h = 0                                  # a fully empty column
                        if Y < h:
                            m = 1
                            if Y >= 4:
                                m = 2 + ((X + Z) % 2)
                            if chunk_of(k) in ((1, 0, 1), (2, 0, 3)) and (X + Y + Z) % 5 == 0:
                                m = 3
                            self.vox[k][vidx(vx, vy, vz)] = m
        self.ids, self.gen, self.free, self.hwm = {}, {}, [], 0
        self.kind = {}
        for c in CHUNKS:           # world builder: Morton order of chunks, N2 order of bricks
            cont = [tuple(self.vox[k]) for k in CHUNK_BRICKS[c]]
            if all(all(m == 0 for m in t) for t in cont):
                self.kind[c] = ["E", None]
            elif all(content_of(t) == content_of(cont[0]) and content_of(t)[0] == "U"
                     for t in cont):
                base = self.hwm
                self.hwm += NB
                for i, k in enumerate(CHUNK_BRICKS[c]):
                    self.ids[k] = base + i
                    self.gen[base + i] = 1
                self.kind[c] = ["U", cont[0][0], base]
            else:
                self.kind[c] = ["N"]
                for k in CHUNK_BRICKS[c]:
                    if any(self.vox[k]):
                        self.ids[k] = self.hwm
                        self.gen[self.hwm] = 1
                        self.hwm += 1
        self._aadf_all()
        self.apply_seq = 0

    # -- helpers -----------------------------------------------------------------------------
    def nonempty(self, k):
        return any(self.vox[k])

    def _aadf_all(self):
        for c in CHUNKS:
            if self.kind[c][0] == "E":
                d = []
                for a in range(3):
                    for s in (1, -1):
                        n, p = 0, list(c)
                        while n < 3:
                            p[a] += s
                            q = tuple(p)
                            if q not in self.kind or self.kind[q][0] != "E":
                                break
                            n += 1
                        d.append(n)
                self.kind[c] = ["E", tuple(d)]

    def entry(self, c):
        """The logical chunk entry (ADR 0020 section 4 with the Node reference zeroed)."""
        k = self.kind[c]
        if k[0] == "E":
            return ("E", k[1])
        if k[0] == "U":
            return ("U", k[1], k[2])
        return ("N",)

    def brick_state(self, k):
        if not self.nonempty(k):
            return None
        i = self.ids[k]
        return (i, self.gen[i], content_of(tuple(self.vox[k])))

    def alloc(self):
        if self.free and self.free[0] < self.hwm:
            return heapq.heappop(self.free)
        self.hwm += 1
        return self.hwm - 1

    # -- one apply: a batch of ops in sequence, then net diff, representation, commit pass ----
    def apply(self, ops):
        start = {k: tuple(v) for k, v in self.vox.items()}
        start_kind = {c: list(v) for c, v in self.kind.items()}
        start_entry = {c: self.entry(c) for c in CHUNKS}
        out_events = []
        for op in ops:
            out_events.extend(self._exec(op))
        changed = {}
        for k in BRICKS:
            a, b = start[k], self.vox[k]
            if a != tuple(b):
                m = 0
                for v in range(NV):
                    if a[v] != b[v]:
                        m |= 1 << v
                changed[k] = m
        changed_chunks = sorted({chunk_of(k) for k in changed}, key=korder)
        for c in changed_chunks:          # representation, decided once per apply
            ne = any(self.nonempty(k) for k in CHUNK_BRICKS[c])
            self.kind[c] = ["N"] if ne else ["E", None]
        was = {k: any(start[k]) for k in BRICKS}
        retired = sorted([k for k in BRICKS if was[k] and not self.nonempty(k)], key=korder)
        allocated = sorted([k for k in BRICKS if not was[k] and self.nonempty(k)], key=korder)
        ret_ids = []
        for k in retired:                 # commit pass step 1: retire
            i = self.ids.pop(k)
            heapq.heappush(self.free, i)
            ret_ids.append((k, i))
        for k in allocated:               # commit pass step 2: lowest free first
            i = self.alloc()
            self.ids[k] = i
            self.gen[i] = (self.gen.get(i, 0) + 1) % self.gen_mod
        for k in changed:                 # net-changed bricks non-empty at both ends: +1
            if was[k] and self.nonempty(k):
                i = self.ids[k]
                self.gen[i] = (self.gen[i] + 1) % self.gen_mod
        self._aadf_all()
        exposure = set()
        for k in changed:
            for axis, sign, layer in FACES:
                nk = list(k)
                nk[axis] += sign
                nk = tuple(nk)
                if nk not in BRICK_SET or nk in changed or not self.nonempty(nk):
                    continue
                if any((start[k][v] != 0) != (self.vox[k][v] != 0) for v in layer):
                    exposure.add(nk)
        changed_entries = [c for c in CHUNKS if self.entry(c) != start_entry[c]]
        for c in changed_entries:          # ADR 0020: a Uniform entry never changes in place
            assert start_kind[c][0] != "U" or self.kind[c][0] != "U"
        self.apply_seq += 1
        alloc_set = set(allocated)
        delta = {
            "apply_seq": self.apply_seq,
            "changed": [(k, self.ids[k], self.gen[self.ids[k]], changed[k])
                        for k in sorted(changed, key=korder) if self.nonempty(k)],
            "retired": ret_ids,
            "allocated": [(k, self.ids[k]) for k in allocated],
            "exposure": [(k, self.ids[k]) for k in sorted(exposure, key=korder)],
            "changed_entries": changed_entries,
            "alloc_set": alloc_set,
        }
        return delta, out_events

    def _exec(self, op):
        kind = op[0]
        if kind in ("carve", "fill"):
            (x0, y0, z0, x1, y1, z1) = op[1]
            for X in range(x0, x1):
                for Y in range(y0, y1):
                    for Z in range(z0, z1):
                        k = (X // VPB, Y // VPB, Z // VPB)
                        if k not in BRICK_SET:
                            continue
                        v = vidx(X % VPB, Y % VPB, Z % VPB)
                        if kind == "carve":
                            self.vox[k][v] = 0
                        elif op[3] == "any" or self.vox[k][v] == 0:
                            self.vox[k][v] = op[2]
            return [("edit", kind)]
        if kind == "extract":       # removes voxels; the body is created by the caller, same tick
            (x0, y0, z0, x1, y1, z1) = op[1]
            geom = []
            for X in range(x0, x1):
                for Y in range(y0, y1):
                    for Z in range(z0, z1):
                        k = (X // VPB, Y // VPB, Z // VPB)
                        if k not in BRICK_SET:
                            continue
                        v = vidx(X % VPB, Y % VPB, Z % VPB)
                        if self.vox[k][v]:
                            geom.append(((X, Y, Z), self.vox[k][v]))
                            self.vox[k][v] = 0
            op[2].extend(geom)
            return [("fracture", len(geom))]
        if kind == "bake":           # writes a body's voxels back where empty; caller despawns it
            for (X, Y, Z), m in op[1]:
                k = (X // VPB, Y // VPB, Z // VPB)
                v = vidx(X % VPB, Y % VPB, Z % VPB)
                if self.vox[k][v] == 0:
                    self.vox[k][v] = m
            return [("impact", len(op[1]))]
        raise ValueError(op)


# --------------------------------------------------------------------------------------------
# The record (section 2): an immutable epoch with sorted lists; bodies and events are the M4
# parts of section 3, modelled so the extension rule's merge classes are exercised.
# --------------------------------------------------------------------------------------------
class MergeError(Exception):
    pass


class Epoch:
    __slots__ = ("frm", "to", "retired", "changed", "kept", "entries", "bodies", "despawned",
                 "events", "_size", "_stream")

    def __init__(self, frm, to, retired, changed, kept, entries, bodies, despawned, events):
        self.frm, self.to = frm, to
        self.retired, self.changed, self.kept = retired, changed, kept
        self.entries, self.bodies, self.despawned, self.events = entries, bodies, despawned, events
        self._size = None
        self._stream = None

    def size(self):
        if self._size is None:
            s = SZ_RETIRED * len(self.retired) + SZ_KEPT * len(self.kept)
            s += SZ_ENTRY * len(self.entries)
            for r in self.changed:
                s += SZ_CHANGED + content_len(r[5])
            for b in self.bodies:
                s += SZ_BODY + (SZ_GEOM_VOXEL * len(b[2]) if b[1] else 0)
            s += SZ_DESPAWN * len(self.despawned) + SZ_EVENT * len(self.events)
            self._size = s
        return self._size

    def stream(self):
        """Canonical byte stream (section 10.2), with the model's M4 parts appended."""
        if self._stream is not None:
            return self._stream
        out = bytearray()
        w16 = lambda v: out.extend(int(v).to_bytes(2, "little"))
        w32 = lambda v: out.extend(int(v).to_bytes(4, "little", signed=False))
        w64 = lambda v: out.extend(int(v).to_bytes(8, "little"))

        def wkey(k):
            out.append(0)
            for c in k:
                out.extend(int(c).to_bytes(4, "little", signed=True))

        def wcontent(c):
            if c[0] == "U":
                out.append(1)
                w16(c[1])
            else:
                out.append(2)
                w32(len(c[1]))
                out.extend(c[1])

        w16(1)
        if self.frm is None:
            out.append(0)
        else:
            out.append(1)
            w64(self.frm)
        w64(self.to)
        out.append(0x56)
        w32(len(self.retired))
        for k, i in self.retired:
            wkey(k)
            w32(i)
        w32(len(self.changed))
        for k, i, g, m, born, c in self.changed:
            wkey(k)
            w32(i)
            w16(g)
            out.append(m)
            out.append(1 if born else 0)
            wcontent(c)
        w32(len(self.kept))
        for k, i, g, f, um in self.kept:
            wkey(k)
            w32(i)
            w16(g)
            out.append(f)
            if f & REP:
                w16(um)
        w32(len(self.entries))
        for c, e in self.entries:
            wkey(c)
            w64(entry_u64(e))
        # model-only M4 parts (bodies, events); their encodings are decided in M4
        out.append(0x42)
        w32(len(self.bodies))
        for bid, born, geom, pp, p in self.bodies:
            w32(bid)
            out.append(1 if born else 0)
            w32(len(geom))
            for (X, Y, Z), m in geom:
                for c in (X, Y, Z):
                    w32(c)
                w16(m)
            w32(pp)
            w32(p)
        w32(len(self.despawned))
        for bid in self.despawned:
            w32(bid)
        out.append(0x41)
        w32(len(self.events))
        for t, s, kind, n in self.events:
            w64(t)
            w32(s)
            out.extend(kind.encode())
            w32(n)
        self._stream = bytes(out)
        return self._stream

    def digest(self):
        return xxh64(self.stream(), 0)


def entry_u64(e):
    """ADR 0020 section 4's 8-byte entry, with the Node reference bits zeroed."""
    if e[0] == "E":
        v = 0
        for j, d in enumerate(e[1]):
            v |= d << (8 + 4 * j)
        return v
    if e[0] == "U":
        return 1 | (e[1] << 16) | (e[2] << 32)
    return 2


# --------------------------------------------------------------------------------------------
# Per-key fragments and the merge (section 8).
#   frag = (start, end, gen, content, born, chg, mask, flags)
#   start: id at `from` or None; end: id at `to` or None; content None means "unchanged" (kept).
# --------------------------------------------------------------------------------------------
def frags_of(e):
    f = {}
    ret = {}
    for k, i in e.retired:
        ret[k] = i
        f[k] = (i, None, None, None, False, False, 0, 0)
    for k, i, g, m, born, c in e.changed:
        start = ret.get(k) if born else i
        f[k] = (start, i, g, c, born, True, m, 0)
    for k, i, g, fl, um in e.kept:
        f[k] = (i, i, g, ("U", um) if fl & REP else None, False, False, 0, fl)
    return f


def compose(a, b):
    """x then y for one key both list (the table of section 8.2). A new lifetime needs no
    special case: `born` carries mask 0xFF (V4), and flags are encoded only when the key is not
    changed."""
    if a[1] != b[0]:
        raise MergeError("lifetime")
    if b[1] is not None:
        end, gen = b[1], b[2]
        content = b[3] if b[3] is not None else a[3]
    else:
        end = gen = content = None
    return (a[0], end, gen, content, a[4] or b[4], a[5] or b[5], a[6] | b[6], a[7] | b[7])


def compose_b(a, b):
    """Draft B's table: the mask resets at a new lifetime and a change clears the flags. Used
    only to show that both extra rules are redundant (identical results)."""
    if a[1] != b[0]:
        raise MergeError("lifetime")
    if b[1] is not None:
        end, gen = b[1], b[2]
        content = b[3] if b[3] is not None else a[3]
    else:
        end = gen = content = None
    born = a[4] or b[4]
    chg = a[5] or b[5]
    mask = FULL if b[4] else (a[6] | b[6])
    flags = 0 if chg else (a[7] | b[7])
    return (a[0], end, gen, content, born, chg, mask, flags)


def compose_maps(fx, fy):
    out = dict(fx)
    for k, b in fy.items():
        a = fx.get(k)
        out[k] = b if a is None else compose(a, b)
    return out


def encode(frm, to, fr, entries, bodies, despawned, events):
    retired, changed, kept = [], [], []
    for k in sorted(fr, key=korder):
        start, end, gen, content, born, chg, mask, flags = fr[k]
        if start is not None and (end is None or born):
            retired.append((k, start))
        if end is not None:
            if chg:
                if content is None:
                    raise MergeError("changed without content")
                changed.append((k, end, gen, mask, born, content))
            else:
                if flags == 0:
                    raise AssertionError("unreachable: listed, unchanged and no flag")
                kept.append((k, end, gen, flags, content[1] if flags & REP else None))
    return Epoch(frm, to, retired, changed, kept, entries, bodies, despawned, events)


def body_frags(e):
    f = {}
    for bid, born, geom, pp, p in e.bodies:
        f[bid] = (not born, True, born, geom if born else None, pp, p)
    for bid in e.despawned:
        f[bid] = (True, False, False, None, None, None)
    return f


def body_compose(a, b):
    if a[1] != b[0]:
        raise MergeError("body lifetime")
    born = a[2] or b[2]
    geom = a[3] if a[2] else b[3]
    return (a[0], b[1], born, geom, b[4], b[5])


def merge(x, y):
    """Section 8: a pure function of (x, y)."""
    if y.frm is None:
        raise MergeError("image on the right")
    if y.frm != x.to:
        raise MergeError("not contiguous")
    fr = compose_maps(frags_of(x), frags_of(y))
    ent = dict(x.entries)
    ent.update(y.entries)
    entries = sorted(ent.items(), key=lambda t: korder(t[0]))
    bx, by = body_frags(x), body_frags(y)
    bf = dict(bx)
    for bid, b in by.items():
        a = bx.get(bid)
        bf[bid] = b if a is None else body_compose(a, b)
    bodies, despawned = [], []
    for bid in sorted(bf):
        s, en, born, geom, pp, p = bf[bid]
        if en:
            bodies.append((bid, born, geom if born else (), pp, p))
        elif s:
            despawned.append(bid)
    events = x.events + y.events
    if x.frm is None:
        return normalize(x.frm, y.to, fr, ent, entries, bodies)
    return encode(x.frm, y.to, fr, entries, bodies, despawned, events)


def normalize(frm, to, fr, ent, entries, bodies):
    """The result of merge(image, y) is an image: every live brick of a Node chunk is born."""
    changed = []
    for k in sorted(fr, key=korder):
        start, end, gen, content, born, chg, mask, flags = fr[k]
        if end is None:
            continue
        e = ent[chunk_of(k)]
        if e[0] == "U":
            # implied by the Uniform entry; validation: id B + n2, generation 1, Uniform(m)
            if end != e[2] + n2(k) or gen != 1 or (content is not None and content != ("U", e[1])):
                raise MergeError("brick of a Uniform chunk disagrees with its entry")
            continue
        if content is None:
            raise MergeError("missing content in an image")
        changed.append((k, end, gen, FULL, True, content))
    nb = []
    for bid, born, geom, pp, p in bodies:
        if not born:
            raise MergeError("body without geometry in an image")
        nb.append((bid, True, geom, pp, p))
    return Epoch(None, to, [], changed, [], entries, nb, [], [])


def fold(eps):
    acc = eps[0]
    for e in eps[1:]:
        acc = merge(acc, e)
    return acc


def fold_right(eps):
    acc = eps[-1]
    for e in reversed(eps[:-1]):
        acc = merge(e, acc)
    return acc


def fold_random(eps, rng):
    items = list(eps)
    while len(items) > 1:
        i = rng.randrange(len(items) - 1)
        items[i:i + 2] = [merge(items[i], items[i + 1])]
    return items[0]


class BinaryCounterFold:
    """Pending epoch as a stack of runs merged like a binary counter (any bracketing is equal)."""

    def __init__(self):
        self.runs = []   # list of (count, epoch)

    def push(self, e):
        self.runs.append((1, e))
        while len(self.runs) >= 2 and self.runs[-1][0] == self.runs[-2][0]:
            (n1, a), (n2_, b) = self.runs[-2], self.runs[-1]
            self.runs[-2:] = [(n1 + n2_, merge(a, b))]

    def take(self):
        if not self.runs:
            return None
        acc = self.runs[0][1]
        for _, e in self.runs[1:]:
            acc = merge(acc, e)
        self.runs = []
        return acc

    def size(self):
        return sum(e.size() for _, e in self.runs)

    def __bool__(self):
        return bool(self.runs)


# --------------------------------------------------------------------------------------------
# Validation (section 2, "Canonical form").
# --------------------------------------------------------------------------------------------
def validate(e):
    for lst in (e.retired, e.changed, e.kept, e.entries):
        ks = [korder(r[0]) for r in lst]
        assert ks == sorted(ks) and len(set(ks)) == len(ks), "V1 order"
    ck = {r[0] for r in e.changed}
    kk = {r[0] for r in e.kept}
    rk = {r[0] for r in e.retired}
    assert not (ck & kk), "V2"
    assert not (rk & kk), "V2b"
    for k, i, g, m, born, c in e.changed:
        if k in rk:
            assert born, "V3"
        assert (m == FULL) if born else (m != 0), "V4"
        assert c is not None
        if c[0] == "U":
            assert c[1] != 0
    for k, i, g, f, um in e.kept:
        assert f in (1, 2, 3), "V5"
        assert (um is not None) == bool(f & REP)
    live = [r[1] for r in e.changed] + [r[1] for r in e.kept]
    assert len(live) == len(set(live)), "V6 live ids"
    rids = [r[1] for r in e.retired]
    assert len(rids) == len(set(rids)), "V6 retired ids"
    if e.frm is None:
        assert not e.retired and not e.kept and all(r[4] for r in e.changed), "V9 image"
        assert {c for c, _ in e.entries} == set(CHUNKS), "image lists every chunk"
        for k, i, g, m, born, c in e.changed:
            assert dict(e.entries)[chunk_of(k)][0] == "N", "image bricks only in Node chunks"
    else:
        assert e.frm <= e.to
        for c, en in e.entries:
            assert en[0] != "U", "no Uniform end entry in a transition from a state (M1)"
    for t in e.events:
        assert e.frm is not None and e.frm < t[0] <= e.to


# --------------------------------------------------------------------------------------------
# Reference consumer (section 8.4): full mirror of the presented world plus the "dirty" effect.
# --------------------------------------------------------------------------------------------
class Mirror:
    def __init__(self):
        self.bricks = {}
        self.entries = {}
        self.bodies = {}
        self.to = None
        self.dirty = {}

    def copy(self):
        m = Mirror()
        m.bricks, m.entries, m.bodies = dict(self.bricks), dict(self.entries), dict(self.bodies)
        m.to, m.dirty = self.to, dict(self.dirty)
        return m

    def ack(self):
        self.dirty = {}

    def _touch(self, k):
        if k not in self.dirty:
            cur = self.bricks.get(k)
            self.dirty[k] = [cur[0] if cur else None, False, False, 0, 0]
        return self.dirty[k]

    def apply(self, T):
        if T.frm is None:
            self.bricks, self.entries, self.bodies, self.dirty = {}, {}, {}, {}
        elif self.to != T.frm:
            raise MergeError("consumer at %r, transition from %r" % (self.to, T.frm))
        for c, e in T.entries:
            self.entries[c] = e
        if T.frm is None:
            for c, e in T.entries:
                if e[0] == "U":
                    for i, k in enumerate(CHUNK_BRICKS[c]):
                        self.bricks[k] = (e[2] + i, 1, ("U", e[1]))
                        self.dirty[k] = [None, True, True, FULL, 0]
        for k, i in T.retired:                         # C4: retirements first
            cur = self.bricks.get(k)
            if cur is None or cur[0] != i:
                raise MergeError("retire of an id the consumer does not hold")
            self._touch(k)
            del self.bricks[k]
        for k, i, g, m, born, c in T.changed:
            cur = self.bricks.get(k)
            d = self._touch(k)
            if born:
                if cur is not None:
                    raise MergeError("born into an occupied key")
                d[1], d[2], d[3], d[4] = True, True, FULL, 0
            else:
                if cur is None or cur[0] != i:
                    raise MergeError("change of an id the consumer does not hold")
                d[2] = True
                d[3] = FULL if d[1] else (d[3] | m)
                d[4] = 0
            self.bricks[k] = (i, g, c)
        for k, i, g, f, um in T.kept:
            cur = self.bricks.get(k)
            if cur is None or cur[0] != i or cur[1] != g:
                raise MergeError("kept brick disagrees")
            if f & REP and cur[2] != ("U", um):
                raise MergeError("representation content disagrees")
            d = self._touch(k)
            if not d[2]:
                d[4] |= f
        ids = [v[0] for v in self.bricks.values()]
        if len(ids) != len(set(ids)):
            raise MergeError("one id at two keys")
        for k in [k for k, d in self.dirty.items() if d[0] is None and k not in self.bricks]:
            del self.dirty[k]                           # lived and died inside: invisible
        # bodies
        listed = set()
        for bid in T.despawned:
            if bid not in self.bodies:
                raise MergeError("despawn of an unknown body")
            del self.bodies[bid]
        for bid, born, geom, pp, p in T.bodies:
            listed.add(bid)
            if born:
                if bid in self.bodies:
                    raise MergeError("body born twice")
                self.bodies[bid] = (geom, pp, p)
            else:
                if bid not in self.bodies:
                    raise MergeError("pose of an unknown body")
                self.bodies[bid] = (self.bodies[bid][0], pp, p)
        if set(self.bodies) != listed:
            raise MergeError("body set differs from the listed state")
        self.to = T.to

    def effect(self):
        out = {}
        for k, d in self.dirty.items():
            cur = self.bricks.get(k)
            out[k] = (d[0], None) if cur is None else (d[0], cur[0], d[1], d[2], d[3], d[4])
        return out

    def projection(self):
        return proj_digest(self.bricks, self.entries,
                           {b: (v[0], v[2]) for b, v in self.bodies.items()})


def proj_digest(bricks, entries, bodies):
    h = hashlib.sha256()
    for k in sorted(bricks, key=korder):
        h.update(repr((k, bricks[k])).encode())
    for c in sorted(entries, key=korder):
        h.update(repr((c, entries[c])).encode())
    for b in sorted(bodies):
        h.update(repr((b, bodies[b])).encode())
    return h.hexdigest()


# --------------------------------------------------------------------------------------------
# Producer (section 5) and the image builder.
# --------------------------------------------------------------------------------------------
def delta_frags(d):
    f = {}
    for k, i in d["retired"]:
        f[k] = (i, None, None, None, False, False, 0, 0)
    for k, i, g, m in d["changed"]:
        if k in d["alloc_set"]:
            f[k] = (None, i, None, None, True, True, FULL, 0)
        else:
            f[k] = (i, i, None, None, False, True, m, 0)
    for k, i in d["exposure"]:
        f[k] = (i, i, None, None, False, False, 0, EXP)
    return f


def finish_frags(world, fr, chunks):
    """T9: read id, generation and content once; add REPRESENTATION entries."""
    out = {}
    for k, f in fr.items():
        start, end, _g, _c, born, chg, mask, flags = f
        if end is None:
            out[k] = f
            continue
        st = world.brick_state(k)
        assert st is not None and st[0] == end, "producer: world id differs from the delta"
        out[k] = (start, end, st[1], st[2] if chg else None, born, chg, mask, flags)
    for c in chunks:
        if world.kind[c][0] != "N":
            continue
        for k in CHUNK_BRICKS[c]:
            st = world.brick_state(k)
            if st is None:
                continue
            f = out.get(k)
            if f is not None and f[5]:
                continue
            assert st[2][0] == "U", "an unlisted brick of a converted chunk is uniform"
            if f is None:
                out[k] = (st[0], st[0], st[1], st[2], False, False, 0, REP)
            else:
                out[k] = (f[0], f[1], f[2], st[2], False, False, 0, f[7] | REP)
    return out


def build_image(world, t, bodies):
    changed = []
    for c in CHUNKS:
        if world.kind[c][0] == "N":
            for k in sorted(CHUNK_BRICKS[c], key=korder):
                st = world.brick_state(k)
                if st:
                    changed.append((k, st[0], st[1], FULL, True, st[2]))
    changed.sort(key=lambda r: korder(r[0]))
    entries = [(c, world.entry(c)) for c in CHUNKS]
    bl = [(bid, True, b["geom"], b["pose_prev"], b["pose"]) for bid, b in sorted(bodies.items())]
    return Epoch(None, t, [], changed, [], entries, bl, [], [])


class Producer:
    """Owned by the simulation. Never sees a consumer, a camera, a time or a thread id."""

    def __init__(self, world, log, bodies, stats, check_multi_apply):
        self.world, self.log, self.stats = world, log, stats
        self.tick = 0
        self.last_seq = world.apply_seq
        self.fr, self.chunks = {}, set()
        self.check_multi_apply = check_multi_apply
        self.per_apply = []
        img = build_image(world, 0, bodies)
        log.put_image(img)
        self.first_image = img

    def add_apply(self, delta):
        assert delta["apply_seq"] == self.last_seq + 1 == self.world.apply_seq, "apply guard"
        self.last_seq += 1
        self.fr = compose_maps(self.fr, delta_frags(delta))
        self.chunks |= set(delta["changed_entries"])
        if self.check_multi_apply:   # a per-apply epoch, content read right after the apply
            fr1 = finish_frags(self.world, delta_frags(delta), set(delta["changed_entries"]))
            ents = [(c, self.world.entry(c)) for c in delta["changed_entries"]]
            n = len(self.per_apply)
            self.per_apply.append(encode(self.tick * 16 + n, self.tick * 16 + n + 1, fr1, ents,
                                         [], [], []))

    def finish_tick(self, tick, bodies, despawned, events):
        assert self.world.apply_seq == self.last_seq and tick == self.tick + 1, "tick guard"
        fr = finish_frags(self.world, self.fr, self.chunks)
        entries = [(c, self.world.entry(c)) for c in sorted(self.chunks, key=korder)]
        bl = [(bid, b["born"] == tick, b["geom"] if b["born"] == tick else (), b["pose_prev"],
               b["pose"]) for bid, b in sorted(bodies.items())]
        e = encode(tick - 1, tick, fr, entries, bl, sorted(despawned), list(events))
        validate(e)
        if self.check_multi_apply and self.per_apply:
            m = fold(self.per_apply)
            assert (m.retired, m.changed, m.kept, m.entries) == \
                (e.retired, e.changed, e.kept, e.entries), "multi-apply equivalence (V7)"
            self.stats["multi_apply_checked"] += 1
            self.stats["multi_apply_max"] = max(self.stats["multi_apply_max"],
                                                len(self.per_apply))
        self.per_apply = []
        self.fr, self.chunks = {}, set()
        self.tick = tick
        self.log.publish(e)
        if self.log.take_image_request():
            self.log.put_image(build_image(self.world, tick, bodies))
            self.stats["images_built"] += 1
        return e


# --------------------------------------------------------------------------------------------
# The log (section 6): bounded by count and bytes; the producer never waits.
# --------------------------------------------------------------------------------------------
class Lagged(Exception):
    def __init__(self, oldest_from):
        super().__init__()
        self.oldest_from = oldest_from


class EpochLog:
    def __init__(self, r_n, r_b, stats):
        # one byte budget r_b, split: 3/4 for the queue, 1/4 for the stash (section 6)
        self.r_n, self.r_b = r_n, r_b
        self.r_q = r_b * 3 // 4
        self.r_s = r_b - self.r_q
        self.q = deque()
        self.bytes = 0
        self.stash = deque()
        self.stash_bytes = 0
        self.lock_held = False          # set by the harness: a consumer holds the lock
        self.image = None
        self.image_req = False          # an AtomicBool in the engine
        self.stash_image = None
        self.stats = stats

    # producer side -------------------------------------------------------------------------
    def publish(self, e):
        self.stash.append(e)
        self.stash_bytes += e.size()
        if self.lock_held:                                    # try_lock failed: keep, never wait
            self.stats["stash_publishes"] += 1
            while len(self.stash) > 1 and (len(self.stash) > self.r_n
                                           or self.stash_bytes > self.r_s):
                old = self.stash.popleft()
                self.stash_bytes -= old.size()
                self.stats["stash_drops"] += 1
            assert self.stash_bytes <= self.r_s or len(self.stash) == 1, "stash bound"
            self.stats["stash_peak"] = max(self.stats["stash_peak"], self.stash_bytes)
            self.stats["log_total_peak"] = max(self.stats["log_total_peak"],
                                               self.bytes + self.stash_bytes)
            return
        if self.stash and self.q and self.stash[0].frm != self.q[-1].to:
            self.q.clear()                                    # a stash drop left a gap
            self.bytes = 0
            self.stats["gap_clears"] += 1
        while self.stash:
            x = self.stash.popleft()
            self.q.append(x)
            self.bytes += x.size()
        self.stash_bytes = 0
        if self.stash_image is not None:
            self.image, self.stash_image = self.stash_image, None
        self.stats["log_total_peak"] = max(self.stats["log_total_peak"], self.bytes)
        while len(self.q) > 1 and (len(self.q) > self.r_n or self.bytes > self.r_q):
            reason = "count" if len(self.q) > self.r_n else "bytes"
            self.stats["evict_" + reason] += 1
            old = self.q.popleft()
            self.bytes -= old.size()
        assert self.bytes <= self.r_q or len(self.q) == 1, "queue bound"
        assert len(self.q) <= self.r_n
        self.stats["log_peak"] = max(self.stats["log_peak"], self.bytes)
        if self.image is not None and self.q[0].frm > self.image.to:
            self.image = None                                 # I(t) can no longer be continued

    def take_image_request(self):
        r = self.image_req
        self.image_req = False
        return r

    def put_image(self, img):
        if self.lock_held:
            self.stash_image = img
        else:
            self.image = img

    # consumer side -------------------------------------------------------------------------
    def pull_since(self, last_to):
        if not self.q or self.q[-1].to <= last_to:
            return []
        if self.q[0].frm > last_to:
            raise Lagged(self.q[0].frm)
        return [e for e in self.q if e.to > last_to]

    def get(self, to):
        for e in self.q:
            if e.to == to:
                return e
        return None

    def request_image(self):
        self.image_req = True


# --------------------------------------------------------------------------------------------
# The simulation (deterministic; reads nothing from consumers).
# --------------------------------------------------------------------------------------------
class Sim:
    def __init__(self, seed, gen_mod):
        self.rng = random.Random(seed)
        self.world = World(seed, gen_mod)
        self.bodies = {}
        self.next_body = 1
        self.tick = 0
        self.bulk = deque()
        self.pose_hist = {0: {}}

    def projection(self):
        bricks = {k: self.world.brick_state(k) for k in BRICKS if self.world.nonempty(k)}
        entries = {c: self.world.entry(c) for c in CHUNKS}
        bodies = {bid: (b["geom"], b["pose"]) for bid, b in self.bodies.items()}
        return proj_digest(bricks, entries, bodies)

    def rand_box(self, big=False):
        r = self.rng
        sx = r.randint(4, 10) if big else r.randint(1, 3)
        sy = r.randint(2, 6) if big else r.randint(1, 3)
        sz = r.randint(4, 10) if big else r.randint(1, 3)
        x0 = r.randint(0, CX * BPC * VPB - 1)
        y0 = r.randint(0, CY * BPC * VPB - 1)
        z0 = r.randint(0, CZ * BPC * VPB - 1)
        return (x0, y0, z0, x0 + sx, y0 + sy, z0 + sz)

    def step(self, producer):
        """One tick T1..T9. Returns the published epoch."""
        r = self.rng
        t = self.tick + 1
        events = []
        seq = [0]

        def emit(kind, n):
            events.append((t, seq[0], kind, n))
            seq[0] += 1

        # T1/T2: commands -> ops; big ops are sliced into per-chunk boxes (Morton order)
        t3_ops = []
        for _ in range(r.choice([0, 0, 1, 1, 2, 3])):
            if r.random() < 0.5:
                t3_ops.append(("carve", self.rand_box()))
            else:
                t3_ops.append(("fill", self.rand_box(), r.randint(1, 3),
                               r.choice(["any", "empty"])))
        if r.random() < 0.03:                      # a bulk edit, sliced over ticks
            box = self.rand_box(big=True)
            op = r.choice(["carve", "fill"])
            slices = []
            for c in CHUNKS:
                x0, y0, z0 = (c[0] * BPC * VPB, c[1] * BPC * VPB, c[2] * BPC * VPB)
                x1, y1, z1 = x0 + BPC * VPB, y0 + BPC * VPB, z0 + BPC * VPB
                ix = (max(x0, box[0]), max(y0, box[1]), max(z0, box[2]),
                      min(x1, box[3]), min(y1, box[4]), min(z1, box[5]))
                if ix[0] < ix[3] and ix[1] < ix[4] and ix[2] < ix[5]:
                    slices.append(("carve", ix) if op == "carve" else ("fill", ix, 2, "any"))
            self.bulk.extend(slices)
        for _ in range(min(len(self.bulk), r.choice([1, 2, 3]))):
            t3_ops.append(self.bulk.popleft())
        if r.random() < 0.01:                      # a burst: a whole layer carved or filled
            y = r.randint(0, CY * BPC * VPB - 2)
            if r.random() < 0.5:
                t3_ops.append(("carve", (0, y, 0, 16, y + 2, 16)))
            else:
                t3_ops.append(("fill", (0, y, 0, 16, y + 2, 16), r.randint(1, 3), "any"))
        if t3_ops:
            d, ev = self.world.apply(t3_ops)
            producer.add_apply(d)
            for e in ev:
                emit(e[0], 1)
        # T4: extraction (a new body) and bake (a body leaves), in one apply
        t4_ops, spawned, despawned = [], [], []
        if r.random() < 0.08:
            geom = []
            t4_ops.append(("extract", self.rand_box(), geom))
            spawned.append(geom)
        if self.bodies and r.random() < 0.06:
            bid = r.choice(sorted(self.bodies))
            t4_ops.append(("bake", self.bodies[bid]["geom"]))
            despawned.append(bid)
        if t4_ops:
            d, ev = self.world.apply(t4_ops)
            producer.add_apply(d)
            for e in ev:
                emit(e[0], e[1])
        for bid in despawned:
            del self.bodies[bid]
        for geom in spawned:
            if geom:
                bid = self.next_body
                self.next_body += 1
                p = (bid * 7 + t) % 97
                self.bodies[bid] = {"geom": tuple(geom), "born": t, "pose": p, "pose_prev": p}
        # T5: poses
        for bid, b in self.bodies.items():
            if b["born"] != t:
                b["pose_prev"] = b["pose"]
                b["pose"] = (b["pose"] * 31 + t) % 1009
        # T6: granular write-back (a fill), sometimes
        if r.random() < 0.15:
            d, ev = self.world.apply([("fill", self.rand_box(), 1, "empty")])
            producer.add_apply(d)
            emit("writeback", 1)
        self.tick = t
        self.pose_hist[t] = {bid: b["pose"] for bid, b in self.bodies.items()}
        self.pose_hist.pop(t - 3000, None)
        return producer.finish_tick(t, self.bodies, despawned, events)


# --------------------------------------------------------------------------------------------
# Consumers (section 7).
# --------------------------------------------------------------------------------------------
class Checker:
    """Holds the simulation's truth per tick, for checks only."""

    def __init__(self):
        self.proj = {}
        self.pose = None
        self.emitted = []
        self.history = {}

    def check_state(self, mirror, who):
        want = self.proj.get(mirror.to)
        assert want is not None, (who, mirror.to)
        got = mirror.projection()
        assert got == want, "%s shows a state that is no S(t): ghost or hole at %d" % (who,
                                                                                         mirror.to)


class RenderConsumer:
    """Atomic, coalescing; 2 frames per tick (120 Hz); upload budget per frame; C3 and C5."""

    def __init__(self, name, log, chk, rng, budget, stalls, fold_kind, stats, check_seq_every):
        self.name, self.log, self.chk, self.rng = name, log, chk, rng
        self.budget, self.stalls, self.fold_kind, self.stats = budget, stalls, fold_kind, stats
        self.presented = Mirror()
        self.F = None
        self.F_left = 0
        self.F_parts = []
        self.pending = BinaryCounterFold() if fold_kind == "binary" else None
        self.pending_list = []
        self.pending_left = None
        self.last = None
        self.waiting = None
        self.frame = 0
        self.check_seq_every = check_seq_every
        self.held = []          # pulled Arcs not yet folded (pinned)
        self.start()

    def start(self):
        self.waiting = -1       # use the genesis image from the slot

    def upload_bytes(self, e):
        return sum(content_len(r[5]) + 8 for r in e.changed) + 8 * len(e.entries) + \
            4 * (len(e.retired) + len(e.kept)) + 24 * len(e.bodies)

    def pend_push(self, e):
        if self.fold_kind == "binary":
            self.pending.push(e)
        else:
            self.pending_left = e if self.pending_left is None else merge(self.pending_left, e)
        self.F_parts.append(e)

    def pend_take(self):
        if self.fold_kind == "binary":
            return self.pending.take()
        p, self.pending_left = self.pending_left, None
        return p

    def held_bytes(self):
        s = 0
        if self.F is not None:
            s += self.F.size()
        if self.fold_kind == "binary":
            s += self.pending.size()
        elif self.pending_left is not None:
            s += self.pending_left.size()
        return s

    def objects(self):
        out = []
        if self.F is not None:
            out.append(self.F)
        if self.fold_kind == "binary":
            out.extend(e for _, e in self.pending.runs)
        elif self.pending_left is not None:
            out.append(self.pending_left)
        return out

    def frame_step(self, tick):
        self.frame += 1
        if any(a <= self.frame < b for a, b in self.stalls):
            self.stats[self.name + "_stalled_frames"] += 1
            return
        if self.waiting is not None:
            img = self.log.image
            if img is None or img.to < self.waiting:
                if img is None or self.log.q and self.log.q[0].frm > img.to:
                    self.log.request_image()
                return
            self.F, self.F_left, self.F_parts = img, self.upload_bytes(img), []
            self.F_image = True
            self.last = img.to
            self.waiting = None
        try:
            got = self.log.pull_since(self.last)
        except Lagged:
            self.stats[self.name + "_resyncs"] += 1
            self.F = None
            if self.fold_kind == "binary":
                self.pending = BinaryCounterFold()
            self.pending_left = None
            self.F_parts = []
            self.waiting = tick
            self.log.request_image()
            return
        for e in got:
            self.pend_push(e)
            self.last = e.to
        if self.F is None:
            p = self.pend_take()
            if p is not None:
                parts = self.F_parts
                self.F_parts = []
                if self.check_seq_every and self.rng.random() < self.check_seq_every:
                    self.check_sequential(parts, p)
                self.F, self.F_left = p, self.upload_bytes(p)
                self.F_image = False
                self.stats[self.name + "_max_frozen_ticks"] = max(
                    self.stats[self.name + "_max_frozen_ticks"], p.to - (p.frm or 0))
        if self.F is not None:
            self.F_left -= self.budget
            if self.F_left <= 0:
                self.switch()
        for x in self.objects():
            assert voxel_size(x) <= VOXEL_UB, "a held transition exceeds the extent bound"
        self.stats[self.name + "_peak_bytes"] = max(self.stats[self.name + "_peak_bytes"],
                                                     self.held_bytes())
        lag = tick - (self.presented.to or 0)
        self.stats[self.name + "_max_lag_ticks"] = max(self.stats[self.name + "_max_lag_ticks"],
                                                        lag)

    def check_sequential(self, parts, folded):
        """(b): applying the parts one by one equals applying their fold (state and effect)."""
        a = self.presented.copy()
        a.ack()
        b = a.copy()
        for e in parts:
            a.apply(e)
        b.apply(folded)
        assert a.projection() == b.projection(), "sequential equivalence: state"
        assert a.effect() == b.effect(), "sequential equivalence: effect"
        self.stats["seq_equiv_checked"] += 1
        self.stats["seq_equiv_max_parts"] = max(self.stats["seq_equiv_max_parts"], len(parts))

    def switch(self):
        F = self.F
        self.presented.ack()
        self.presented.apply(F)                  # C4: atomic switch, after full residency
        self.chk.check_state(self.presented, self.name)
        b = F.to
        for bid, born, geom, pp, p in F.bodies:  # interpolation endpoints (section 7)
            assert p == self.chk.pose[b][bid], "pose at b"
            prev = self.chk.pose.get(b - 1, {})
            if bid in prev:
                assert pp == prev[bid], "pose at b-1"
            else:
                assert pp == p, "a body born at b has its spawn pose twice"
        self.stats[self.name + "_switches"] += 1
        self.stats[self.name + "_switched_images"] += 1 if self.F_image else 0
        self.F = None


class GeoConsumer:
    """Audio geometry: atomic; applies epochs one by one, drops to coalescing when behind."""

    def __init__(self, log, chk, rng, stalls, stats):
        self.log, self.chk, self.rng, self.stalls, self.stats = log, chk, rng, stalls, stats
        self.m = Mirror()
        self.m.apply(log.image)
        self.last = log.image.to
        self.skip = 0
        self.waiting = None

    def tick_step(self, tick):
        if any(a <= tick < b for a, b in self.stalls):
            return
        if self.skip > 0:
            self.skip -= 1
            return
        if self.rng.random() < 0.05:
            self.skip = self.rng.randint(1, 30)
        if self.waiting is not None:
            img = self.log.image
            if img is None or img.to < self.waiting:
                self.log.request_image()
                return
            self.m.apply(img)
            self.chk.check_state(self.m, "audio_geo")
            self.last = img.to
            self.waiting = None
        try:
            got = self.log.pull_since(self.last)
        except Lagged:
            self.stats["audio_geo_resyncs"] += 1
            self.waiting = tick
            self.log.request_image()
            return
        if not got:
            return
        if len(got) == 1:
            self.m.apply(got[0])
            self.stats["audio_geo_single"] += 1
        else:
            self.m.apply(fold(got))
            self.stats["audio_geo_coalesced"] += 1
            self.stats["audio_geo_max_fold"] = max(self.stats["audio_geo_max_fold"], len(got))
        self.chk.check_state(self.m, "audio_geo")
        self.last = got[-1].to


class AudioEventConsumer:
    """Audio worker: pulls epochs in order, copies fixed-size event records into an SPSC ring.
    The real-time side only pops the ring; it never holds an epoch."""

    def __init__(self, log, chk, rng, stalls, stats, ring_cap=4096):
        self.log, self.chk, self.rng, self.stalls, self.stats = log, chk, rng, stalls, stats
        self.last = log.image.to
        self.ring = deque()
        self.ring_cap = ring_cap
        self.received = []
        self.gaps = []
        self.skip = 0

    def worker_step(self, tick):
        if any(a <= tick < b for a, b in self.stalls):
            return
        if self.skip > 0:
            self.skip -= 1
            return
        if self.rng.random() < 0.05:
            self.skip = self.rng.randint(1, 20)
        try:
            got = self.log.pull_since(self.last)
        except Lagged as lg:
            self.gaps.append((self.last + 1, lg.oldest_from))     # ticks lost, counted
            self.stats["audio_event_gaps"] += 1
            self.last = lg.oldest_from
            got = self.log.pull_since(self.last)
        for e in got:
            for ev in e.events:
                assert len(self.ring) < self.ring_cap
                self.ring.append(ev)
            self.last = e.to

    def realtime_step(self):
        while self.ring:
            self.received.append(self.ring.popleft())

    def verify(self):
        lost = set()
        for a, b in self.gaps:
            lost.update(range(a, b + 1))
        assert not self.ring
        want = [ev for ev in self.chk.emitted if ev[0] not in lost and ev[0] <= self.last]
        got = self.received
        assert got == want, "audio events: not exactly once in order"
        n_lost = sum(1 for ev in self.chk.emitted if ev[0] in lost)
        self.pending = sum(1 for ev in self.chk.emitted if ev[0] > self.last)
        return len(got), n_lost, sum(b - a + 1 for a, b in self.gaps)


# --------------------------------------------------------------------------------------------
# A run.
# --------------------------------------------------------------------------------------------
def new_stats():
    from collections import Counter
    return Counter()


def run(sim_seed, n_ticks, consumers_seed, gen_mod, *, consumers=True, r_n=64, r_b=64 * 1024,
        render_stall_frames=None, geo_stall=None, ev_stall=None, lock_storm=None,
        check_every_tick=True, check_seq=0.25, budget=600):
    stats = new_stats()
    log = EpochLog(r_n, r_b, stats)
    sim = Sim(sim_seed, gen_mod)
    chk = Checker()
    chk.pose = sim.pose_hist
    producer = Producer(sim.world, log, sim.bodies, stats, check_multi_apply=check_every_tick)
    chk.proj[0] = sim.projection()
    crng = random.Random(consumers_seed)
    render = geo = aev = None
    renders = []
    if consumers:
        renders = [
            RenderConsumer("render", log, chk, random.Random(crng.random()), budget,
                           [render_stall_frames] if render_stall_frames else [], "binary", stats,
                           check_seq),
            RenderConsumer("render_left", log, chk, random.Random(crng.random()), budget // 2,
                           [], "left", stats, check_seq),
        ]
        render = renders[0]
        geo = GeoConsumer(log, chk, random.Random(crng.random()),
                          [geo_stall] if geo_stall else [], stats)
        aev = AudioEventConsumer(log, chk, random.Random(crng.random()),
                                 [ev_stall] if ev_stall else [], stats)
    recorder_mirror = Mirror()
    recorder_mirror.apply(producer.first_image)
    running_image = producer.first_image
    digests = []
    projections = []
    mem_peak = 0
    image_peak = 0
    t0 = time.time()
    for t in range(1, n_ticks + 1):
        log.lock_held = consumers and crng.random() < 0.03   # a consumer is cloning Arcs
        if lock_storm and lock_storm[0] <= t < lock_storm[1]:
            log.lock_held = True
        e = sim.step(producer)
        log.lock_held = False
        chk.proj[t] = sim.projection()
        chk.proj.pop(t - 2000, None)
        chk.emitted.extend(e.events)
        # offline recorder (the runner waits for it): every epoch, in order
        recorder_mirror.apply(e)
        assert recorder_mirror.projection() == chk.proj[t], "recorder: E(N) does not reach S(N)"
        digests.append(e.digest())
        stats["epoch_bytes_total"] += e.size()
        stats["epoch_bytes_max"] = max(stats["epoch_bytes_max"], e.size())
        projections.append(chk.proj[t])
        chk.history[t] = e
        chk.history.pop(t - 300, None)
        if check_every_tick:
            running_image = merge(running_image, e)              # P5: image coherence
            fresh = build_image(sim.world, t, sim.bodies)
            assert running_image.stream() == fresh.stream(), "image coherence at %d" % t
            stats["image_coherence_checked"] += 1
            if log.image is not None and log.image.to == t:
                assert log.image.stream() == fresh.stream()
        if consumers:
            for f in range(2):
                for rc in renders:
                    rc.frame_step(t)
            geo.tick_step(t)
            aev.worker_step(t)
            aev.realtime_step()
            if crng.random() < 0.1 and len(log.q) >= 3:        # VXP between ticks
                qs = list(log.q)
                a = crng.randrange(len(qs) - 1)
                b = crng.randrange(a + 1, min(len(qs), a + 24))
                rng_ = qs[a:b + 1]
                got = log.get(rng_[-1].to)
                assert got is chk.history[got.to]
                f1 = fold(rng_)
                f2 = fold_random(rng_, crng)
                f3 = fold_right(rng_)
                assert f1.stream() == f2.stream() == f3.stream(), "associativity (VXP range)"
                validate(f1)
                stats["vxp_ranges"] += 1
        # memory: distinct epoch objects alive in the log, the image slot and consumers
        objs = {id(x): x for x in log.q}
        for x in log.stash:
            objs[id(x)] = x
        if log.image is not None:
            objs[id(log.image)] = log.image
            image_peak = max(image_peak, log.image.size())
        for rc in renders:
            for x in rc.objects():
                objs[id(x)] = x
        total = sum(x.size() for x in objs.values())
        mem_peak = max(mem_peak, total)
    res = {"stats": stats, "digests": digests, "projections": projections,
           "mem_peak": mem_peak, "image_peak": image_peak, "secs": time.time() - t0,
           "events_emitted": len(chk.emitted), "history": chk.history}
    if consumers:
        n_ok, n_lost, ticks_lost = aev.verify()
        res["audio"] = (n_ok, n_lost, ticks_lost, len(aev.gaps))
        res["render_peak"] = stats["render_peak_bytes"]
    return res


# --------------------------------------------------------------------------------------------
# (c) random associativity on real epochs, including images on the left.
# --------------------------------------------------------------------------------------------
def assoc_random(history, rng, n):
    ticks = sorted(history)
    ok = 0
    for _ in range(n):
        a = rng.randrange(len(ticks) - 3)
        b = min(len(ticks) - 1, a + rng.randint(2, 40))
        run_ = [history[ticks[i]] for i in range(a, b + 1)]
        l = fold(run_)
        assert l.stream() == fold_right(run_).stream() == fold_random(run_, rng).stream()
        bc = BinaryCounterFold()
        for e in run_:
            bc.push(e)
        assert bc.take().stream() == l.stream()
        for x in range(len(run_) - 2):                  # every adjacent triple
            A, B, C = run_[x:x + 3]
            assert merge(merge(A, B), C).stream() == merge(A, merge(B, C)).stream()
        ok += 1
    return ok


# --------------------------------------------------------------------------------------------
# Exhaustive per-key check of the algebra (section 8.6): every net record that one to three
# applies can produce for one key, every pair and triple.
# --------------------------------------------------------------------------------------------
def exhaustive():
    IDS, GENS = (1, 2), (1, 2)
    CONTS = (("U", 1), ("P", b"a"), ("P", b"b"))
    MASKS = (1, 2)

    def single(s):
        """(fragment, end state) pairs that one apply can produce from state s (None or
        (id, gen, content, uniform_chunk))."""
        out = [(None, s)]                                    # untouched
        if s is None:
            for i, g, c in itertools.product(IDS, GENS, CONTS):
                out.append(((None, i, g, c, True, True, FULL, 0), (i, g, c, False)))
            return out
        i0, g0, c0, uni = s
        out.append(((i0, None, None, None, False, False, 0, 0), None))       # retired
        out.append(((i0, i0, g0, None, False, False, 0, EXP), s))            # exposure
        if uni:                                                              # chunk converts
            out.append(((i0, i0, g0, c0, False, False, 0, REP), (i0, g0, c0, False)))
            out.append(((i0, i0, g0, c0, False, False, 0, REP | EXP), (i0, g0, c0, False)))
        for g, c, m in itertools.product(GENS, CONTS, MASKS):
            out.append(((i0, i0, g, c, False, True, m, 0), (i0, g, c, False)))
        return out

    starts = [None] + [(i, g, c, u) for i, g, c in itertools.product(IDS, GENS, CONTS)
                       for u in (False, True) if not u or c[0] == "U"]
    nets = set()
    for s0 in starts:
        frontier = [(None, s0)]
        for _ in range(3):
            nxt = []
            for f, s in frontier:
                for d, s1 in single(s):
                    if d is None:
                        nf = f
                    elif f is None:
                        nf = d
                    else:
                        nf = compose(f, d)
                    if nf is not None:
                        nets.add(nf)
                    nxt.append((nf, s1))
            frontier = nxt
    nets = sorted(nets, key=repr)

    def to_epoch(f, frm):
        k = (0, 0, 0)
        return encode(frm, frm + 1, {k: f}, [], [], [], [])

    # distinct transitions: fragments that differ only in fields no encoding shows (for
    # example flags of a changed key) are the same epoch
    by_stream = {}
    for f in nets:
        e = to_epoch(f, 0)
        by_stream.setdefault(e.stream(), (f, e))
    eps = [by_stream[k] for k in sorted(by_stream)]
    # every per-key mirror state: a brick or empty, with every reachable dirty effect
    mstates = []
    for s in [None] + [(i, g, c) for i, g, c in itertools.product(IDS, GENS, CONTS)]:
        m = Mirror()
        m.to = 0
        if s is not None:
            m.bricks[(0, 0, 0)] = s
        mstates.append(m)

    def tapply(m, e):
        m2 = m.copy()
        try:
            m2.apply(e)
        except MergeError:
            return None
        return m2

    def at(e, frm):
        return Epoch(frm, frm + 1, e.retired, e.changed, e.kept, [], [], [], [])

    n_pairs = n_err = n_hom = 0
    merged = {}
    outcome = hashlib.sha256()
    for (fa, A), (fb, B) in itertools.product(eps, repeat=2):
        A0, B1 = at(A, 0), at(B, 1)
        try:
            AB = merge(A0, B1)
            validate(AB)
        except MergeError:
            AB = None
            n_err += 1
            for m in mstates:                    # sound errors
                r = tapply(m, A0)
                assert r is None or tapply(r, B1) is None, "false merge error"
        merged[(fa, fb)] = AB
        outcome.update(b"-" if AB is None else AB.stream())
        n_pairs += 1
        if AB is None:
            continue
        for m in mstates:                        # homomorphism, including the effect
            r = tapply(m, A0)
            lhs = None if r is None else tapply(r, B1)
            if lhs is None:
                continue
            rhs = tapply(m, AB)
            assert rhs is not None and lhs.projection() == rhs.projection() \
                and lhs.effect() == rhs.effect(), ("homomorphism", fa, fb)
            n_hom += 1
    n_tri = n_tri_eq = 0
    for (fa, A), (fb, B), (fc, C) in itertools.product(eps, repeat=3):
        A0, B1, C2 = at(A, 0), at(B, 1), at(C, 2)
        try:
            L = merge(merge(A0, B1), C2).stream()
        except MergeError:
            L = None
        try:
            R = merge(A0, merge(B1, C2)).stream()
        except MergeError:
            R = None
        n_tri += 1
        outcome.update(b"-" if L is None else L)
        if L == R:
            n_tri_eq += 1
            continue
        assert L is None or R is None, ("associativity", fa, fb, fc)
        for m in mstates:                        # one side errs: no state applies A, B, C
            r = tapply(m, A0)
            r = r and tapply(r, B1)
            r = r and tapply(r, C2)
            assert r is None, ("error sides", fa, fb, fc)
    return len(eps), n_pairs, n_err, n_hom, n_tri, n_tri_eq, outcome.hexdigest()


def negative_controls():
    """Plausible bugs the checks must catch: each mutated rule must fail some check."""
    global compose, encode
    good, good_enc = compose, encode
    results = {}

    def mask_replaced(a, b):
        r = good(a, b)
        return r[:6] + ((b[6] if b[5] else a[6]),) + r[7:]

    def no_born_or(a, b):
        r = good(a, b)
        return r[:4] + (b[4],) + r[5:]

    def flags_replaced(a, b):
        r = good(a, b)
        return r[:7] + ((b[7] if b[7] else a[7]),)

    def stale_content(a, b):
        r = good(a, b)
        if r[1] is not None and a[3] is not None:
            return r[:3] + (a[3],) + r[4:]
        return r

    def no_check(a, b):
        if a[1] != b[0]:
            a = (a[0], b[0]) + a[2:]
        return good(a, b)

    def retired_lost_on_rebirth(frm, to, fr, *rest):
        fr2 = {}
        for k, f in fr.items():
            if f[0] is not None and f[1] is not None and f[4]:
                f = (None,) + f[1:]            # forget the old lifetime's id
            fr2[k] = f
        return good_enc(frm, to, fr2, *rest)

    cases = (("mask replaced instead of ORed", mask_replaced, None),
             ("born not ORed", no_born_or, None),
             ("kept flags replaced instead of ORed", flags_replaced, None),
             ("earlier content kept over later content", stale_content, None),
             ("no lifetime check", no_check, None),
             ("retirement dropped when a key is re-born", None, retired_lost_on_rebirth))
    for name, bad, bad_enc in cases:
        compose = bad or good
        encode = bad_enc or good_enc
        try:
            exhaustive()
            results[name] = "NOT CAUGHT"
        except (AssertionError, MergeError):
            results[name] = "caught"
        finally:
            compose, encode = good, good_enc
    return results


# --------------------------------------------------------------------------------------------
def main():
    quick = "--quick" in sys.argv
    print("python", sys.version.split()[0], "| mode:", "quick" if quick else "full")
    check_xxh64()
    print("xxh64: vx-core's 8 published vectors reproduced")
    print("model world: %d chunks, %d brick keys, %d voxels per brick; voxel-part bound of any "
          "transition: %d B" % (len(CHUNKS), len(BRICKS), NV, VOXEL_UB))
    n_ticks = 900 if quick else 2400
    out = {}

    # 1. the exhaustive algebra check
    t0 = time.time()
    nets, pairs, errs, hom, tri, tri_eq, h = exhaustive()
    print("exhaustive per-key: %d net records; %d pairs (%d merge errors, all sound); "
          "%d homomorphism checks; %d triples, %d equal, rest error on one side with no "
          "valid state (%.1f s)" % (nets, pairs, errs, hom, tri, tri_eq, time.time() - t0))
    if not quick:
        global compose
        good = compose
        compose = compose_b
        try:
            hb = exhaustive()[-1]
        finally:
            compose = good
        print("draft B's extra rules (mask reset at a new lifetime, flags cleared by a change): "
              "%s results on every pair and triple" % ("IDENTICAL" if hb == h else "DIFFERENT"))
        assert hb == h
        nc = negative_controls()
        print("negative controls:", nc)
        assert all(v == "caught" for v in nc.values())

    # 2. the reference run: consumers with lags and stalls; the renderer stalls 2.5 s
    base = run(7, n_ticks, 101, 1 << 16, render_stall_frames=(600, 900), geo_stall=(500, 700),
               ev_stall=(1000, 1200), lock_storm=(300, 304))
    st = base["stats"]
    print("reference run: %d ticks in %.0f s" % (n_ticks, base["secs"]))
    for k in sorted(st):
        print("   %-34s %s" % (k, st[k]))
    print("   memory peak (distinct epochs alive): %d B; log peak %d B; image peak %d B" %
          (base["mem_peak"], st["log_peak"], base["image_peak"]))
    print("   audio events: %d delivered exactly once in order; %d lost in %d counted gaps "
          "(%d ticks)" % (base["audio"][0], base["audio"][1], base["audio"][3],
                          base["audio"][2]))
    rng = random.Random(5)
    n_assoc = assoc_random(base["history"], rng, 150 if quick else 400)
    print("random associativity runs on real epochs: %d (every adjacent triple and four "
          "bracketings each)" % n_assoc)

    # 3. (e) determinism: the same simulation with other consumer behaviour, or none
    variants = [
        ("no consumers", dict(consumers=False)),
        ("other consumer seed", dict(consumers_seed=202)),
        ("long lock storm + tight log", dict(consumers_seed=303, lock_storm=(200, 290),
                                             r_n=16, r_b=6 * 1024)),
        ("renderer stalls 5 s", dict(consumers_seed=404, render_stall_frames=(400, 1000))),
    ]
    for name, kw in variants:
        args = dict(sim_seed=7, n_ticks=n_ticks, consumers_seed=101, gen_mod=1 << 16,
                    check_every_tick=False)
        args.update(kw)
        r = run(**args)
        same = r["digests"] == base["digests"] and r["projections"] == base["projections"]
        print("determinism vs reference [%s]: per-tick epoch digests and world projections "
              "%s; resyncs render=%d geo=%d; stash publishes %d, stash drops %d, gap clears %d"
              % (name, "IDENTICAL" if same else "DIFFER", r["stats"]["render_resyncs"],
                 r["stats"]["audio_geo_resyncs"], r["stats"]["stash_publishes"],
                 r["stats"]["stash_drops"], r["stats"]["gap_clears"]))
        assert same
        if "audio" in r:
            print("   audio: %d delivered, %d lost in %d counted gaps" %
                  (r["audio"][0], r["audio"][1], r["audio"][3]))

    # 4. (d) memory under stalls of growing length: same simulation, same length, the renderer
    #    stalls from frame 600 (tick 300) for 0 to 10 s; the stated bound must hold throughout
    peaks = []
    for secs in (0, 1, 2.5, 5, 10):
        frames = int(secs * 120)
        r = run(11, 1500, 9, 1 << 16, check_every_tick=False,
                render_stall_frames=(600, 600 + frames) if frames else None, check_seq=0.0)
        st = r["stats"]
        log_bound = 64 * 1024 + st["epoch_bytes_max"]          # r_q + r_s + one epoch
        assert st["log_total_peak"] <= log_bound, "log above its stated bound"
        peaks.append((secs, r["mem_peak"], st["log_peak"], st["log_total_peak"], log_bound,
                      st["render_resyncs"], r["render_peak"], r["image_peak"]))
    for p in peaks:
        print("stall %4.1f s: all epoch memory peak %6d B; queue peak %6d B; queue+stash peak "
              "%6d B <= bound %6d B; render resyncs %d; render-held peak %6d B; image peak "
              "%6d B" % p)

    # 5. generation wrap: a tiny generation modulus, so (id, generation) pairs recur often
    r = run(13, 600 if quick else 1200, 17, 4, render_stall_frames=(300, 500))
    print("generation modulus 4: all checks pass; render switches %d, resyncs %d, seq-equiv "
          "checks %d" % (r["stats"]["render_switches"], r["stats"]["render_resyncs"],
                         r["stats"]["seq_equiv_checked"]))
    print("ALL CHECKS PASSED")


if __name__ == "__main__":
    main()
