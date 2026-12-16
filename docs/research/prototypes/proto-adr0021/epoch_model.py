#!/usr/bin/env python3
"""Executable model of ADR 0021 (vx-epoch): record, production, log, coalescing, consumers.
Revision 5 of the model, for ADR 0021 revision 7 (revision 1: sha256 d83f89c0...0774; revision 2:
sha256 b237d301...4697; revision 3: sha256 faed6642...588b; revision 4: sha256 7603eb20...f1c1).
Revision 3: the producer serves image
requests from `flush` and `settle` as well as `finish_tick` (section 6 rule 5); the audio worker
drops records only while the ring is full and its cursor is more than H ticks behind the newest
published epoch (section 7.5); every consumer drains at the end of a run; new checks for both rules
with controls. Revision 4: an empty queue (before the first epoch reaches it) continues the slot's
image (section 6 rule 5), checked with a consumer that starts before tick 1 while no tick runs,
with a control; the run that stalls through the last tick prints the image requests served after
the last tick. Revision 5 (ADR 0021 revision 7): the later parts' frame (section 10.2 item 5: tag,
layout version, body length, body; written only if they carry something; ascending tags after the
voxel part; the format stays 1) and the decoder's rejection of a reserved part, checked with
controls; the reference consumer's representation preconditions (section 8.5 steps 2 and 6, F3)
and the merge's `representation` error, with directed cases; VR6 covers an image's implied ids;
VR9 requires `from < to` and a brick in every Node chunk of an image; a waiting image whose
continuation the queue evicts at the drain is dropped, the request flag set again and counted
(R-1, with a control); the per-key states of the exhaustive check sit next to an anchor brick in
a Node chunk; the audio worker's docstring states the drop rule as section 7.5 does.

Run with: python3 -I epoch_model.py            (full run, a few minutes)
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
  * the producer of section 5, the log of section 6 (bounded by count and bytes with a minimum
    window of W epochs exempt from byte eviction, a producer that never waits, a stash published
    by `publish`, `flush` or `settle`, an image slot and at most one waiting image, image requests
    served by `finish_tick`, `flush` or `settle`), the merge of
    section 8 and the consumers of section 7: a 120 Hz renderer with an upload budget (freeze,
    then accumulate), one audio worker that keeps geometry and events in step and feeds an SPSC
    ring, a VXP reader, an offline recorder and an offline reader of the log; with random lags,
    multi-second stalls and a stalled real-time thread.

It checks (a) atomicity, (b) sequential equivalence, (c) associativity, (d) bounded memory under a
stall, (e) simulation outputs (epoch digests, work meters) independent of consumers, (f) audio
events exactly once and in order (or counted gaps and ring drops), plus image coherence,
multi-apply equivalence, an exhaustive per-key check of the merge algebra, a two-key check with a
shared id pool, the canonical round trip, the resync diff bound, a minimum-window sweep,
stop / pause publication, images served while no tick runs (a start before tick 1 included), and
the audio worker's horizon.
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
# Revision 5 (ADR 0021 revision 7, section 3): the part tags reserved at the M1 freeze. The model
# implements the layouts of the event and body parts (model-only); the others are reserved.
VOXEL_TAG = 0x56
EVENT_TAG, BODY_TAG, ENVIRONMENT_TAG, FIELD_TAG, PLANE_TAG = 0x41, 0x42, 0x45, 0x46, 0x50
RESERVED_TAGS = (EVENT_TAG, BODY_TAG, ENVIRONMENT_TAG, FIELD_TAG, PLANE_TAG)
MODEL_PART_TAGS = (EVENT_TAG, BODY_TAG)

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
        """Canonical byte stream (section 10.2), with the model's later parts framed as section
        10.2 item 5 (revision 7) defines."""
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
        out.append(VOXEL_TAG)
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
        # Revision 5 (section 10.2 item 5): later parts after the voxel part, in ascending tag
        # order, each as tag, layout version (u8), body length (u32) and body, and only if it
        # carries something. The model's events (0x41) and bodies (0x42) use that frame; their
        # bodies' layouts are model-only (their ADRs decide them at M3b and M4).
        if self.events:
            body = bytearray()
            body.extend(len(self.events).to_bytes(4, "little"))
            for t, s_, kind, n in self.events:
                body.extend(int(t).to_bytes(8, "little"))
                body.extend(int(s_).to_bytes(4, "little"))
                kb = kind.encode()
                body.append(len(kb))
                body.extend(kb)
                body.extend(int(n).to_bytes(4, "little"))
            out.append(EVENT_TAG)
            out.append(1)
            w32(len(body))
            out.extend(body)
        if self.bodies or self.despawned:
            body = bytearray()
            body.extend(len(self.bodies).to_bytes(4, "little"))
            for bid, born, geom, pp, p in self.bodies:
                body.extend(int(bid).to_bytes(4, "little"))
                body.append(1 if born else 0)
                body.extend(len(geom).to_bytes(4, "little"))
                for (X, Y, Z), m in geom:
                    for c in (X, Y, Z):
                        body.extend(int(c).to_bytes(4, "little"))
                    body.extend(int(m).to_bytes(2, "little"))
                body.extend(int(pp).to_bytes(4, "little"))
                body.extend(int(p).to_bytes(4, "little"))
            body.extend(len(self.despawned).to_bytes(4, "little"))
            for bid in self.despawned:
                body.extend(int(bid).to_bytes(4, "little"))
            out.append(BODY_TAG)
            out.append(1)
            w32(len(body))
            out.extend(body)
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


class DecodeError(Exception):
    pass


def decode_stream(b):
    """Revision 2 (section 10.3): `Epoch::from_canonical_bytes`. Parses section 10.2's stream
    (with the model's later parts, framed as revision 5 of the model writes them), rejects
    truncation, trailing bytes and reserved parts, then validates."""
    pos = [0]

    def take(n):
        if pos[0] + n > len(b):
            raise DecodeError("truncated")
        v = b[pos[0]:pos[0] + n]
        pos[0] += n
        return v

    def u(n):
        return int.from_bytes(take(n), "little")

    def key():
        if u(1) != 0:
            raise DecodeError("lod")
        return tuple(int.from_bytes(take(4), "little", signed=True) for _ in range(3))

    def content():
        tag = u(1)
        if tag == 1:
            return ("U", u(2))
        if tag == 2:
            return ("P", bytes(take(u(4))))
        raise DecodeError("content tag")

    if u(2) != 1:
        raise DecodeError("format")
    tag = u(1)
    if tag not in (0, 1):
        raise DecodeError("from tag")
    frm = u(8) if tag == 1 else None
    to = u(8)
    if u(1) != VOXEL_TAG:
        raise DecodeError("voxel tag")
    retired = [(key(), u(4)) for _ in range(u(4))]
    changed = []
    for _ in range(u(4)):
        k, i, g, m = key(), u(4), u(2), u(1)
        born = u(1)
        if born not in (0, 1):
            raise DecodeError("born")
        changed.append((k, i, g, m, bool(born), content()))
    kept = []
    for _ in range(u(4)):
        k, i, g, f = key(), u(4), u(2), u(1)
        kept.append((k, i, g, f, u(2) if f & REP else None))
    entries = []
    for _ in range(u(4)):
        c, v = key(), u(8)
        if v & 0xFF == 0:
            e = ("E", tuple((v >> (8 + 4 * j)) & 15 for j in range(6)))
        elif v & 0xFF == 1:
            e = ("U", (v >> 16) & 0xFFFF, v >> 32)
        elif v == 2:
            e = ("N",)
        else:
            raise DecodeError("entry")
        if entry_u64(e) != v:
            raise DecodeError("entry bits")
        entries.append((c, e))
    # Revision 5: later parts (section 10.2 item 5, section 10.3). A part whose layout this
    # decoder does not implement is rejected (never skipped), so a decoded epoch re-encodes to
    # the same stream; parts appear once each, in ascending tag order, with layout version 1, a
    # body the layout consumes exactly, and something in it (an empty part is not canonical).
    bodies, despawned, events = [], [], []
    last_tag = None
    while pos[0] < len(b):
        ptag = b[pos[0]]
        if ptag not in RESERVED_TAGS:
            raise DecodeError("trailing bytes")
        if ptag not in MODEL_PART_TAGS:
            raise DecodeError("reserved part 0x%02x" % ptag)
        pos[0] += 1
        if last_tag is not None and ptag <= last_tag:
            raise DecodeError("part order")
        last_tag = ptag
        if u(1) != 1:
            raise DecodeError("part version")
        n = u(4)
        end = pos[0] + n
        if end > len(b):
            raise DecodeError("truncated")
        if ptag == EVENT_TAG:
            for _ in range(u(4)):
                t, s_ = u(8), u(4)
                kind = bytes(take(u(1))).decode()
                events.append((t, s_, kind, u(4)))
            if not events:
                raise DecodeError("empty part")
        else:
            for _ in range(u(4)):
                bid, born = u(4), u(1)
                geom = tuple(((u(4), u(4), u(4)), u(2)) for _ in range(u(4)))
                bodies.append((bid, bool(born), geom, u(4), u(4)))
            despawned = [u(4) for _ in range(u(4))]
            if not bodies and not despawned:
                raise DecodeError("empty part")
        if pos[0] != end:
            raise DecodeError("part length")
    if pos[0] != len(b):
        raise DecodeError("trailing bytes")
    e = Epoch(frm, to, retired, changed, kept, entries, bodies, despawned, events)
    try:
        validate(e)
    except AssertionError as err:
        raise DecodeError("validation: %s" % err)
    return e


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
        out = normalize(x.frm, y.to, fr, ent, entries, bodies)
    else:
        out = encode(x.frm, y.to, fr, entries, bodies, despawned, events)
    # Revision 2 (section 8.6 P1): per-key rules cannot see ids across keys, so the merge checks
    # VR6 on its result. Inputs from one consistent history never fail it.
    live = [r[1] for r in out.changed] + [r[1] for r in out.kept]
    rids = [r[1] for r in out.retired]
    if len(live) != len(set(live)) or len(rids) != len(set(rids)):
        raise MergeError("id")
    if out.frm is None:                  # revision 5: an image's implied ids too (VR6)
        implied = [en[2] + n for _, en in out.entries if en[0] == "U" for n in range(NB)]
        if len(set(implied) | set(live)) != len(implied) + len(live):
            raise MergeError("id")
    return out


def normalize(frm, to, fr, ent, entries, bodies):
    """The result of merge(image, y) is an image: every live brick of a Node chunk is born.
    Revision 5 (ADR 0021 revision 7, section 8.3): a live brick of a chunk whose entry at `to` is
    Empty (or missing), or a Node entry without a live brick, is a `representation` error: no
    consumer admits such a pair (section 8.5 steps 2 and 6), and the image would break VR9."""
    changed = []
    with_brick = set()
    for k in sorted(fr, key=korder):
        start, end, gen, content, born, chg, mask, flags = fr[k]
        if end is None:
            continue
        e = ent.get(chunk_of(k))
        if e is None or e[0] == "E":
            raise MergeError("representation")
        if e[0] == "N":
            with_brick.add(chunk_of(k))
        if e[0] == "U":
            # implied by the Uniform entry; validation: id B + n2, generation 1, Uniform(m)
            if end != e[2] + n2(k) or gen != 1 or (content is not None and content != ("U", e[1])):
                raise MergeError("brick of a Uniform chunk disagrees with its entry")
            continue
        if content is None:
            raise MergeError("missing content in an image")
        changed.append((k, end, gen, FULL, True, content))
    if any(en[0] == "N" and c not in with_brick for c, en in entries):
        raise MergeError("representation")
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
def validate(e, extent=True):
    """Section 2's rules VR1-VR10. `extent` (revision 2): the extent-dependent parts of VR9 and
    VR10 run only where the extent is known (producer, consumers, tests), not inside merge."""
    for lst in (e.retired, e.changed, e.kept, e.entries):
        ks = [korder(r[0]) for r in lst]
        assert ks == sorted(ks) and len(set(ks)) == len(ks), "V1 order"
    if extent:
        for lst in (e.retired, e.changed, e.kept):
            assert all(r[0] in BRICK_SET for r in lst), "VR10 key outside the extent"
        assert all(c in CHUNK_BRICKS for c, _ in e.entries), "VR10 chunk outside the extent"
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
        # Revision 5 (ADR 0021 revision 7, VR6): an image's implied ids B + n2 of its Uniform
        # chunks are distinct from each other and from the listed ids
        implied = [en[2] + n for _, en in e.entries if en[0] == "U" for n in range(NB)]
        assert len(set(implied) | set(live)) == len(implied) + len(live), "V6 implied ids"
    if e.frm is None:
        assert not e.retired and not e.kept and all(r[4] for r in e.changed), "V9 image"
        if extent:
            assert {c for c, _ in e.entries} == set(CHUNKS), "image lists every chunk"
        for k, i, g, m, born, c in e.changed:
            assert dict(e.entries)[chunk_of(k)][0] == "N", "image bricks only in Node chunks"
        # revision 5 (VR9): a Node chunk of an image lists at least one brick (ADR 0020 section 5)
        with_brick = {chunk_of(r[0]) for r in e.changed}
        assert all(c in with_brick for c, en in e.entries if en[0] == "N"), "V9 Node without brick"
    else:
        assert e.frm < e.to, "V9 from < to"
        for c, en in e.entries:
            assert en[0] != "U", "no Uniform end entry in a transition from a state (M1)"
    for t in e.events:
        assert e.frm is not None and e.frm < t[0] <= e.to


# --------------------------------------------------------------------------------------------
# Reference consumer (section 8.4): full mirror of the presented world plus the "dirty" effect.
# --------------------------------------------------------------------------------------------
class Mirror:
    RECORD_RETIRE = True     # False: revision 1's literal step 3 (a negative control)
    REPRESENTATION_CHECKS = True   # False: revision 4's consumer, without steps 2 and 6's checks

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

    def held_in(self, c):
        return [k for k in CHUNK_BRICKS[c] if k in self.bricks]

    def apply(self, T):
        if T.frm is None:
            self.bricks, self.entries, self.bodies, self.dirty = {}, {}, {}, {}
        elif self.to != T.frm:
            raise MergeError("consumer at %r, transition from %r" % (self.to, T.frm))
        elif self.REPRESENTATION_CHECKS:
            # Revision 5 (ADR 0021 revision 7, section 8.5 step 2): a listed chunk that was
            # Uniform leaves Uniform; each brick it held is listed as retired, changed, or kept
            # with REPRESENTATION (review finding F3 (a)-(c))
            listed = {r[0] for r in T.retired} | {r[0] for r in T.changed} | \
                {r[0] for r in T.kept if r[3] & REP}
            for c, _ in T.entries:
                if self.entries.get(c, ("E",))[0] == "U" and \
                        any(k not in listed for k in self.held_in(c)):
                    raise MergeError("representation")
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
            if self.RECORD_RETIRE:                     # section 8.5 step 3 (revision 2 text):
                d = self._touch(k)                     # start: recorded start, else x
                d[1], d[2], d[3], d[4] = False, False, 0, 0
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
        if T.frm is not None and self.REPRESENTATION_CHECKS:
            # Revision 5 (section 8.5 step 6): every chunk the transition touches agrees with its
            # entry at `to`: Empty holds no brick, Uniform loses or changes none, Node holds one
            rewritten = {chunk_of(r[0]) for r in T.retired} | {chunk_of(r[0]) for r in T.changed}
            touched = {c for c, _ in T.entries} | rewritten | {chunk_of(r[0]) for r in T.kept}
            for c in touched:
                kind = self.entries.get(c, ("?",))[0]
                ok = (kind == "E" and not self.held_in(c)) or (kind == "U" and c not in rewritten) \
                    or (kind == "N" and bool(self.held_in(c)))
                if not ok:
                    raise MergeError("representation")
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
        self.bodies = bodies            # the simulation's live body table (read between ticks)
        self.serve_outside_ticks = True # False: revision 2 (only finish_tick serves; a control)
        self.tick = 0
        self.last_seq = world.apply_seq
        self.fr, self.chunks = {}, set()
        self.check_multi_apply = check_multi_apply
        self.per_apply = []
        self.meters = []
        self.applies = 0
        img = build_image(world, 0, bodies)
        log.put_image(img)
        self.first_image = img

    def add_apply(self, delta):
        assert delta["apply_seq"] == self.last_seq + 1 == self.world.apply_seq, "apply guard"
        self.last_seq += 1
        self.applies += 1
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
        # deterministic work meter for E(tick) only (section 5 item 4); consumer-dependent work
        # (images, stash activity) is counted in `stats`, never here
        self.meters.append((len(e.retired) + len(e.changed) + len(e.kept) + len(e.entries),
                            sum(content_len(r[5]) for r in e.changed), self.applies))
        self.applies = 0
        self.log.publish(e)
        self._serve_image_request()
        return e

    def _serve_image_request(self):
        """Section 6 rule 5: after `finish_tick`, `flush` or `settle` has published, serve a
        pending request at the view's tick (the last finished tick)."""
        log = self.log
        if not log.image_req:
            return
        if log.stash or log.stash_image is not None:
            # an epoch did not reach the queue, or an image waits: build none, keep the flag
            self.stats["image_requests_deferred"] += 1
        elif log.slot_continued():
            log.image_req = False                             # the slot's image serves it
            self.stats["image_requests_served_by_slot"] += 1
        else:
            log.image_req = False
            log.put_image(build_image(self.world, self.tick, self.bodies))
            self.stats["images_built"] += 1

    def flush(self):
        """Section 6 rule 2 (revision 3): once per platform-loop iteration, between ticks.
        try_lock: if the lock is held, do nothing and never wait. Otherwise publish the stash
        and then serve a pending image request (rule 5), also when no tick ran."""
        assert self.world.apply_seq == self.last_seq, "flush with an unreported apply"
        if self.log.lock_held:
            return False
        published = self.log.flush()
        if self.serve_outside_ticks:
            self._serve_image_request()
        return published

    def settle(self):
        """Blocking lock: publish the stash, then serve a pending image request (rule 5)."""
        assert self.world.apply_seq == self.last_seq, "settle with an unreported apply"
        self.log.settle()
        if self.serve_outside_ticks:
            self._serve_image_request()


# --------------------------------------------------------------------------------------------
# The log (section 6): bounded by count and bytes; the producer never waits.
# --------------------------------------------------------------------------------------------
class Lagged(Exception):
    def __init__(self, oldest_from):
        super().__init__()
        self.oldest_from = oldest_from


def newest_bytes(dq, w):
    """Bytes of the newest w epochs of a deque."""
    s = 0
    for i in range(1, min(w, len(dq)) + 1):
        s += dq[-i].size()
    return s


class EpochLog:
    DROP_UNCONTINUED_WAITING_IMAGE = True   # False: revision 4's put (a control for R-1)

    def __init__(self, r_n, r_b, stats, w_min=8):
        # one byte budget r_b, split: 3/4 for the queue, 1/4 for the stash (section 6).
        # Revision 2: the newest w_min epochs of the queue and of the stash are never evicted or
        # dropped for bytes (section 6 rule 3); w_min = 1 is revision 1's rule.
        self.r_n, self.r_b, self.w = r_n, r_b, w_min
        self.r_q = r_b * 3 // 4
        self.r_s = r_b - self.r_q
        self.q = deque()
        self.bytes = 0
        self.stash = deque()
        self.stash_bytes = 0
        self.lock_held = False          # set by the harness: a consumer holds the lock
        self.image = None
        self.image_req = False          # an AtomicBool in the engine
        self.stash_image = None         # at most one image waits in the stash (rule 5)
        self.hold_at_put = False        # harness: a consumer takes the lock between publish and
                                        # the image's put (the image then waits in the stash)
        self.stats = stats

    def _bound_check(self):
        """Section 6 rule 4: each part holds at most its budget, or only its newest W epochs."""
        assert len(self.q) <= self.r_n and len(self.stash) <= self.r_n
        assert self.bytes <= self.r_q or len(self.q) <= self.w, "queue bound"
        assert self.stash_bytes <= self.r_s or len(self.stash) <= self.w, "stash bound"
        bound = max(self.r_q, newest_bytes(self.q, self.w)) + \
            max(self.r_s, newest_bytes(self.stash, self.w))
        assert self.bytes + self.stash_bytes <= bound
        self.stats["log_total_peak"] = max(self.stats["log_total_peak"],
                                           self.bytes + self.stash_bytes)

    # producer side -------------------------------------------------------------------------
    def publish(self, e):
        self.stash.append(e)
        self.stash_bytes += e.size()
        if self.lock_held:                                    # try_lock failed: keep, never wait
            self.stats["stash_publishes"] += 1
            while len(self.stash) > self.r_n or (len(self.stash) > self.w
                                                 and self.stash_bytes > self.r_s):
                old = self.stash.popleft()
                self.stash_bytes -= old.size()
                self.stats["stash_drops"] += 1
            if self.stash_image is not None and self.stash[0].frm > self.stash_image.to:
                self.stash_image = None                       # its continuation was dropped
                self.image_req = True                         # the request stays set
                self.stats["waiting_images_dropped"] += 1
            self.stats["stash_peak"] = max(self.stats["stash_peak"], self.stash_bytes)
            self._bound_check()
            return
        self._drain()

    def _drain(self):
        """With the lock: publish the stash (and a waiting image), evict, drop a stale slot."""
        if self.stash and self.q and self.stash[0].frm != self.q[-1].to:
            self.q.clear()                                    # a stash drop left a gap
            self.bytes = 0
            self.stats["gap_clears"] += 1
        while self.stash:
            x = self.stash.popleft()
            self.q.append(x)
            self.bytes += x.size()
        self.stash_bytes = 0
        self.stats["log_total_peak"] = max(self.stats["log_total_peak"], self.bytes)
        while len(self.q) > self.r_n or (len(self.q) > self.w and self.bytes > self.r_q):
            reason = "count" if len(self.q) > self.r_n else "bytes"
            self.stats["evict_" + reason] += 1
            old = self.q.popleft()
            self.bytes -= old.size()
        if self.stash_image is not None:
            img, self.stash_image = self.stash_image, None
            if not self.q or self.q[0].frm <= img.to or not self.DROP_UNCONTINUED_WAITING_IMAGE:
                self.image = img                              # (the control: revision 4's put)
            else:
                # Revision 5 (ADR 0021 revision 7, R-1): the eviction above took the image's
                # continuation (the stash and the new epoch exceed the count, or the bytes beyond
                # W). As when the stash drops it: drop the image, set the flag again, count it;
                # the caller's serving step finds the stash empty and builds the next image.
                self.image_req = True
                self.stats["waiting_images_dropped"] += 1
        self._bound_check()
        self.stats["log_peak"] = max(self.stats["log_peak"], self.bytes)
        if self.image is not None and self.q and self.q[0].frm > self.image.to:
            self.image = None                                 # I(t) can no longer be continued

    def flush(self):
        """try_lock outside a tick (section 6 rule 2): publish the stash if the lock is free."""
        if self.lock_held or not (self.stash or self.stash_image is not None):
            return False
        self._drain()
        self.stats["flush_publishes"] += 1
        return True

    def settle(self):
        """Blocking lock: wait for the holder's short critical section, then publish."""
        self.lock_held = False
        if self.stash or self.stash_image is not None:
            self._drain()
            self.stats["settle_publishes"] += 1

    def slot_continued(self):
        """Section 6 rule 5: the queue continues the slot's image if it is empty (only before
        the first epoch reaches it) or its oldest retained `from` is at most the image's `to`.
        Revision 3's model read an empty queue as not continuing (a control below)."""
        return self.image is not None and (not self.q or self.q[0].frm <= self.image.to)

    def put_image(self, img):
        if self.lock_held or self.hold_at_put:
            assert self.stash_image is None, "at most one image waits in the stash"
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

    def __init__(self, gen_mod):
        self.proj = {}
        self.pose = None
        self.emitted = []
        self.history = {}
        self.apply_seq = {0: 0}      # the world's apply counter after each tick
        self.gen_mod = gen_mod

    def resync_diff(self, shown, img, stats):
        """C6 (revision 2): a brick whose (key, id, generation) is equal in the shown state and in
        the image has equal content when fewer than gen_mod applies ran between their ticks
        (each apply raises an id's generation at most once, ADR 0020 section 6)."""
        m = Mirror()
        m.apply(img)
        n_applies = self.apply_seq[img.to] - self.apply_seq[shown.to]
        for k, (i, g, c) in shown.bricks.items():
            b = m.bricks.get(k)
            if b is None or b[0] != i or b[1] != g:
                continue
            if n_applies < self.gen_mod:
                assert b[2] == c, "resync diff: equal (key, id, gen) but different content"
                stats["resync_kept_bricks"] += 1
            else:
                stats["resync_equal_beyond_bound"] += 1
                if b[2] != c:
                    stats["resync_equal_beyond_bound_differ"] += 1
        stats["resync_image_bricks"] += len(m.bricks)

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
            if not self.log.slot_continued():           # C6: the slot's image, else request
                self.log.request_image()
                return
            if self.presented.to is not None:
                self.chk.resync_diff(self.presented, img, self.stats)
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


class AudioWorker:
    """Section 7.5: one audio worker, one cursor. For each E(N) in tick order it applies E(N)'s
    voxel part to its acoustic geometry, then hands E(N)'s events on, so every event meets the
    geometry of its own tick. It folds a run only if no epoch but the last carries events. It
    converts events into ring records and pushes them into a fixed-capacity SPSC ring. If the
    ring is full it holds the rest of E(N)'s records (geometry stays at N) and resumes at its next
    job. Revision 3: only while its cursor N is more than `horizon` ticks behind the newest
    published epoch does it drop the records that do not fit (counted: c-aud 8.5's emergency
    path); an empty ring, or one with free space, never causes a drop. Kept for comparison: rule="rev2",
    revision 2's rule (drop after `horizon` jobs in which the real-time side popped nothing, an
    empty ring included), and rule="both", the lifecycle check's proposal (that count taken only
    while the ring holds records, or the lag criterion). After `Lagged` it restarts from an image
    I(t) and continues with E(t + 1); unhanded events of ticks <= t are lost and counted."""

    def __init__(self, log, chk, rng, stalls, rt_stalls, stats, ring_cap=4096, horizon=2,
                 skips=True, rule="lag"):
        self.log, self.chk, self.rng, self.stats = log, chk, rng, stats
        self.stalls, self.rt_stalls = stalls, rt_stalls
        self.m = Mirror()
        self.m.apply(log.image)
        self.last = log.image.to
        self.ring = deque()
        self.ring_cap, self.horizon, self.skips, self.rule = ring_cap, horizon, skips, rule
        self.received = []
        self.gaps = []            # (first lost tick, last lost tick)
        self.dropped = []         # events dropped at a full ring while the real-time side stalls
        self.skip = 0
        self.waiting = False
        self.handed_to = 0        # the last tick whose events were handed on (or lost)
        self.pending = None       # (epoch, index of its next event) while the ring is full
        self.popped = 0           # the ring's read index (an atomic in the engine)
        self.seen_popped = 0
        self.idle_jobs = 0        # rule "rev2": jobs since the real-time side last popped

    def _push(self, e, i):
        """Push E's events from index i; return the index reached (len: done)."""
        assert self.m.to == e.to, "an event would meet the geometry of another tick"
        newest = self.log.q[-1].to if self.log.q else e.to
        behind = newest - e.to > self.horizon
        if self.rule == "lag":
            stalled = behind
        elif self.rule == "both":
            stalled = behind or self.idle_jobs > self.horizon
        else:
            stalled = self.idle_jobs > self.horizon
        while i < len(e.events):
            if len(self.ring) < self.ring_cap:
                self.ring.append(e.events[i])
            elif stalled:
                self.dropped.append(e.events[i])
                self.stats["audio_ring_drops"] += 1
            else:
                self.stats["audio_ring_waits"] += 1
                return i
            i += 1
        self.handed_to = e.to
        if len(e.events) > self.ring_cap and not stalled:
            self.stats["audio_epochs_above_ring"] += 1      # delivered over several jobs
        return i

    def _step_geometry(self, eps):
        self.m.apply(eps[0] if len(eps) == 1 else fold(eps))
        self.chk.check_state(self.m, "audio_geo")
        if len(eps) == 1:
            self.stats["audio_geo_single"] += 1
        else:
            self.stats["audio_geo_coalesced"] += 1
            self.stats["audio_geo_max_fold"] = max(self.stats["audio_geo_max_fold"], len(eps))

    def worker_step(self, tick):
        if any(a <= tick < b for a, b in self.stalls):
            return
        if self.skip > 0:
            self.skip -= 1
            return
        if self.rng.random() < 0.05:
            k = self.rng.randint(1, 30)
            if self.skips:                    # random late jobs (a stress of the model)
                self.skip = k
        if self.popped != self.seen_popped or (self.rule == "both" and not self.ring):
            self.seen_popped, self.idle_jobs = self.popped, 0
        else:
            self.idle_jobs += 1
        if self.pending is not None:
            e, i = self.pending
            i = self._push(e, i)
            if i < len(e.events):
                self.pending = (e, i)
                return                            # geometry stays at E's tick
            self.pending = None
        if self.waiting:
            if not self.log.slot_continued():
                self.log.request_image()
                return
            img = self.log.image
            self.gaps.append((self.handed_to + 1, img.to))
            self.stats["audio_event_gaps"] += 1
            self.m.apply(img)
            self.chk.check_state(self.m, "audio_geo")
            self.last = self.handed_to = img.to
            self.waiting = False
        try:
            got = self.log.pull_since(self.last)
        except Lagged:
            self.stats["audio_geo_resyncs"] += 1
            self.waiting = True
            if not self.log.slot_continued():
                self.log.request_image()
            return
        run = []
        for e in got:
            run.append(e)
            self.last = e.to
            if e.events:                      # fold only over event-free epochs before it
                self._step_geometry(run)
                run = []
                i = self._push(e, 0)
                if i < len(e.events):
                    self.pending = (e, i)
                    return                    # the rest stays in the log until the next job
        if run:
            self._step_geometry(run)
            self.handed_to = run[-1].to

    def realtime_step(self, tick):
        if any(a <= tick < b for a, b in self.rt_stalls):
            return                            # the real-time thread stopped draining
        while self.ring:
            self.received.append(self.ring.popleft())
            self.popped += 1

    def verify(self):
        lost = set()
        for a, b in self.gaps:
            lost.update(range(a, b + 1))
        assert not self.ring and self.pending is None
        dropped = set(self.dropped)
        want = [ev for ev in self.chk.emitted
                if ev[0] not in lost and ev[0] <= self.handed_to and ev not in dropped]
        assert self.received == want, "audio events: not exactly once in order"
        assert len(dropped) == len(self.dropped)
        n_lost = sum(1 for ev in self.chk.emitted if ev[0] in lost)
        return len(self.received), n_lost, sum(b - a + 1 for a, b in self.gaps), \
            len(self.dropped)


# --------------------------------------------------------------------------------------------
# A run.
# --------------------------------------------------------------------------------------------
def new_stats():
    from collections import Counter
    return Counter()


def run(sim_seed, n_ticks, consumers_seed, gen_mod, *, consumers=True, r_n=64, r_b=64 * 1024,
        w_min=8, render_stall_frames=None, geo_stall=None, rt_stall=None, lock_storm=None,
        check_every_tick=True, check_seq=0.25, budget=600, ring_cap=4096, offline=False,
        aw_skips=True, aw_horizon=2, aw_rule="lag", producer_rev2=False):
    """One run. `offline` (revision 2): an offline run; the runner calls `settle()` after every
    tick and an offline consumer reads E(N) from the log (section 6 rule 2, section 7.1)."""
    stats = new_stats()
    log = EpochLog(r_n, r_b, stats, w_min)
    sim = Sim(sim_seed, gen_mod)
    chk = Checker(gen_mod)
    chk.pose = sim.pose_hist
    producer = Producer(sim.world, log, sim.bodies, stats, check_multi_apply=check_every_tick)
    producer.serve_outside_ticks = not producer_rev2   # a control: revision 2's producer
    chk.proj[0] = sim.projection()
    crng = random.Random(consumers_seed)
    aw = None
    renders = []
    if consumers:
        renders = [
            RenderConsumer("render", log, chk, random.Random(crng.random()), budget,
                           [render_stall_frames] if render_stall_frames else [], "binary", stats,
                           check_seq),
            RenderConsumer("render_left", log, chk, random.Random(crng.random()), budget // 2,
                           [], "left", stats, check_seq),
        ]
        aw = AudioWorker(log, chk, random.Random(crng.random()),
                         [geo_stall] if geo_stall else [], [rt_stall] if rt_stall else [],
                         stats, ring_cap, aw_horizon, aw_skips, aw_rule)
    recorder_mirror = Mirror()
    recorder_mirror.apply(producer.first_image)
    reader_mirror = Mirror()                  # offline consumer that reads the log
    reader_mirror.apply(producer.first_image)
    running_image = producer.first_image
    digests = []
    projections = []
    mem_peak = 0
    image_peak = 0
    max_events = 0
    t0 = time.time()

    def storm(t):
        return bool(lock_storm and lock_storm[0] <= t < lock_storm[1])

    for t in range(1, n_ticks + 1):
        log.lock_held = (consumers and crng.random() < 0.03) or storm(t)   # a consumer clones
        log.hold_at_put = consumers and crng.random() < 0.25    # ... or takes it after T9's publish
        e = sim.step(producer)
        log.lock_held = log.hold_at_put = False
        if t == n_ticks:      # revision 4: image requests served after the last tick's T9
            before_end = (stats["images_built"], stats["image_requests_served_by_slot"])
        chk.proj[t] = sim.projection()
        chk.proj.pop(t - 2000, None)
        chk.apply_seq[t] = sim.world.apply_seq
        chk.emitted.extend(e.events)
        max_events = max(max_events, len(e.events))
        # offline recorder: takes E(N) from finish_tick's return value, never from the log
        recorder_mirror.apply(e)
        assert recorder_mirror.projection() == chk.proj[t], "recorder: E(N) does not reach S(N)"
        if offline:
            # the runner waits for its offline consumers; without settle() an offline consumer
            # that reads the log would wait here forever whenever E(N) went to the stash
            if not log.q or log.q[-1].to != t:
                stats["offline_reader_would_block"] += 1
            log.lock_held = crng.random() < 0.5        # another consumer is cloning Arcs
            producer.settle()                          # blocking lock: waits, then publishes
            got = log.pull_since(reader_mirror.to)
            assert got and got[-1].to == t, "offline reader: E(N) not in the log after settle"
            for x in got:
                reader_mirror.apply(x)
            assert reader_mirror.projection() == chk.proj[t], "offline reader: not at S(N)"
            stats["offline_reader_ticks"] += 1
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
            for x in (e, fresh):                                 # V12: canonical round trip
                assert decode_stream(x.stream()).stream() == x.stream()
                stats["canonical_round_trips"] += 1
        if consumers:
            for f in range(2):
                # the platform loop calls flush() once per iteration (section 6 rule 2)
                log.lock_held = crng.random() < 0.03 or storm(t)
                if producer.flush():
                    stats["frames_flushed"] += 1
                log.lock_held = False
                for rc in renders:
                    rc.frame_step(t)
            aw.worker_step(t)
            aw.realtime_step(t)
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
                assert decode_stream(f1.stream()).stream() == f1.stream()
                stats["vxp_ranges"] += 1
        # memory: distinct epoch objects alive in the log, the image slot and consumers
        objs = {id(x): x for x in log.q}
        for x in log.stash:
            objs[id(x)] = x
        for img in (log.image, log.stash_image):
            if img is not None:
                objs[id(img)] = img
                image_peak = max(image_peak, img.size())
        for rc in renders:
            for x in rc.objects():
                objs[id(x)] = x
        total = sum(x.size() for x in objs.values())
        mem_peak = max(mem_peak, total)
    if consumers:
        # end of the run: the last epochs may sit in the stash; flush (or settle) publishes them
        log.lock_held = True
        tail = producer.flush()
        assert not tail, "flush must not publish while the lock is held"
        log.lock_held = False
        producer.flush()
        assert log.q[-1].to == n_ticks and not log.stash, "stop: the newest epoch is visible"
        # revision 3: no tick runs any more; every consumer drains to S(n_ticks). A consumer
        # that meets Lagged now (a stall through the last tick) restarts from an image that
        # flush() builds (section 6 rule 5; V14)
        producer.settle()
        drained = False
        for it in range(20000):
            producer.flush()
            for rc in renders:
                rc.frame_step(n_ticks)
            aw.skip = 0
            aw.worker_step(n_ticks + 10 ** 9)
            aw.realtime_step(n_ticks + 10 ** 9)
            if all(rc.presented.to == n_ticks and rc.F is None and rc.waiting is None
                   for rc in renders) and aw.pending is None and not aw.waiting \
                    and aw.handed_to == n_ticks:
                drained = True
                stats["end_drain_iterations"] = it + 1
                break
        assert drained, "a consumer did not drain after the last tick"
    res = {"stats": stats, "digests": digests, "projections": projections,
           "mem_peak": mem_peak, "image_peak": image_peak, "secs": time.time() - t0,
           "events_emitted": len(chk.emitted), "history": chk.history,
           "meters": producer.meters, "max_events": max_events}
    if consumers:
        res["end_serves"] = (stats["images_built"] - before_end[0],
                             stats["image_requests_served_by_slot"] - before_end[1])
        res["audio"] = aw.verify()
        assert aw.handed_to == n_ticks and not aw.waiting, "audio worker drained"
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
    # every per-key mirror state: a brick or empty, with every reachable dirty effect. Revision 5:
    # each sits next to an anchor brick (id 100, outside IDS) that no fragment touches, in a Node
    # chunk, so section 8.5 step 6 (a touched Node chunk keeps a brick, revision 7) holds for
    # every state; without it, a state whose chunk had no entry would refuse every transition
    anchor_chunk = chunk_of((0, 0, 0))
    anchor = CHUNK_BRICKS[anchor_chunk][-1]
    assert anchor != (0, 0, 0)
    mstates = []
    for s in [None] + [(i, g, c) for i, g, c in itertools.product(IDS, GENS, CONTS)]:
        m = Mirror()
        m.to = 0
        m.entries[anchor_chunk] = ("N",)
        m.bricks[anchor] = (100, 1, ("U", 1))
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


# --------------------------------------------------------------------------------------------
# Revision 2: a two-key check with one shared id pool (contract and lifecycle reviews). Two
# face-adjacent keys K1, K2 of one chunk are edited; the chunk's six other bricks are uniform
# (a Uniform start, so edits convert the chunk to a Node) or empty. Every sequence of three
# applies is enumerated from every start state: lowest-free id reuse across keys within and
# across applies, Uniform -> Node with REPRESENTATION, exposure between the two keys and onto the
# uniform bricks, Node -> Empty -> Node, generations modulo 2 and 4. Checks on every window:
# P2 (both bracketings), P3 with effect() from the window's start state, P6 (one tick of three
# applies equals the fold of the per-apply epochs), and VR6 on every merge result.
# --------------------------------------------------------------------------------------------
TK_C = (0, 0, 0)
TK_BRICKS = CHUNK_BRICKS[TK_C]
TK_K1, TK_K2 = TK_BRICKS[0], TK_BRICKS[1]
TK_CONTS = (("U", 1), ("P", b"a"))


def tk_face(c):
    return 1 if c in (("U", 1), ("P", b"a")) else 0


def tk_neigh(k):
    out = []
    for a in range(3):
        for s in (1, -1):
            n = list(k)
            n[a] += s
            n = tuple(n)
            if n in TK_BRICKS:
                out.append(n)
    return out


class MiniWorld:
    def __init__(self, cont, ids, gen, free, hwm, kind, gen_mod):
        self.cont, self.ids, self.gen = dict(cont), dict(ids), dict(gen)
        self.free, self.hwm, self.gen_mod = list(free), hwm, gen_mod
        heapq.heapify(self.free)
        self.kind = {TK_C: list(kind)}
        self.apply_seq = 0

    def copy(self):
        w = MiniWorld(self.cont, self.ids, self.gen, self.free, self.hwm, self.kind[TK_C],
                      self.gen_mod)
        w.apply_seq = self.apply_seq
        return w

    def entry(self, c):
        k = self.kind[c]
        return ("E", (0,) * 6) if k[0] == "E" else (("U", 1, 0) if k[0] == "U" else ("N",))

    def brick_state(self, k):
        c = self.cont.get(k)
        return None if c is None else (self.ids[k], self.gen[self.ids[k]], c)

    def sig(self):
        return (tuple(sorted(self.cont.items())), tuple(sorted(self.ids.items())),
                tuple(sorted(self.gen.items())), tuple(sorted(self.free)), self.hwm,
                tuple(self.kind[TK_C]))

    def apply(self, ops):
        start = dict(self.cont)
        start_entry = self.entry(TK_C)
        for k, op in ops:
            if op == "empty":
                self.cont.pop(k, None)
            elif op is not None:
                self.cont[k] = op
        changed = {}
        for k in TK_BRICKS:
            a, b = start.get(k), self.cont.get(k)
            if a != b:
                changed[k] = 1 if tk_face(a) != tk_face(b) else 2
        if changed:
            self.kind[TK_C] = ["N"] if self.cont else ["E"]
        retired = sorted([k for k in TK_BRICKS if k in start and k not in self.cont], key=korder)
        allocated = sorted([k for k in TK_BRICKS if k not in start and k in self.cont],
                           key=korder)
        ret_ids = []
        for k in retired:
            i = self.ids.pop(k)
            heapq.heappush(self.free, i)
            ret_ids.append((k, i))
        for k in allocated:
            if self.free:
                i = heapq.heappop(self.free)
            else:
                i, self.hwm = self.hwm, self.hwm + 1
            self.ids[k] = i
            self.gen[i] = (self.gen.get(i, 0) + 1) % self.gen_mod
        for k in changed:
            if k in start and k in self.cont:
                self.gen[self.ids[k]] = (self.gen[self.ids[k]] + 1) % self.gen_mod
        exposure = set()
        for k, m in changed.items():
            if m == 1:
                for n in tk_neigh(k):
                    if n in self.cont and n not in changed:
                        exposure.add(n)
        self.apply_seq += 1
        ce = [TK_C] if self.entry(TK_C) != start_entry else []
        return {"apply_seq": self.apply_seq,
                "changed": [(k, self.ids[k], self.gen[self.ids[k]], changed[k])
                            for k in sorted(changed, key=korder) if k in self.cont],
                "retired": ret_ids, "allocated": [(k, self.ids[k]) for k in allocated],
                "exposure": [(k, self.ids[k]) for k in sorted(exposure, key=korder)],
                "changed_entries": ce, "alloc_set": set(allocated)}


def tk_starts(gen_mod):
    out = []
    others = [k for k in TK_BRICKS if k not in (TK_K1, TK_K2)]
    cont = {k: ("U", 1) for k in TK_BRICKS}
    out.append(MiniWorld(cont, {k: n2(k) for k in TK_BRICKS}, {i: 1 for i in range(NB)}, [],
                         NB, ["U", 1, 0], gen_mod))
    g2 = 2 % gen_mod
    for c1 in (None,) + TK_CONTS:
        for c2 in (None,) + TK_CONTS:
            used = [k for k, c in ((TK_K1, c1), (TK_K2, c2)) if c is not None]
            cont = {k: c for k, c in ((TK_K1, c1), (TK_K2, c2)) if c is not None}
            id_opts = [dict(zip(used, p)) for p in itertools.permutations((0, 1), len(used))]
            for ids in id_opts:
                for gens in itertools.product((1, g2), repeat=len(used)):
                    gen = {0: 1, 1: 1}
                    for k, g in zip(used, gens):
                        gen[ids[k]] = g
                    free = sorted({0, 1} - set(ids.values()))
                    kind = ["N"] if cont else ["E"]
                    out.append(MiniWorld(cont, ids, gen, free, 2, kind, gen_mod))
    assert not set(others) & set(out[-1].cont)
    return out


def tk_mirror(w):
    m = Mirror()
    m.to = 0
    for k in TK_BRICKS:
        st = w.brick_state(k)
        if st is not None:
            m.bricks[k] = st
    m.entries = {TK_C: w.entry(TK_C)}
    return m


def tk_apply(m, e):
    m2 = m.copy()
    m2.apply(e)
    return m2


def two_key_check(gen_mod):
    ops1 = (None, "empty") + TK_CONTS
    n_seq = n_windows = n_p6 = n_reuse = n_cross = n_rep = n_exp = 0
    seen = set()
    for w0 in tk_starts(gen_mod):
        m0 = tk_mirror(w0)
        for seq in itertools.product(itertools.product(ops1, repeat=2), repeat=3):
            w = w0.copy()
            eps, acc, chunks = [], {}, set()
            for i, (o1, o2) in enumerate(seq):
                d = w.apply([(TK_K1, o1), (TK_K2, o2)])
                fr1 = finish_frags(w, delta_frags(d), set(d["changed_entries"]))
                ents = [(c, w.entry(c)) for c in d["changed_entries"]]
                e = encode(i, i + 1, fr1, ents, [], [], [])
                validate(e)
                eps.append(e)
                acc = compose_maps(acc, delta_frags(d))
                chunks |= set(d["changed_entries"])
                if {i_ for _, i_ in d["retired"]} & {i_ for _, i_ in d["allocated"]}:
                    n_reuse += 1
            n_seq += 1
            key = (w0.sig(), tuple(e.stream() for e in eps))
            if key in seen:
                continue
            seen.add(key)
            # P6: one tick of three applies, content read once at the end
            fr = finish_frags(w, acc, chunks)
            ents = [(c, w.entry(c)) for c in sorted(chunks, key=korder)]
            tick = encode(0, 3, fr, ents, [], [], [])
            validate(tick)
            whole = merge(merge(eps[0], eps[1]), eps[2])
            assert whole.stream() == tick.stream(), "P6 (two keys)"
            n_p6 += 1
            n_rep += sum(1 for r in tick.kept if r[3] & REP)
            n_exp += sum(1 for r in tick.kept if r[3] & EXP)
            # sequential states
            states = [m0]
            for e in eps:
                states.append(tk_apply(states[-1], e))
            for a in range(3):
                for b in range(a + 1, 3):
                    win = eps[a:b + 1]
                    left = fold(win)
                    validate(left)
                    if len(win) == 3:
                        right = merge(win[0], merge(win[1], win[2]))
                        assert left.stream() == right.stream(), "P2 (two keys)"
                    s = states[a].copy()
                    s.ack()
                    seqm = s
                    for e in win:
                        seqm = tk_apply(seqm, e)
                    one = tk_apply(s, left)
                    assert one.projection() == seqm.projection() and \
                        one.effect() == seqm.effect(), "P3 (two keys)"
                    born_at = {r[1]: r[0] for r in left.changed if r[4]}
                    if any(i in born_at and born_at[i] != k for k, i in left.retired):
                        n_cross += 1
                    n_windows += 1
    return n_seq, len(seen), n_windows, n_p6, n_reuse, n_cross, n_rep, n_exp


def p1_counterexample():
    """Section 8.6 P1: two valid epochs from inconsistent histories; the merge must refuse."""
    x = Epoch(0, 1, [], [(TK_K1, 7, 1, FULL, True, ("U", 1))], [], [], [], [], [])
    y = Epoch(1, 2, [], [(TK_K2, 7, 1, FULL, True, ("U", 1))], [], [], [], [], [])
    validate(x)
    validate(y)
    try:
        merge(x, y)
        return "merged (defect)"
    except MergeError as err:
        assert str(err) == "id"
    # revision 5: a state that admits x (the chunk a Node with an anchor brick, so section 8.5
    # step 6 of revision 7 holds); y must then fail
    m = Mirror()
    m.to = 0
    m.entries[TK_C] = ("N",)
    m.bricks[TK_BRICKS[-1]] = (100, 1, ("U", 1))
    mx = tk_apply(m, x)
    try:
        tk_apply(mx, y)
        return "a state applies both (defect)"
    except MergeError:
        return "refused (MergeError id); no state applies x then y"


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
    # Revision 2: revision 1's literal Mirror step 3 (a retirement does not touch `dirty`)
    Mirror.RECORD_RETIRE = False
    try:
        exhaustive()
        results["mirror: retirement not recorded (revision 1 text)"] = "NOT CAUGHT"
    except (AssertionError, MergeError):
        results["mirror: retirement not recorded (revision 1 text)"] = "caught"
    finally:
        Mirror.RECORD_RETIRE = True
    return results


def negative_controls_two_key():
    """Revision 2: a cross-key merge bug that the single-key check cannot see."""
    global merge
    good_merge = merge

    def cross_key_retire_dropped(x, y):
        r = good_merge(x, y)
        born = {c[1] for c in r.changed if c[4]}
        ret = [(k, i) for k, i in r.retired if not (i in born and
                                                   all(c[0] != k for c in r.changed))]
        return Epoch(r.frm, r.to, ret, r.changed, r.kept, r.entries, r.bodies, r.despawned,
                     r.events)

    out = {}
    merge = cross_key_retire_dropped
    try:
        two_key_check(2)
        out["retired (K1, x) dropped when x is born at K2"] = "NOT CAUGHT"
    except (AssertionError, MergeError):
        out["retired (K1, x) dropped when x is born at K2"] = "caught"
    finally:
        merge = good_merge
    return out


# --------------------------------------------------------------------------------------------
# Revision 2: the minimum retention window (lifecycle review, high finding). Engine-sized
# epochs on the model's EpochLog: 64 epochs, 24 MiB queue, 8 MiB stash; ordinary epochs of
# 0.36 MB (section 4 at the DE-3 rate) and one large epoch E(N) of 5 to 10 of 03's buildings
# removed in one tick (3.95-5.25 MB each, section 4). A consumer on its own thread pulls once per
# 60 Hz frame. Sweep over 1,000 frame phases per case; count phases with a resync (`Lagged`).
# --------------------------------------------------------------------------------------------
class SizedEpoch(Epoch):
    __slots__ = ()

    def __init__(self, frm, to, size):
        super().__init__(frm, to, [], [], [], [], [], [], [])
        self._size = size


def window_case(w, big_mb, slow, late_frame, phase, stash_big=False):
    T = 1000.0 / 60.0
    mib = 1 << 20
    st = new_stats()
    log = EpochLog(64, 32 * mib, st, w)          # 24 MiB queue + 8 MiB stash
    assert log.r_q == 24 * mib and log.r_s == 8 * mib
    N, n_ticks = 20, 40
    pubs, end = [], 0.0
    for k in range(1, n_ticks + 1):
        start = max(k * T, end)
        dur = 50.0 if (slow and k == N) else 1.3
        end = start + dur
        size = int(big_mb * 1e6) if k == N else 360000
        pubs.append((end, k, size))
    big_pub = pubs[N - 1][0]
    pulls = [phase + j * T for j in range(n_ticks + 4)]
    if late_frame:                                # one 2T frame: the pull after E(N) is late T
        first = next(i for i, p in enumerate(pulls) if p >= big_pub)
        del pulls[first]
    events = sorted([(t, 0, k, s) for t, k, s in pubs] + [(t, 1, None, None) for t in pulls])
    # stash case: another consumer holds the lock from just before E(N)'s publish to just after
    # E(N + 1)'s (a preempted holder), so E(N) and E(N + 1) are both stashed and the flushes
    # and pulls in between wait
    held = (pubs[N - 1][0] - 0.01, pubs[N][0] + 0.01) if stash_big else None
    last, resyncs = 0, 0
    for t, kind, k, size in events:
        log.lock_held = bool(held and held[0] <= t <= held[1])
        if kind == 0:
            log.publish(SizedEpoch(k - 1, k, size))
            log.lock_held = False
        elif log.lock_held:
            log.lock_held = False                 # this consumer waits for the lock: no pull
            continue
        else:
            log.flush()
            try:
                got = log.pull_since(last)
                if got:
                    last = got[-1].to
            except Lagged:
                resyncs += 1
                last = log.q[-1].to               # restart (from an image) at the newest tick
    return resyncs


def min_window_sweep(phases=1000):
    rows = []
    T = 1000.0 / 60.0
    cases = [("on time", False, False, False), ("one 2T frame", False, True, False),
             ("slow tick + catch-up", True, False, False),
             ("slow tick + catch-up + 2T frame", True, True, False),
             ("big epoch stashed, then one more", False, False, True)]
    for big_mb in (26.2, 39.5, 52.5):
        for name, slow, late, stash_big in cases:
            row = [big_mb, name]
            for w in (1, 2, 4, 8):
                bad = sum(1 for i in range(phases)
                          if window_case(w, big_mb, slow, late, i * T / phases, stash_big) > 0)
                row.append(bad)
            rows.append(row)
    ctrl = sum(1 for i in range(phases)
               if window_case(1, 0.36, True, True, i * T / phases) > 0)
    return rows, ctrl


# --------------------------------------------------------------------------------------------
# Revision 2: stop, pause and contended-lock publication (section 6 rule 2; V13).
# --------------------------------------------------------------------------------------------
def check_stop_pause():
    out = {}
    # stop: the last T9 meets a held lock; the next flush (lock free) publishes it
    st = new_stats()
    log = EpochLog(64, 64 * 1024, st)
    sim = Sim(3, 1 << 16)
    prod = Producer(sim.world, log, sim.bodies, st, check_multi_apply=False)
    for t in range(1, 51):
        log.lock_held = t == 50
        sim.step(prod)
        log.lock_held = False
    assert log.q[-1].to == 49 and [e.to for e in log.stash] == [50]
    assert prod.flush() and log.q[-1].to == 50 and not log.stash
    out["stop"] = "E(50) stashed at the last tick; published by the next flush"
    # pause: ticks stop at 20; the lock is held at T9 and for 3 more frames
    st = new_stats()
    log = EpochLog(64, 64 * 1024, st)
    sim = Sim(3, 1 << 16)
    prod = Producer(sim.world, log, sim.bodies, st, check_multi_apply=False)
    for t in range(1, 21):
        log.lock_held = t == 20
        sim.step(prod)
    frames = 0
    for f in range(1, 10):
        log.lock_held = f <= 3
        prod.flush()
        if log.q[-1].to == 20:
            frames = f
            break
    log.lock_held = False
    assert frames == 4
    out["pause"] = "E(20) visible at frame 4, the first frame with the lock free"
    # V13: the lock held for 100 publishes; one flush after release; then settle() contended
    st = new_stats()
    log = EpochLog(64, 64 * 1024, st)
    sim = Sim(3, 1 << 16)
    prod = Producer(sim.world, log, sim.bodies, st, check_multi_apply=False)
    for t in range(1, 101):
        log.lock_held = True
        sim.step(prod)
    log.lock_held = False
    assert prod.flush()
    tos = [e.to for e in log.q]
    assert tos == list(range(tos[0], 101)) and tos[-1] == 100
    try:
        log.pull_since(0)
        lagged = None
    except Lagged as lg:
        lagged = lg.oldest_from
    assert lagged == (log.q[0].frm if log.q[0].frm > 0 else None)
    log.lock_held = True
    sim.step(prod)                       # E(101) stashed
    prod.settle()                        # blocking: waits for the holder, then publishes
    assert log.q[-1].to == 101
    out["V13"] = ("100 publishes under a held lock: %d in the queue after one flush, %d stash "
                  "drops, Lagged(oldest_from=%s) for a consumer at 0; settle() publishes under "
                  "contention" % (len(log.q) - 1, st["stash_drops"], lagged))
    return out


# --------------------------------------------------------------------------------------------
# Section 6 rule 5's image rules, driven directly (the runs above rarely reach them). Revision 3:
# `flush` and `settle` serve a pending request too, after publishing.
# --------------------------------------------------------------------------------------------
def check_image_rules():
    out = {}
    st = new_stats()
    log = EpochLog(64, 64 * 1024, st)            # stash: 16 KiB, W = 8
    sim = Sim(3, 1 << 16)
    prod = Producer(sim.world, log, sim.bodies, st, check_multi_apply=False)
    for _ in range(100):                          # the queue no longer continues I(0)
        sim.step(prod)
    assert log.image is None and not log.slot_continued()
    # (a) a request at a tick whose epoch goes to the stash: nothing is built, the flag stays;
    # a flush while the lock is still held does nothing
    log.lock_held = True
    log.request_image()
    sim.step(prod)                                # E(101) stashed
    assert st["images_built"] == 0 and st["image_requests_deferred"] == 1 and log.image_req
    assert not prod.flush() and st["images_built"] == 0 and log.image_req
    # (b) the next flush gets the lock, publishes E(101) and builds I(101); a consumer takes the
    # lock before its put, so it waits in the stash, alone; a request meanwhile builds nothing
    log.lock_held = False
    log.hold_at_put = True
    assert prod.flush()
    log.hold_at_put = False
    assert st["images_built"] == 1 and log.stash_image is not None and log.stash_image.to == 101
    assert not log.stash and not log.image_req
    log.request_image()
    log.lock_held = True
    sim.step(prod)                                # E(102) stashed beside the waiting image
    assert st["images_built"] == 1 and st["image_requests_deferred"] == 2 and log.image_req
    # (c) the flush publishes E(102), moves I(101) to the slot, and serves the request with the
    # continued slot (flag cleared, nothing built)
    log.lock_held = False
    assert prod.flush() and log.image is not None and log.image.to == 101
    assert log.slot_continued() and not log.image_req
    assert st["image_requests_served_by_slot"] == 1 and st["images_built"] == 1
    out["(a)-(c)"] = ("a request at a stashed tick builds nothing, nor does a flush under the "
                      "held lock; the next flush built I(101), which waited in the stash alone; "
                      "a request meanwhile built nothing; the flush that moved I(101) to the "
                      "slot served it with the continued slot")
    # (d) a waiting image whose continuation the stash drops is dropped and the flag set again;
    # nothing is built while the stash holds epochs; the flush that empties the stash builds
    for _ in range(100):                          # the queue no longer continues I(101)
        sim.step(prod)
    assert log.image is None and not log.slot_continued()
    log.request_image()
    log.hold_at_put = True
    sim.step(prod)
    log.hold_at_put = False
    waiting_to = log.stash_image.to
    log.lock_held = True
    for _ in range(40):
        sim.step(prod)
    assert st["waiting_images_dropped"] == 1 and log.stash_image is None and log.image_req
    assert st["stash_drops"] > 0 and len(log.stash) >= log.w and st["images_built"] == 2
    log.lock_held = False
    assert prod.flush() and st["gap_clears"] == 1  # a gap: the queue restarts at the stash
    assert st["images_built"] == 3 and log.image.to == sim.tick and log.slot_continued()
    assert not log.image_req
    out["(d)"] = ("I(%d) dropped with its continuation after %d stash drops; nothing built "
                  "while the stash held epochs; the flush that emptied the stash built I(%d)"
                  % (waiting_to, st["stash_drops"], sim.tick))
    out["(e)"] = image_rule_e(True)
    ctrl = image_rule_e(False)
    out["(e) control"] = "revision 4's put: " + ctrl
    return out


def image_rule_e(drop_uncontinued):
    """Revision 5 (ADR 0021 revision 7, R-1): the queue's eviction at the drain takes a waiting
    image's continuation. M1's count: the lock is held for exactly `r_n` = 64 ticks after the image
    waits, so the stash keeps all 64 (no stash drop: the bytes never bind here); the next T9 gets
    the lock and appends 65 epochs, and eviction by count takes E(t + 1), the image's
    continuation. The image is dropped, the flag set again and counted, and the same finish_tick
    builds the next image. The control keeps revision 4's put without its assertion (a release
    build of it): the image reaches the slot, the slot rule drops it at once, the flag stays
    cleared, and the request is lost until the consumer asks again."""
    st = new_stats()
    log = EpochLog(64, 64 * 1024 * 1024, st)
    log.DROP_UNCONTINUED_WAITING_IMAGE = drop_uncontinued
    sim = Sim(3, 1 << 16)
    prod = Producer(sim.world, log, sim.bodies, st, check_multi_apply=False)
    for _ in range(100):                          # the queue holds 64; no longer continues I(0)
        sim.step(prod)
    assert len(log.q) == 64 and not log.slot_continued()
    log.request_image()
    log.hold_at_put = True
    sim.step(prod)                                # I(101) built; a consumer takes the lock first
    log.hold_at_put = False
    waiting_to = log.stash_image.to
    log.lock_held = True
    for _ in range(64):                           # E(102)..E(165) stashed, none dropped
        sim.step(prod)
    assert st["stash_drops"] == 0 and len(log.stash) == 64 and log.stash[0].frm == waiting_to
    assert st["images_built"] == 1 and not log.image_req
    log.lock_held = False
    sim.step(prod)                                # T9 of 166: 65 epochs reach the queue
    assert st["evict_count"] > 0 and log.q[0].frm > waiting_to
    if not drop_uncontinued:
        assert log.image is None and not log.image_req and st["images_built"] == 1
        return ("I(%d) put in the slot and dropped by the slot rule in the same drain; the flag "
                "stays cleared; no image built" % waiting_to)
    assert st["waiting_images_dropped"] == 1 and st["images_built"] == 2
    assert log.image is not None and log.image.to == sim.tick and log.slot_continued()
    assert not log.image_req
    return ("I(%d) waiting with 64 stashed epochs; the T9 that got the lock evicted its "
            "continuation by count: dropped, flag set again, counted (waiting_images_dropped "
            "= 1); the same finish_tick built I(%d)" % (waiting_to, sim.tick))


# --------------------------------------------------------------------------------------------
# Revision 3: image requests while no tick runs (a pause, the end of a run). Section 6 rule 5;
# V13, V14. Each case also runs with revision 2's producer (only finish_tick serves), which must
# leave the request unserved: the check can see the defect it guards against.
# --------------------------------------------------------------------------------------------
def images_without_ticks_case(case, serve_outside_ticks):
    st = new_stats()
    log = EpochLog(64, 64 * 1024, st)
    sim = Sim(3 if case != 2 else 5, 1 << 16)
    prod = Producer(sim.world, log, sim.bodies, st, check_multi_apply=False)
    prod.serve_outside_ticks = serve_outside_ticks
    if case == 0:
        # end of a run: a consumer applied I(0) and stalled through 300 ticks; the producer
        # stops and settles; the consumer then meets Lagged and requests an image
        m = Mirror()
        m.apply(prod.first_image)
        for _ in range(300):
            sim.step(prod)
        prod.settle()
        try:
            log.pull_since(m.to)
            raise AssertionError("expected Lagged")
        except Lagged:
            pass
        assert not log.slot_continued()
        log.request_image()
        served = None
        for it in range(1, 1001):                 # the driver: settle, then flush per iteration
            prod.flush()
            if log.slot_continued():
                served = it
                break
        if served:
            m.apply(log.image)
            assert m.projection() == sim.projection() and m.to == 300
        return served, st
    if case == 1:
        # a request deferred at the last tick before a pause (E(101) stashed), then a pause
        for _ in range(100):
            sim.step(prod)
        log.request_image()
        log.lock_held = True
        sim.step(prod)
        log.lock_held = False
        assert st["image_requests_deferred"] == 1 and log.image_req
    else:
        # a request made during a pause, after the slot's I(0) stopped being continued
        for _ in range(100):
            sim.step(prod)
            prod.flush()
        assert not log.slot_continued()
        log.request_image()
    served = None
    for it in range(1, 1001):                     # paused: flush once per iteration, no tick
        log.lock_held = it == 1 and case == 2     # the first paused flush meets a held lock
        prod.flush()
        log.lock_held = False
        if log.slot_continued() and log.image.to == sim.tick:
            served = it
            break
    if served:
        img = log.image
        m = Mirror()
        m.apply(img)
        assert m.projection() == sim.projection() and not log.image_req
        assert img.stream() == build_image(sim.world, sim.tick, sim.bodies).stream()
    return served, st


def check_images_without_ticks():
    out = {}
    names = {0: "end of a run: Lagged after settle()",
             1: "request deferred at the last tick (E(101) stashed), then a pause",
             2: "request during a pause; the first paused flush meets a held lock"}
    for case in (0, 1, 2):
        served, st = images_without_ticks_case(case, True)
        ctrl, st2 = images_without_ticks_case(case, False)
        assert served is not None and ctrl is None and st2["images_built"] == 0
        out[names[case]] = ("served at paused iteration %d (%d image built); revision 2's "
                            "producer: not served in 1,000 iterations" % (served,
                                                                         st["images_built"]))
    return out


# --------------------------------------------------------------------------------------------
# Revision 4: a consumer that starts before tick 1 while no tick runs (a paused start, C1, C6).
# The queue is empty until the first epoch reaches it, and an empty queue continues the slot's
# I(0) (section 6 rule 5). Control: revision 3's model read an empty queue as not continuing,
# so every paused iteration built I(0) again and the consumer never took it.
# --------------------------------------------------------------------------------------------
def start_before_first_tick_case(rev3_reading, iterations=100):
    st = new_stats()
    log = EpochLog(64, 64 * 1024, st)
    if rev3_reading:
        log.slot_continued = lambda: (log.image is not None and bool(log.q)
                                      and log.q[0].frm <= log.image.to)
    sim = Sim(3, 1 << 16)
    prod = Producer(sim.world, log, sim.bodies, st, check_multi_apply=False)
    got = None
    for it in range(1, iterations + 1):      # paused before tick 1: flush once per iteration
        if log.slot_continued():             # C6: take the slot's image, else request one
            got = it
            break
        log.request_image()
        prod.flush()
    return got, st, log, sim, prod


def check_start_before_first_tick():
    got, st, log, sim, prod = start_before_first_tick_case(False)
    assert got == 1 and st["images_built"] == 0 and log.image is prod.first_image
    m = Mirror()
    m.apply(log.image)                       # I(0): the state S(0)
    assert m.to == 0 and m.projection() == sim.projection()
    for _ in range(3):                       # ticks start; the consumer follows from I(0)
        sim.step(prod)
        prod.flush()
        for x in log.pull_since(m.to):
            m.apply(x)
        assert m.to == sim.tick and m.projection() == sim.projection()
    ctrl, st2, _, _, _ = start_before_first_tick_case(True)
    assert ctrl is None and st2["images_built"] == 100
    return ("the consumer took I(0) from the slot at paused iteration %d, %d images built, and "
            "followed ticks 1-3 from it; revision 3's reading (an empty queue does not continue "
            "the slot): no image taken in 100 iterations, %d images built"
            % (got, st["images_built"], st2["images_built"]))


# --------------------------------------------------------------------------------------------
# Revision 3: the audio worker's horizon (section 7.5), driven with a stub log whose epochs carry
# events only. One worker job and one real-time drain per tick unless stated; H = 2.
# --------------------------------------------------------------------------------------------
class _StubChecker:
    def __init__(self):
        self.emitted = []

    def check_state(self, mirror, who):
        pass


class _StubLog:
    def __init__(self, n=64):
        self.q = deque()
        self.n = n
        self.image = Epoch(None, 0, [], [], [], [], [], [], [])
        self.requests = 0
        self.pending_image = False

    def publish(self, e):
        self.q.append(e)
        while len(self.q) > self.n:
            self.q.popleft()

    def slot_continued(self):
        return self.image is not None and (not self.q or self.q[0].frm <= self.image.to)

    def pull_since(self, last_to):
        if not self.q or self.q[-1].to <= last_to:
            return []
        if self.q[0].frm > last_to:
            raise Lagged(self.q[0].frm)
        return [e for e in self.q if e.to > last_to]

    def request_image(self):
        self.requests += 1
        self.pending_image = True


def audio_horizon_case(events_per_tick, ring_cap, rule, horizon=2, rt_stall=None, rt_rate=None,
                       n_ticks=400, job_every=None):
    log, chk = _StubLog(), _StubChecker()
    st = new_stats()
    aw = AudioWorker(log, chk, random.Random(1), [], [rt_stall] if rt_stall else [], st,
                     ring_cap=ring_cap, horizon=horizon, skips=False, rule=rule)
    for t in range(1, n_ticks + 1):
        evs = [(t, i) for i in range(events_per_tick(t))]
        chk.emitted.extend(evs)
        log.publish(Epoch(t - 1, t, [], [], [], [], [], [], evs))
        if log.pending_image:                     # served at the next tick
            log.image = Epoch(None, t, [], [], [], [], [], [], [])
            log.pending_image = False
        if job_every is None or t % job_every == 0:
            aw.worker_step(t)
        if rt_rate is None:
            aw.realtime_step(t)
        elif not (rt_stall and rt_stall[0] <= t < rt_stall[1]):
            for _ in range(min(rt_rate, len(aw.ring))):
                aw.received.append(aw.ring.popleft())
                aw.popped += 1
    for k in range(1, 1001):                      # drain: no new epochs, a healthy real-time side
        if aw.pending is None and not aw.ring and not aw.waiting:
            break
        aw.worker_step(n_ticks + k)
        aw.realtime_step(n_ticks + k)
    assert aw.pending is None and not aw.ring
    if not st["audio_geo_resyncs"]:               # exactly once, in order, minus counted drops
        dropped = set(aw.dropped)
        want = [ev for ev in chk.emitted if ev not in dropped]
        assert aw.handed_to == n_ticks and aw.received == want, "audio horizon: order or loss"
    return {"dropped": st["audio_ring_drops"], "waits": st["audio_ring_waits"],
            "resyncs": st["audio_geo_resyncs"], "delivered": len(aw.received),
            "emitted": len(chk.emitted)}


def check_audio_horizon():
    cases = [
        ("(a) 20 events per tick, ring 64, real-time stall at ticks 50-350 of 450",
         dict(events_per_tick=lambda t: 20, ring_cap=64, rt_stall=(50, 350), n_ticks=450)),
        ("(b) one epoch of 10 events after 19 quiet ticks, ring 3",
         dict(events_per_tick=lambda t: 10 if t == 20 else 0, ring_cap=3, n_ticks=60)),
        ("(c) 5 events after 5 quiet ticks, ring 3",
         dict(events_per_tick=lambda t: 5 if t == 6 else 0, ring_cap=3, n_ticks=40)),
        ("(c') two 3-event epochs in one job after quiet ticks, ring 3",
         dict(events_per_tick=lambda t: 3 if t in (11, 12) else 0, ring_cap=3, n_ticks=40,
              job_every=2)),
        ("(c'') 1 event per tick, quiet ticks 21-25, then 5 events, ring 3",
         dict(events_per_tick=lambda t: 0 if 21 <= t <= 25 else (5 if t == 26 else 1),
              ring_cap=3, n_ticks=60)),
        ("(e) 3 events per tick, ring 8, real-time thread drains at most 2 per tick",
         dict(events_per_tick=lambda t: 3, ring_cap=8, rt_rate=2, n_ticks=600)),
    ]
    out = {}
    for name, kw in cases:
        r = audio_horizon_case(rule="lag", **kw)
        r2 = audio_horizon_case(rule="rev2", **kw)
        rb = audio_horizon_case(rule="both", **kw)
        r1 = audio_horizon_case(rule="lag", horizon=10 ** 9, **kw)   # revision 1: never drops
        key = name[:name.index(")") + 1]
        assert r["resyncs"] == 0 and rb["resyncs"] == 0, name   # no real-time behaviour forces
        #                                                          a resync
        if key in ("(b)", "(c)", "(c')", "(c'')"):
            # a healthy real-time thread: every event delivered, none dropped
            assert r["dropped"] == 0 and r["delivered"] == r["emitted"], name
            assert rb["dropped"] == 0 and rb["delivered"] == rb["emitted"], name
            assert r2["dropped"] > 0, name            # revision 2's rule dropped them
        if key == "(a)":
            assert r["dropped"] > 0 and r1["resyncs"] > 0, name
        if key == "(e)":
            assert r["dropped"] > 0 and r2["resyncs"] > 0, name   # revision 2 resynced
        out[name] = ("dropped %d, ring waits %d, resyncs %d, delivered %d of %d; the check's "
                     "proposal (idle while non-empty, or lag): dropped %d, resyncs %d; revision "
                     "2's rule: dropped %d, resyncs %d; never dropping (revision 1): resyncs %d"
                     % (r["dropped"], r["waits"], r["resyncs"], r["delivered"], r["emitted"],
                        rb["dropped"], rb["resyncs"], r2["dropped"], r2["resyncs"],
                        r1["resyncs"]))
    return out


# --------------------------------------------------------------------------------------------
# --------------------------------------------------------------------------------------------
# Revision 5 (ADR 0021 revision 7): the later parts' frame and the decoder's rule for reserved
# parts (section 3, section 10.2 item 5, section 10.3), and the representation preconditions of
# section 8.5 steps 2 and 6 with the merge's `representation` error (review finding F3).
# --------------------------------------------------------------------------------------------
def check_part_frames():
    st = new_stats()
    log = EpochLog(64, 64 * 1024, st)
    sim = Sim(3, 1 << 16)
    prod = Producer(sim.world, log, sim.bodies, st, check_multi_apply=False)
    eps = [sim.step(prod) for _ in range(60)]
    n_ev = n_bo = n_voxel_only = 0
    for e in eps:
        b = e.stream()
        d = decode_stream(b)
        assert d.stream() == b and d.digest() == e.digest(), "round trip"
        voxel = Epoch(e.frm, e.to, e.retired, e.changed, e.kept, e.entries, [], [], [])
        vb = voxel.stream()
        # the voxel part's bytes do not depend on the later parts, and a voxel-only epoch's
        # stream ends with its voxel part (no empty frame), as in revision 6's format 1
        assert b[:len(vb)] == vb and decode_stream(vb).stream() == vb
        n_ev += bool(e.events)
        n_bo += bool(e.bodies or e.despawned)
        n_voxel_only += not (e.events or e.bodies or e.despawned)
        rest = b[len(vb):]
        tags = []
        i = 0
        while i < len(rest):
            tags.append(rest[i])
            i += 6 + int.from_bytes(rest[i + 2:i + 6], "little")
        assert tags == sorted(set(tags)) and set(tags) <= set(MODEL_PART_TAGS)
    assert n_ev and n_bo and n_voxel_only, (n_ev, n_bo, n_voxel_only)
    both = next(e for e in eps if e.events and (e.bodies or e.despawned))
    b = both.stream()
    vlen = len(Epoch(both.frm, both.to, both.retired, both.changed, both.kept, both.entries,
                     [], [], []).stream())
    ev_len = 6 + int.from_bytes(b[vlen + 2:vlen + 6], "little")
    ev_part, bo_part = b[vlen:vlen + ev_len], b[vlen + ev_len:]
    assert ev_part[0] == EVENT_TAG and bo_part[0] == BODY_TAG

    def rejected(bad):
        try:
            decode_stream(bad)
        except DecodeError as err:
            return str(err)
        return "accepted"

    cases = {}
    for tag in (ENVIRONMENT_TAG, FIELD_TAG, PLANE_TAG):
        for frame in (bytes([tag]), bytes([tag, 1, 0, 0, 0, 0]), bytes([tag, 1, 2, 0, 0, 0, 7, 7])):
            r = rejected(b + frame)
            assert r == "reserved part 0x%02x" % tag, r
            cases.setdefault("reserved part", 0)
            cases["reserved part"] += 1
    for byte in range(256):
        if byte in RESERVED_TAGS:
            continue
        assert rejected(b + bytes([byte, 1, 0, 0, 0, 0])) == "trailing bytes"
        cases.setdefault("trailing bytes", 0)
        cases["trailing bytes"] += 1
    checks = [
        ("part order", b[:vlen] + bo_part + ev_part),
        ("part order", b + ev_part),
        ("part version", b[:vlen] + bytes([EVENT_TAG, 2]) + ev_part[2:] + bo_part),
        ("empty part", b[:vlen] + bytes([EVENT_TAG, 1, 4, 0, 0, 0, 0, 0, 0, 0]) + bo_part),
        ("part length", b[:vlen] + ev_part[:2] + (ev_len - 5).to_bytes(4, "little")
         + ev_part[6:] + bo_part),
    ]
    for want, bad in checks:
        r = rejected(bad)
        assert r in (want, "truncated"), (want, r)
        cases[want] = cases.get(want, 0) + 1
    # control: a decoder that skipped the reserved part would return an epoch whose stream and
    # digest differ from the bytes it was given (V12's round trip and the digest break)
    skipped = decode_stream(b)
    with_reserved = b + bytes([PLANE_TAG, 1, 0, 0, 0, 0])
    assert skipped.stream() != with_reserved and xxh64(with_reserved) != skipped.digest()
    return ("%d real epochs round-trip (%d with events, %d with bodies, %d voxel-only, whose "
            "streams end with the voxel part); rejected: %s; control: skipping a reserved part "
            "would change the stream and the digest" % (len(eps), n_ev, n_bo, n_voxel_only,
                                                          ", ".join("%s %d" % kv for kv in
                                                                    sorted(cases.items()))))


def check_representation():
    """Section 8.5 steps 2 and 6 (revision 7), on directed transitions after an image whose
    chunk A is Uniform (material 3, ids 1000 + n2), chunk B a Node with one brick, the rest Empty.
    Each refused transition is one no world produces (review finding F3 (a)-(d)); each admitted
    one merges onto the image into exactly the image of the state the consumer reaches."""
    A, B, C = CHUNKS[0], CHUNKS[1], CHUNKS[2]
    ka, kb, kc = CHUNK_BRICKS[A], CHUNK_BRICKS[B], CHUNK_BRICKS[C]
    pay = ("P", bytes([0xB8, 3, 0, 0, 0, 0, 0, 0, 0]))
    ents = [(c, ("U", 3, 1000) if c == A else ("N",) if c == B else ("E", (0,) * 6))
            for c in CHUNKS]
    img = Epoch(None, 0, [], [(kb[0], 5, 1, FULL, True, ("U", 2))], [], ents, [], [], [])
    validate(img)

    def tr(retired=(), changed=(), kept=(), entries=()):
        srt = lambda lst: sorted(lst, key=lambda r: korder(r[0]))
        e = Epoch(0, 1, srt(retired), srt(changed), srt(kept), srt(entries), [], [], [])
        validate(e)
        return e

    def mirror_of(*eps):
        m = Mirror()
        for e in eps:
            m.apply(e)
        return m

    def outcome(y):
        try:
            seq = mirror_of(img, y)
        except MergeError as err:
            mo = str(err)
        else:
            mo = "admitted"
        try:
            mg = merge(img, y)
            validate(mg)
            mr = "valid image"
            if mo == "admitted":
                assert mirror_of(mg).projection() == seq.projection(), "P3"
                mr = "the consumer's image"
        except MergeError as err:
            mr = str(err)
        return mo, mr

    conv0 = (ka[0], 1000, 2, 1, False, pay)
    rep_rest = [(k, 1000 + n2(k), 1, REP, 3) for k in ka[1:]]
    exp_rest = [(k, 1000 + n2(k), 1, EXP, None) for k in ka[1:]]
    cases = [
        ("control: A to Node, the other bricks REPRESENTATION",
         tr(changed=[conv0], kept=rep_rest, entries=[(A, ("N",))]),
         ("admitted", "the consumer's image")),
        ("(a) A to Node, the other bricks unlisted",
         tr(changed=[conv0], entries=[(A, ("N",))]), ("representation", "valid image")),
        ("(b) A to Node, the other bricks EXPOSURE only",
         tr(changed=[conv0], kept=exp_rest, entries=[(A, ("N",))]),
         ("representation", "missing content in an image")),
        ("(c) A to Empty without retirements",
         tr(entries=[(A, ("E", (0,) * 6))]), ("representation", "valid image")),
        ("A to Empty, every brick retired",
         tr(retired=[(k, 1000 + n2(k)) for k in ka], entries=[(A, ("E", (0,) * 6))]),
         ("admitted", "the consumer's image")),
        ("(d) C to Node without a brick",
         tr(entries=[(C, ("N",))]), ("representation", "representation")),
        ("a brick born in C, C's entry unlisted",
         tr(changed=[(kc[0], 9, 1, FULL, True, ("U", 2))]), ("representation", "representation")),
        ("a brick born in C, C to Node",
         tr(changed=[(kc[0], 9, 1, FULL, True, ("U", 2))], entries=[(C, ("N",))]),
         ("admitted", "the consumer's image")),
        ("B's last brick retired, B's entry unlisted",
         tr(retired=[(kb[0], 5)]), ("representation", "representation")),
        ("B to Empty, the brick kept", tr(entries=[(B, ("E", (0,) * 6))]),
         ("representation", "representation")),
        ("a brick of A changed, A still Uniform", tr(changed=[conv0]),
         ("representation", "brick of a Uniform chunk disagrees with its entry")),
        ("a brick born in C with an implied id of A", tr(changed=[(kc[0], 1003, 1, FULL, True,
                                                                     ("U", 2))],
                                                          entries=[(C, ("N",))]),
         ("one id at two keys", "id")),
    ]
    got = {}
    for name, y, want in cases:
        o = outcome(y)
        assert o == want, (name, o, want)
        got[name] = o
    # control: revision 4's consumer (no representation preconditions) admits every refused
    # case, and for each of them P1 or P3 fails: the merge errs, or its image is not the state
    # the consumer reaches. The preconditions are what makes P1 and P3 hold.
    refused = [(n, y) for n, y, w in cases if w[0] == "representation"]
    Mirror.REPRESENTATION_CHECKS = False
    try:
        broken = 0
        for name, y in refused:
            seq = mirror_of(img, y)
            try:
                mg = merge(img, y)
                validate(mg)
                ok = mirror_of(mg).projection() == seq.projection()
            except MergeError:
                ok = False
            assert not ok, name
            broken += 1
    finally:
        Mirror.REPRESENTATION_CHECKS = True
    return ("%d directed transitions after an image: %d refused by the representation "
            "preconditions (F3 (a)-(d) among them), the merge answering each with a valid image "
            "or an error, never an invalid image; %d admitted, each merged into the image of "
            "the state the consumer reaches; an implied id reused: IdTwice and MergeError id. "
            "Control, revision 4's consumer: admits all %d refused ones, and P1 or P3 fails for "
            "each" % (len(cases), len(refused), sum(1 for _, _, w in cases if w[0] == "admitted"),
                      broken))


def main():
    quick = "--quick" in sys.argv
    t_start = time.time()
    print("python", sys.version.split()[0], "| mode:", "quick" if quick else "full")
    check_xxh64()
    print("xxh64: vx-core's 8 published vectors reproduced")
    print("model world: %d chunks, %d brick keys, %d voxels per brick; voxel-part bound of any "
          "transition: %d B" % (len(CHUNKS), len(BRICKS), NV, VOXEL_UB))
    n_ticks = 900 if quick else 2400

    # 1. the exhaustive single-key algebra check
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
        print("negative controls (single key):", nc)
        assert all(v == "caught" for v in nc.values())

    # 2. revision 2: P1 across keys, and the two-key check with one shared id pool
    p1 = p1_counterexample()
    print("P1 counterexample (x = changed (K1, 7, born), y = changed (K2, 7, born)):", p1)
    assert p1.startswith("refused")
    for g in (2, 4):
        t0 = time.time()
        r = two_key_check(g)
        print("two-key check, generations mod %d: %d apply sequences (%d distinct); %d windows "
              "(P2, P3 with effect, VR6), %d P6 ticks; same-apply id reuse in %d applies; "
              "%d windows retire an id at one key that is born at the other; %d REPRESENTATION "
              "and %d EXPOSURE records (%.1f s)" % ((g,) + r + (time.time() - t0,)))
    if not quick:
        nc2 = negative_controls_two_key()
        print("negative controls (two keys):", nc2)
        assert all(v == "caught" for v in nc2.values())

    # 3. the reference run: consumers with lags and stalls; the renderer stalls 2.5 s
    base = run(7, n_ticks, 101, 1 << 16, render_stall_frames=(600, 900), geo_stall=(500, 700),
               rt_stall=(1000, 1200), lock_storm=(300, 304))
    st = base["stats"]
    print("reference run: %d ticks in %.0f s" % (n_ticks, base["secs"]))
    for k in sorted(st):
        print("   %-36s %s" % (k, st[k]))
    print("   memory peak (distinct epochs alive): %d B; log peak %d B; image peak %d B" %
          (base["mem_peak"], st["log_peak"], base["image_peak"]))
    print("   audio worker: %d events delivered exactly once in order; %d lost in %d counted "
          "gaps (%d ticks); %d dropped at a full ring; most events in one tick: %d" %
          (base["audio"][0], base["audio"][1], st["audio_event_gaps"],
           base["audio"][2], base["audio"][3], base["max_events"]))
    rng = random.Random(5)
    n_assoc = assoc_random(base["history"], rng, 150 if quick else 400)
    print("random associativity runs on real epochs: %d (every adjacent triple and four "
          "bracketings each)" % n_assoc)

    # 4. (e) determinism: the same simulation with other consumer behaviour, or none
    cap = 2 * base["max_events"]
    small = max(1, base["max_events"] // 2)
    variants = [
        ("no consumers", dict(consumers=False)),
        ("other consumer seed", dict(consumers_seed=202)),
        ("long lock storm + tight log", dict(consumers_seed=303, lock_storm=(200, 290),
                                             r_n=16, r_b=6 * 1024)),
        ("renderer stalls 5 s", dict(consumers_seed=404, render_stall_frames=(400, 1000))),
        ("offline run: settle() after every tick, a reader of the log",
         dict(consumers_seed=505, offline=True)),
        ("renderer and audio worker stall through the last tick",
         dict(consumers_seed=808, render_stall_frames=(2 * n_ticks - 400, 2 * n_ticks + 600),
              geo_stall=(n_ticks - 150, n_ticks + 10 ** 9))),
        ("ring of %d records (2 x the most events in one tick)" % cap,
         dict(consumers_seed=606, ring_cap=cap)),
        ("ring of %d records (2 x the most events in one tick), no late worker jobs" % cap,
         dict(consumers_seed=606, ring_cap=cap, aw_skips=False)),
        ("ring of %d records (fewer than the most events in one tick)" % small,
         dict(consumers_seed=616, ring_cap=small)),
        ("ring of %d records (fewer than the most events in one tick), no late worker jobs"
         % small, dict(consumers_seed=616, ring_cap=small, aw_skips=False)),
        ("ring of %d records, real-time thread stalls 5 s" % cap,
         dict(consumers_seed=707, ring_cap=cap, rt_stall=(600, 900))),
        ("ring of %d records, real-time thread stalls 5 s, no late worker jobs" % cap,
         dict(consumers_seed=707, ring_cap=cap, rt_stall=(600, 900), aw_skips=False)),
        ("control: as above with revision 1's worker (waits while the ring is full)",
         dict(consumers_seed=707, ring_cap=cap, rt_stall=(600, 900), aw_skips=False,
              aw_horizon=10 ** 9)),
    ]
    for name, kw in variants:
        args = dict(sim_seed=7, n_ticks=n_ticks, consumers_seed=101, gen_mod=1 << 16,
                    check_every_tick=False)
        args.update(kw)
        r = run(**args)
        same = r["digests"] == base["digests"] and r["projections"] == base["projections"] \
            and r["meters"] == base["meters"]
        s = r["stats"]
        print("determinism vs reference [%s]: per-tick epoch digests, work meters and world "
              "projections %s; resyncs render=%d audio=%d; stash publishes %d, stash drops %d, "
              "gap clears %d, flush publishes %d, images built %d" %
              (name, "IDENTICAL" if same else "DIFFER", s["render_resyncs"],
               s["audio_geo_resyncs"], s["stash_publishes"], s["stash_drops"], s["gap_clears"],
               s["flush_publishes"], s["images_built"]))
        assert same
        if s["images_built"]:
            print("   image requests: %d images built; %d deferred (E(tick) stashed or an image "
                  "waiting); %d served by the slot's image; %d waiting images dropped with "
                  "their continuation" % (s["images_built"], s["image_requests_deferred"],
                                          s["image_requests_served_by_slot"],
                                          s["waiting_images_dropped"]))
        if "audio" in r:
            print("   audio: %d delivered, %d lost in %d counted gaps, %d dropped at a full ring"
                  % (r["audio"][0], r["audio"][1], s["audio_event_gaps"], r["audio"][3]))
        if kw.get("offline"):
            print("   offline reader: %d ticks at S(N) after settle(); without settle() it would "
                  "have waited on the stash at %d ticks" % (s["offline_reader_ticks"],
                                                           s["offline_reader_would_block"]))
            assert s["offline_reader_ticks"] == n_ticks
            assert s["offline_reader_would_block"] > 0     # revision 1 (no settle) would hang
        if "end_drain_iterations" in s:
            print("   end of the run: every consumer drained to S(%d) in %d platform-loop "
                  "iterations without a tick" % (n_ticks, s["end_drain_iterations"]))
        if kw.get("geo_stall"):
            # both consumers met Lagged only after the last tick; flush() served their images
            assert s["render_resyncs"] >= 1 and s["audio_geo_resyncs"] >= 1
            assert s["end_drain_iterations"] > 600
            print("   after the last tick's T9 (flush and settle only): %d images built, %d "
                  "requests served by the slot's image" % r["end_serves"])
            assert sum(r["end_serves"]) >= 1
            # control: revision 2's producer (only finish_tick serves requests) never drains
            args["producer_rev2"] = True
            try:
                run(**args)
                ctrl = "drained"
            except AssertionError as ex:
                ctrl = str(ex)
            assert ctrl == "a consumer did not drain after the last tick", ctrl
            print("   control, revision 2's producer: %s" % ctrl)
        if kw.get("ring_cap") and not kw.get("rt_stall"):
            print("   ring waits (the worker held an epoch's records for a later job): %d; "
                  "epochs with more events than the ring, delivered whole over several jobs: "
                  "%d; records dropped while the worker was more than H ticks behind: %d"
                  % (s["audio_ring_waits"], s["audio_epochs_above_ring"], r["audio"][3]))
            if kw.get("aw_skips") is False:
                # a worker whose jobs run on time never falls out of retention
                assert s["audio_geo_resyncs"] == 0
                if kw["ring_cap"] >= base["max_events"]:
                    assert r["audio"][3] == 0, "a ring with room: no record is dropped"
        if kw.get("rt_stall") and kw.get("aw_skips") is False:
            if kw.get("aw_horizon"):
                # revision 1: the worker stops pulling while the ring is full, its geometry
                # falls out of retention and it resyncs from an image
                assert s["audio_geo_resyncs"] > 0 and r["audio"][3] == 0
            else:
                # revisions 2 and 3: past the horizon the worker drops (counted) and keeps its
                # geometry within retention: no resync
                assert s["audio_geo_resyncs"] == 0 and r["audio"][3] > 0

    # 5. (d) memory under stalls of growing length
    peaks = []
    for secs in (0, 1, 2.5, 5, 10):
        frames = int(secs * 120)
        r = run(11, 1500, 9, 1 << 16, check_every_tick=False,
                render_stall_frames=(600, 600 + frames) if frames else None, check_seq=0.0)
        st = r["stats"]
        peaks.append((secs, r["mem_peak"], st["log_peak"], st["log_total_peak"],
                      st["render_resyncs"], r["render_peak"], r["image_peak"]))
    for p in peaks:
        print("stall %4.1f s: all epoch memory peak %6d B; queue peak %6d B; queue+stash peak "
              "%6d B (rule 4 asserted at every publish); render resyncs %d; render-held peak "
              "%6d B; image peak %6d B" % p)

    # 6. generation wrap: a tiny generation modulus, so (id, generation) pairs recur often
    r = run(13, 600 if quick else 1200, 17, 4, render_stall_frames=(300, 500))
    s = r["stats"]
    print("generation modulus 4: all checks pass; render switches %d, resyncs %d, seq-equiv "
          "checks %d; resync diff: %d bricks kept below the bound, %d equal (key, id, gen) "
          "pairs beyond it, %d of them with different content" %
          (s["render_switches"], s["render_resyncs"], s["seq_equiv_checked"],
           s["resync_kept_bricks"], s["resync_equal_beyond_bound"],
           s["resync_equal_beyond_bound_differ"]))
    # negative control for the C6 bound: equal triples beyond it can hold different content
    assert s["resync_equal_beyond_bound_differ"] > 0

    # 7. the minimum retention window
    t0 = time.time()
    rows, ctrl = min_window_sweep(200 if quick else 1000)
    print("minimum window sweep (phases with a resync, of %d): W = 1 / 2 / 4 / 8 (%.0f s)"
          % (200 if quick else 1000, time.time() - t0))
    for row in rows:
        print("   E(N) = %5.1f MB, %-34s %4d %4d %4d %4d" % tuple(row))
    print("   control (no large epoch, slow tick + catch-up + 2T frame, W = 1): %d" % ctrl)
    assert ctrl == 0 and all(row[5] == 0 for row in rows)
    # revision 1's rule (W = 1) must fail every case but the on-time one: the sweep can
    # see the defect it guards against
    assert all(row[2] > 0 for row in rows if row[1] != "on time")

    # 8. stop, pause and contended publication
    for k, v in check_stop_pause().items():
        print("%s: %s" % (k, v))
    for k, v in check_image_rules().items():
        print("image rules %s: %s" % (k, v))
    print("later parts (revision 7): %s" % check_part_frames())
    print("representation preconditions (revision 7): %s" % check_representation())
    for k, v in check_images_without_ticks().items():
        print("image while no tick runs [%s]: %s" % (k, v))
    print("image while no tick runs [a consumer starts before tick 1, paused]: %s"
          % check_start_before_first_tick())
    for k, v in check_audio_horizon().items():
        print("audio horizon %s: %s" % (k, v))
    print("ALL CHECKS PASSED (%.0f s)" % (time.time() - t_start))


if __name__ == "__main__":
    main()
