//! DEFLATE compressor: hash-chain LZ77 plus per-block choice of dynamic, fixed or stored
//! encoding. See the module documentation of [`crate::deflate`] for the design.

use super::huffman::{canonical_codes, limited_lengths_min2};
use super::{
    CL_ORDER, DIST_BASE, DIST_EXTRA, LENGTH_BASE, LENGTH_EXTRA, MAX_MATCH, MIN_MATCH, fixed_litlen_lengths,
};

/// Highest compression level.
pub const MAX_LEVEL: u8 = 9;

const WINDOW_SIZE: usize = 1 << 15;
const WINDOW_MASK: u32 = (WINDOW_SIZE - 1) as u32;
/// Largest distance the match finder produces. One less than DEFLATE's 32 768 so that a
/// candidate's chain link can never have been overwritten by a newer position (see `insert`).
const MAX_DIST: u32 = (WINDOW_SIZE - 1) as u32;
/// Bits of the 4-byte hash (chain heads).
const HASH_BITS: u32 = 15;
/// Bits of the 3-byte hash (single-entry table).
const HASH3_BITS: u32 = 15;
/// Length-3 matches farther than this are not worth their distance code (zlib's TOO_FAR).
const TOO_FAR: usize = 4096;
/// Symbols per block before the block is flushed.
const BLOCK_SYMBOLS: usize = 1 << 14;
/// Positions are stored in the hash tables as `pos - segment_base + POS_OFFSET`, so the value 0
/// ("empty") always looks farther away than `MAX_DIST`.
const POS_OFFSET: u32 = 1 << 16;
/// Hash tables are reset every this many input bytes so stored positions fit in `u32`.
const DEFAULT_SEGMENT: usize = 1 << 30;

/// Match-finder parameters per level (same values as zlib's `configuration_table`).
#[derive(Clone, Copy)]
struct Params {
    /// Reduce the chain search to a quarter when the previous match is at least this long.
    good: usize,
    /// Lazy levels: do not search at the next position when the pending match is at least this
    /// long. Greedy levels: insert the positions inside a match only if it is at most this long.
    lazy: usize,
    /// Stop searching once a match this long is found.
    nice: usize,
    /// Maximum number of chain links followed.
    chain: u32,
    /// Lazy (true) or greedy (false) parsing.
    lazy_parse: bool,
}

const PARAMS: [Params; 10] = [
    Params { good: 0, lazy: 0, nice: 0, chain: 0, lazy_parse: false }, // level 0: stored
    Params { good: 4, lazy: 4, nice: 8, chain: 4, lazy_parse: false },
    Params { good: 4, lazy: 5, nice: 16, chain: 8, lazy_parse: false },
    Params { good: 4, lazy: 6, nice: 32, chain: 32, lazy_parse: false },
    Params { good: 4, lazy: 4, nice: 16, chain: 16, lazy_parse: true },
    Params { good: 8, lazy: 16, nice: 32, chain: 32, lazy_parse: true },
    Params { good: 8, lazy: 16, nice: 128, chain: 128, lazy_parse: true },
    Params { good: 8, lazy: 32, nice: 128, chain: 256, lazy_parse: true },
    Params { good: 32, lazy: 128, nice: 258, chain: 1024, lazy_parse: true },
    Params { good: 32, lazy: 258, nice: 258, chain: 4096, lazy_parse: true },
];

/// Length (3..=258) to length-code index (0..=28).
static LEN_CODE: [u8; 259] = make_len_code();
/// Distance-code lookup: `[d - 1]` for `d <= 256`, `[256 + ((d - 1) >> 7)]` above.
static DIST_CODE: [u8; 512] = make_dist_code();

const fn make_len_code() -> [u8; 259] {
    let mut t = [0u8; 259];
    let mut code = 0;
    while code < 29 {
        let base = LENGTH_BASE[code] as usize;
        let n = 1usize << LENGTH_EXTRA[code];
        let mut k = 0;
        while k < n && base + k <= 258 {
            t[base + k] = code as u8;
            k += 1;
        }
        code += 1;
    }
    // 258 must use code 285 (index 28), not 284 + 31; code 28 is written last above.
    t
}

const fn make_dist_code() -> [u8; 512] {
    let mut t = [0u8; 512];
    let mut code = 0;
    while code < 30 {
        let base = DIST_BASE[code] as usize;
        let n = 1usize << DIST_EXTRA[code];
        let mut k = 0;
        while k < n {
            let x = base + k - 1;
            if x < 256 {
                t[x] = code as u8;
            } else {
                t[256 + (x >> 7)] = code as u8;
            }
            k += 1;
        }
        code += 1;
    }
    t
}

#[inline(always)]
fn dist_code(dist: usize) -> usize {
    let x = dist - 1;
    if x < 256 { usize::from(DIST_CODE[x]) } else { usize::from(DIST_CODE[256 + (x >> 7)]) }
}

/// LSB-first bit writer.
///
/// Huffman-coded output goes through [`BitWriter::reserve_bits`], which grows `out` (zero
/// filled) once per block so `put` is a plain indexed store; `finish` trims `out` to the bytes
/// actually written. Raw bytes (stored blocks) are appended with [`BitWriter::bytes`] after
/// [`BitWriter::align`].
struct BitWriter<'a> {
    out: &'a mut Vec<u8>,
    /// Bytes of `out` that hold committed output.
    pos: usize,
    buf: u64,
    nbits: u32,
}

impl<'a> BitWriter<'a> {
    fn new(out: &'a mut Vec<u8>) -> Self {
        let pos = out.len();
        BitWriter { out, pos, buf: 0, nbits: 0 }
    }

    /// Makes room for at least `bits` more bits of `put` output.
    fn reserve_bits(&mut self, bits: u64) {
        let need = self.pos + (bits / 8) as usize + 8;
        if self.out.len() < need {
            self.out.resize(need, 0);
        }
    }

    /// Writes the low `n` bits of `bits` (`n <= 32`, higher bits must be zero). Space must
    /// have been reserved with [`BitWriter::reserve_bits`].
    #[inline(always)]
    fn put(&mut self, bits: u32, n: u32) {
        debug_assert!(n <= 32 && (n == 32 || bits >> n == 0));
        self.buf |= u64::from(bits) << self.nbits;
        self.nbits += n;
        if self.nbits >= 32 {
            self.out[self.pos..self.pos + 4].copy_from_slice(&(self.buf as u32).to_le_bytes());
            self.pos += 4;
            self.buf >>= 32;
            self.nbits -= 32;
        }
    }

    /// Pads with zero bits to a byte boundary and commits the buffered bits.
    fn align(&mut self) {
        self.reserve_bits(64);
        while self.nbits > 0 {
            self.out[self.pos] = self.buf as u8;
            self.pos += 1;
            self.buf >>= 8;
            self.nbits = self.nbits.saturating_sub(8);
        }
        self.buf = 0;
    }

    /// Appends raw bytes; the writer must be byte aligned.
    fn bytes(&mut self, b: &[u8]) {
        debug_assert_eq!(self.nbits, 0);
        self.out.truncate(self.pos);
        self.out.extend_from_slice(b);
        self.pos = self.out.len();
    }

    /// Byte-aligns and trims `out` to the written length.
    fn finish(mut self) {
        self.align();
        self.out.truncate(self.pos);
    }

    /// Bit position within the current byte (0..8).
    fn bit_phase(&self) -> u32 {
        self.nbits % 8
    }
}

/// Symbols of the block being built, plus their frequencies.
struct Block {
    /// Literal: the byte value. Match: `dist << 16 | len`.
    syms: Vec<u32>,
    lit_freq: [u32; 286],
    dist_freq: [u32; 30],
    /// Input offset where this block's data starts.
    start: usize,
}

impl Block {
    fn new() -> Self {
        Block {
            syms: Vec::with_capacity(BLOCK_SYMBOLS + 1),
            lit_freq: [0; 286],
            dist_freq: [0; 30],
            start: 0,
        }
    }

    #[inline(always)]
    fn literal(&mut self, b: u8) {
        self.syms.push(u32::from(b));
        self.lit_freq[usize::from(b)] += 1;
    }

    #[inline(always)]
    fn matched(&mut self, len: usize, dist: usize) {
        debug_assert!((MIN_MATCH..=MAX_MATCH).contains(&len) && (1..=WINDOW_SIZE).contains(&dist));
        self.syms.push(((dist as u32) << 16) | len as u32);
        self.lit_freq[257 + usize::from(LEN_CODE[len])] += 1;
        self.dist_freq[dist_code(dist)] += 1;
    }

    #[inline(always)]
    fn full(&self) -> bool {
        self.syms.len() >= BLOCK_SYMBOLS
    }

    /// Emits the block covering `input[self.start..end]` and resets for the next one.
    fn flush(&mut self, w: &mut BitWriter<'_>, input: &[u8], end: usize, is_final: bool) {
        let raw = &input[self.start..end];
        self.lit_freq[256] += 1; // end of block

        // Dynamic code.
        let mut lit_len = [0u8; 286];
        let mut dist_len = [0u8; 30];
        limited_lengths_min2(&self.lit_freq, 15, &mut lit_len);
        limited_lengths_min2(&self.dist_freq, 15, &mut dist_len);
        let hlit = 257 + lit_len[257..].iter().rposition(|&l| l > 0).map_or(0, |p| p + 1);
        let hdist = 1 + dist_len[1..].iter().rposition(|&l| l > 0).map_or(0, |p| p + 1);
        let mut seq = [0u8; 286 + 30];
        seq[..hlit].copy_from_slice(&lit_len[..hlit]);
        seq[hlit..hlit + hdist].copy_from_slice(&dist_len[..hdist]);
        let mut rle: Vec<(u8, u8)> = Vec::with_capacity(hlit + hdist);
        rle_code_lengths(&seq[..hlit + hdist], &mut rle);
        let mut cl_freq = [0u32; 19];
        for &(s, _) in &rle {
            cl_freq[usize::from(s)] += 1;
        }
        let mut cl_len = [0u8; 19];
        limited_lengths_min2(&cl_freq, 7, &mut cl_len);
        let hclen = 4 + CL_ORDER[4..].iter().rposition(|&s| cl_len[s] > 0).map_or(0, |p| p + 1);

        let extra_bits = |s: u8| match s {
            16 => 2u64,
            17 => 3,
            18 => 7,
            _ => 0,
        };
        let header_bits: u64 = 5
            + 5
            + 4
            + 3 * hclen as u64
            + rle.iter().map(|&(s, _)| u64::from(cl_len[usize::from(s)]) + extra_bits(s)).sum::<u64>();
        let extra_cost: u64 =
            (0..29).map(|c| u64::from(self.lit_freq[257 + c]) * u64::from(LENGTH_EXTRA[c])).sum::<u64>()
                + (0..30).map(|c| u64::from(self.dist_freq[c]) * u64::from(DIST_EXTRA[c])).sum::<u64>();
        let data_cost = |ll: &[u8], dl: &[u8]| -> u64 {
            self.lit_freq.iter().zip(ll).map(|(&f, &l)| u64::from(f) * u64::from(l)).sum::<u64>()
                + self.dist_freq.iter().zip(dl).map(|(&f, &l)| u64::from(f) * u64::from(l)).sum::<u64>()
        };
        let dynamic_bits = 3 + header_bits + data_cost(&lit_len, &dist_len) + extra_cost;
        let fixed_lit = fixed_litlen_lengths();
        let fixed_bits = 3 + data_cost(&fixed_lit[..286], &[5u8; 30]) + extra_cost;
        let stored = stored_bits(w.bit_phase(), raw.len());

        if stored <= dynamic_bits.min(fixed_bits) {
            write_stored(w, raw, is_final);
            self.reset(end);
            return;
        }
        // The cost computation is exact; the margin covers bits still buffered in the writer.
        w.reserve_bits(dynamic_bits.min(fixed_bits) + 128);
        if fixed_bits <= dynamic_bits {
            w.put(u32::from(is_final), 1);
            w.put(1, 2);
            let mut lit_codes = [0u16; 288];
            canonical_codes(&fixed_lit, &mut lit_codes);
            let mut dist_codes = [0u16; 30];
            canonical_codes(&[5u8; 30], &mut dist_codes);
            self.write_symbols(w, &lit_codes[..286], &fixed_lit[..286], &dist_codes, &[5u8; 30]);
        } else {
            w.put(u32::from(is_final), 1);
            w.put(2, 2);
            w.put((hlit - 257) as u32, 5);
            w.put((hdist - 1) as u32, 5);
            w.put((hclen - 4) as u32, 4);
            for &s in &CL_ORDER[..hclen] {
                w.put(u32::from(cl_len[s]), 3);
            }
            let mut cl_codes = [0u16; 19];
            canonical_codes(&cl_len, &mut cl_codes);
            for &(s, extra) in &rle {
                let su = usize::from(s);
                w.put(u32::from(cl_codes[su]), u32::from(cl_len[su]));
                let eb = extra_bits(s) as u32;
                if eb > 0 {
                    w.put(u32::from(extra), eb);
                }
            }
            let mut lit_codes = [0u16; 286];
            canonical_codes(&lit_len, &mut lit_codes);
            let mut dist_codes = [0u16; 30];
            canonical_codes(&dist_len, &mut dist_codes);
            self.write_symbols(w, &lit_codes, &lit_len, &dist_codes, &dist_len);
        }

        self.reset(end);
    }

    fn reset(&mut self, end: usize) {
        self.syms.clear();
        self.lit_freq = [0; 286];
        self.dist_freq = [0; 30];
        self.start = end;
    }

    fn write_symbols(
        &self,
        w: &mut BitWriter<'_>,
        lit_codes: &[u16],
        lit_len: &[u8],
        dist_codes: &[u16],
        dist_len: &[u8],
    ) {
        let lit_codes = &lit_codes[..286];
        let lit_len = &lit_len[..286];
        let dist_codes = &dist_codes[..30];
        let dist_len = &dist_len[..30];
        for &s in &self.syms {
            let dist = (s >> 16) as usize;
            let v = (s & 0xFFFF) as usize;
            if dist == 0 {
                w.put(u32::from(lit_codes[v & 0xFF]), u32::from(lit_len[v & 0xFF]));
            } else {
                let lc = usize::from(LEN_CODE[v.min(258)]);
                let li = 257 + lc;
                let ln = u32::from(lit_len[li]);
                let leb = u32::from(LENGTH_EXTRA[lc]);
                let lextra = (v - usize::from(LENGTH_BASE[lc])) as u32;
                w.put(u32::from(lit_codes[li]) | (lextra << ln), ln + leb);
                let dc = dist_code(dist);
                let dn = u32::from(dist_len[dc]);
                let deb = u32::from(DIST_EXTRA[dc]);
                let dextra = (dist - usize::from(DIST_BASE[dc])) as u32;
                w.put(u32::from(dist_codes[dc]) | (dextra << dn), dn + deb);
            }
        }
        w.put(u32::from(lit_codes[256]), u32::from(lit_len[256]));
    }
}

/// Run-length encodes a code-length sequence with symbols 0-15, 16 (repeat previous 3-6),
/// 17 (3-10 zeros) and 18 (11-138 zeros). Pushes `(symbol, extra_value)` pairs.
fn rle_code_lengths(seq: &[u8], out: &mut Vec<(u8, u8)>) {
    let mut i = 0;
    while i < seq.len() {
        let l = seq[i];
        let mut run = 1;
        while i + run < seq.len() && seq[i + run] == l {
            run += 1;
        }
        i += run;
        if l == 0 {
            let mut r = run;
            while r >= 11 {
                // Leave at least 3 for a following code 17 rather than 1-2 literal zeros.
                let k = if r > 138 && r - 138 < 3 { r - 3 } else { r.min(138) };
                out.push((18, (k - 11) as u8));
                r -= k;
            }
            if r >= 3 {
                out.push((17, (r - 3) as u8));
                r = 0;
            }
            for _ in 0..r {
                out.push((0, 0));
            }
        } else {
            out.push((l, 0));
            let mut r = run - 1;
            while r >= 3 {
                let k = if r > 6 && r < 9 { r - 3 } else { r.min(6) };
                out.push((16, (k - 3) as u8));
                r -= k;
            }
            for _ in 0..r {
                out.push((l, 0));
            }
        }
    }
}

/// Exact size in bits of `len` bytes written as stored blocks starting at bit phase `phase`.
fn stored_bits(phase: u32, len: usize) -> u64 {
    let blocks = len.div_ceil(65_535).max(1) as u64;
    let first_pad = u64::from((8 - (phase + 3) % 8) % 8);
    // First block: 3 header bits + padding; later blocks start byte aligned: 3 + 5 padding.
    3 + first_pad + 32 + (blocks - 1) * (8 + 32) + 8 * len as u64
}

/// Writes `raw` as one or more stored blocks; the last one carries `is_final`.
fn write_stored(w: &mut BitWriter<'_>, raw: &[u8], is_final: bool) {
    let mut chunks = raw.chunks(65_535).peekable();
    if chunks.peek().is_none() {
        w.reserve_bits(64);
        w.put(u32::from(is_final), 1);
        w.put(0, 2);
        w.align();
        w.bytes(&[0, 0, 0xFF, 0xFF]);
        return;
    }
    while let Some(c) = chunks.next() {
        let last = chunks.peek().is_none();
        w.reserve_bits(64);
        w.put(u32::from(is_final && last), 1);
        w.put(0, 2);
        w.align();
        let n = c.len() as u16;
        let [a, b] = n.to_le_bytes();
        let [na, nb] = (!n).to_le_bytes();
        w.bytes(&[a, b, na, nb]);
        w.bytes(c);
    }
}

/// Chain heads and the 3-byte table for one position, as returned by [`MatchFinder::insert`].
#[derive(Clone, Copy)]
struct Cands {
    /// Table value of the inserted position.
    cur: u32,
    /// Most recent earlier position with the same 4-byte hash (head of its chain).
    chain: u32,
    /// Most recent earlier position with the same 3-byte hash.
    three: u32,
}

/// Match finder over the whole in-memory input, laid out like libdeflate's: hash chains keyed
/// on 4 bytes (short chains even on noisy data, where 3-byte keys collide constantly) plus a
/// single-entry table keyed on 3 bytes that supplies length-3 matches.
struct MatchFinder {
    /// Most recent position per 4-byte hash bucket (fixed size, so masked indices need no
    /// bounds check).
    head: Box<[u32; 1 << HASH_BITS]>,
    /// Previous position with the same 4-byte hash, indexed by position modulo the window.
    prev: Box<[u32; WINDOW_SIZE]>,
    /// Most recent position per 3-byte hash bucket.
    head3: Box<[u32; 1 << HASH3_BITS]>,
    segment_base: usize,
    segment_size: usize,
}

impl MatchFinder {
    fn new(segment_size: usize) -> Self {
        debug_assert!((WINDOW_SIZE..=DEFAULT_SEGMENT).contains(&segment_size));
        MatchFinder {
            head: vec![0u32; 1 << HASH_BITS].into_boxed_slice().try_into().unwrap_or_else(|_| unreachable!()),
            prev: vec![0u32; WINDOW_SIZE].into_boxed_slice().try_into().unwrap_or_else(|_| unreachable!()),
            head3: vec![0u32; 1 << HASH3_BITS]
                .into_boxed_slice()
                .try_into()
                .unwrap_or_else(|_| unreachable!()),
            segment_base: 0,
            segment_size,
        }
    }

    /// Inserts position `i` (requires `i + 3 <= input.len()`) into the 3-byte table and, when
    /// four bytes are available, into the 4-byte chains.
    ///
    /// Chain integrity: `prev[v & WINDOW_MASK]` belongs to position `v` until position
    /// `v + 32768` is inserted. Positions are inserted in increasing order and searches only
    /// follow candidates within `MAX_DIST < 32768` of the newest inserted position, so every link
    /// followed is the candidate's own.
    #[inline(always)]
    fn insert(&mut self, input: &[u8], i: usize) -> Cands {
        if i - self.segment_base >= self.segment_size {
            self.head.fill(0);
            self.prev.fill(0);
            self.head3.fill(0);
            self.segment_base = i;
        }
        let cur = (i - self.segment_base) as u32 + POS_OFFSET;
        let b = &input[i..i + 3];
        let v3 = u32::from(b[0]) | (u32::from(b[1]) << 8) | (u32::from(b[2]) << 16);
        let h3 = (v3.wrapping_mul(0x9E37_79B1) >> (32 - HASH3_BITS)) as usize;
        let three = self.head3[h3];
        self.head3[h3] = cur;
        let chain = match input.get(i + 3) {
            Some(&b3) => {
                let v4 = v3 | (u32::from(b3) << 24);
                let h = (v4.wrapping_mul(0x1E35_A7BD) >> (32 - HASH_BITS)) as usize;
                let c = self.head[h];
                self.prev[(cur & WINDOW_MASK) as usize] = c;
                self.head[h] = cur;
                c
            }
            None => 0,
        };
        Cands { cur, chain, three }
    }

    /// Longest match for position `pos` with candidates `c`, considering only matches longer
    /// than `prev_len`. Returns `(len, dist)`, with `len == 0` if nothing longer was found.
    #[inline(always)]
    fn longest_match(
        &self,
        input: &[u8],
        pos: usize,
        c: Cands,
        prev_len: usize,
        p: &Params,
    ) -> (usize, usize) {
        let max_len = (input.len() - pos).min(MAX_MATCH);
        let mut best_len = prev_len.max(MIN_MATCH - 1);
        if best_len >= max_len {
            return (0, 0);
        }
        let mut best_dist = 0usize;
        let nice = p.nice.min(max_len);
        let target = &input[pos..pos + max_len];
        // Length-3 matches come from the 3-byte table, and only when close enough to pay off.
        if best_len < MIN_MATCH {
            let d = c.cur.wrapping_sub(c.three);
            if d != 0 && d as usize <= TOO_FAR {
                let src = &input[pos - d as usize..][..max_len];
                if src[..3] == target[..3] {
                    best_len = common_prefix(src, target);
                    best_dist = d as usize;
                    if best_len >= nice {
                        return (best_len, best_dist);
                    }
                }
            }
        }
        let mut chain = if prev_len >= p.good { p.chain >> 2 } else { p.chain };
        let mut cand = c.chain;
        // A candidate can only beat `best_len` if it matches the two bytes ending at
        // `best_len` (zlib's scan_end test) and the first two bytes.
        let pair = |s: &[u8], i: usize| u16::from_le_bytes([s[i], s[i + 1]]);
        let start = pair(target, 0);
        let mut scan_end = pair(target, best_len - 1);
        loop {
            let dist = c.cur.wrapping_sub(cand);
            if dist > MAX_DIST || dist == 0 {
                break;
            }
            // `cpos + max_len <= pos + max_len <= input.len()`.
            let src = &input[pos - dist as usize..][..max_len];
            if pair(src, best_len - 1) == scan_end && pair(src, 0) == start {
                let len = common_prefix(src, target);
                if len > best_len {
                    best_len = len;
                    best_dist = dist as usize;
                    if len >= nice {
                        break;
                    }
                    scan_end = pair(target, best_len - 1);
                }
            }
            chain -= 1;
            if chain == 0 {
                break;
            }
            cand = self.prev[(cand & WINDOW_MASK) as usize];
        }
        if best_dist == 0 { (0, 0) } else { (best_len, best_dist) }
    }
}

/// Length of the common prefix of two equally long slices.
#[inline(always)]
fn common_prefix(a: &[u8], b: &[u8]) -> usize {
    debug_assert_eq!(a.len(), b.len());
    let n = a.len().min(b.len());
    let mut i = 0;
    while i + 8 <= n {
        let x = u64::from_le_bytes(a[i..i + 8].try_into().unwrap_or([0; 8]))
            ^ u64::from_le_bytes(b[i..i + 8].try_into().unwrap_or([0; 8]));
        if x != 0 {
            return i + (x.trailing_zeros() / 8) as usize;
        }
        i += 8;
    }
    while i < n && a[i] == b[i] {
        i += 1;
    }
    i
}

/// Match-finding strategy (the same choices, with the same meaning, as zlib's strategies).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Strategy {
    /// LZ77 with hash chains, tuned by the level.
    #[default]
    Default,
    /// Run-length matches only (distance 1). Linear time with no hash tables; on filtered PNG
    /// scanlines it is fast and often compresses better than low LZ77 levels.
    Rle,
    /// Literals only: Huffman coding without string matching.
    HuffmanOnly,
}

pub(crate) fn compress_into(input: &[u8], level: u8, strategy: Strategy, out: &mut Vec<u8>) {
    compress_impl(input, level, strategy, out, DEFAULT_SEGMENT);
}

/// Test hook: compress with a small hash-table segment to exercise the reset path.
#[cfg(test)]
pub(crate) fn compress_with_segment(input: &[u8], level: u8, segment: usize) -> Vec<u8> {
    let mut out = Vec::new();
    compress_impl(input, level, Strategy::Default, &mut out, segment);
    out
}

fn compress_impl(input: &[u8], level: u8, strategy: Strategy, out: &mut Vec<u8>, segment: usize) {
    let level = level.min(MAX_LEVEL);
    let mut w = BitWriter::new(out);
    if level == 0 {
        write_stored(&mut w, input, true);
        w.finish();
        return;
    }
    let mut block = Block::new();
    match strategy {
        Strategy::Default => {
            let p = PARAMS[usize::from(level)];
            let mut mf = MatchFinder::new(segment);
            if p.lazy_parse {
                parse_lazy(input, &p, &mut mf, &mut block, &mut w);
            } else {
                parse_greedy(input, &p, &mut mf, &mut block, &mut w);
            }
        }
        Strategy::Rle => parse_rle(input, &mut block, &mut w),
        Strategy::HuffmanOnly => {
            for (i, &b) in input.iter().enumerate() {
                block.literal(b);
                if block.full() {
                    block.flush(&mut w, input, i + 1, false);
                }
            }
        }
    }
    block.flush(&mut w, input, input.len(), true);
    w.finish();
}

/// Run-length parse: a byte equal to its predecessor starts a distance-1 match when at least
/// `MIN_MATCH` such bytes follow.
fn parse_rle(input: &[u8], block: &mut Block, w: &mut BitWriter<'_>) {
    let n = input.len();
    let mut i = 0;
    while i < n {
        if i > 0 && i + MIN_MATCH <= n {
            let prev = input[i - 1];
            let max = (n - i).min(MAX_MATCH);
            let run = run_length(&input[i..i + max], prev);
            if run >= MIN_MATCH {
                block.matched(run, 1);
                i += run;
                if block.full() {
                    block.flush(w, input, i, false);
                }
                continue;
            }
        }
        block.literal(input[i]);
        i += 1;
        if block.full() {
            block.flush(w, input, i, false);
        }
    }
}

/// Number of leading bytes of `s` equal to `b`.
#[inline(always)]
fn run_length(s: &[u8], b: u8) -> usize {
    let pat = u64::from(b) * 0x0101_0101_0101_0101;
    let mut i = 0;
    while i + 8 <= s.len() {
        let x = u64::from_le_bytes(s[i..i + 8].try_into().unwrap_or([0; 8])) ^ pat;
        if x != 0 {
            return i + (x.trailing_zeros() / 8) as usize;
        }
        i += 8;
    }
    while i < s.len() && s[i] == b {
        i += 1;
    }
    i
}

fn parse_greedy(input: &[u8], p: &Params, mf: &mut MatchFinder, block: &mut Block, w: &mut BitWriter<'_>) {
    let n = input.len();
    let mut i = 0;
    while i < n {
        if i + MIN_MATCH <= n {
            let c = mf.insert(input, i);
            let (len, dist) = mf.longest_match(input, i, c, 0, p);
            if len >= MIN_MATCH && !(len == MIN_MATCH && dist > TOO_FAR) {
                block.matched(len, dist);
                let end = i + len;
                if len <= p.lazy {
                    for j in i + 1..end.min(n.saturating_sub(MIN_MATCH - 1)) {
                        mf.insert(input, j);
                    }
                }
                i = end;
                if block.full() {
                    block.flush(w, input, i, false);
                }
                continue;
            }
        }
        block.literal(input[i]);
        i += 1;
        if block.full() {
            block.flush(w, input, i, false);
        }
    }
}

fn parse_lazy(input: &[u8], p: &Params, mf: &mut MatchFinder, block: &mut Block, w: &mut BitWriter<'_>) {
    let n = input.len();
    let insert_limit = n.saturating_sub(MIN_MATCH - 1); // positions < this can be hashed
    let mut i = 0;
    // Match found at position i - 1 whose emission is deferred: (len, dist).
    let mut pending: Option<(usize, usize)> = None;
    while i < n {
        let mut cur_match = (0usize, 0usize);
        if i < insert_limit {
            let c = mf.insert(input, i);
            let prev_len = pending.map_or(0, |m| m.0);
            if prev_len < p.lazy {
                cur_match = mf.longest_match(input, i, c, prev_len, p);
                if cur_match.0 == MIN_MATCH && cur_match.1 > TOO_FAR {
                    cur_match = (0, 0);
                }
            }
        }
        if let Some((plen, pdist)) = pending {
            if cur_match.0 <= plen {
                // The deferred match wins: emit it and skip over it.
                block.matched(plen, pdist);
                let end = i - 1 + plen;
                for j in i + 1..end.min(insert_limit) {
                    mf.insert(input, j);
                }
                i = end;
                pending = None;
                if block.full() {
                    block.flush(w, input, i, false);
                }
                continue;
            }
            // A longer match starts here: the byte before becomes a literal.
            block.literal(input[i - 1]);
            if block.full() {
                block.flush(w, input, i, false);
            }
        }
        if cur_match.0 >= MIN_MATCH {
            pending = Some(cur_match);
        } else {
            pending = None;
            block.literal(input[i]);
            if block.full() {
                block.flush(w, input, i + 1, false);
            }
        }
        i += 1;
    }
    debug_assert!(pending.is_none());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn len_and_dist_code_tables() {
        for (len, &code) in LEN_CODE.iter().enumerate().skip(3) {
            let c = usize::from(code);
            let base = usize::from(LENGTH_BASE[c]);
            assert!(len >= base && len - base < (1 << LENGTH_EXTRA[c]), "len {len}");
            if len == 258 {
                assert_eq!(c, 28);
            }
        }
        for dist in 1..=32768usize {
            let c = dist_code(dist);
            let base = usize::from(DIST_BASE[c]);
            assert!(dist >= base && dist - base < (1 << DIST_EXTRA[c]), "dist {dist}");
        }
    }

    #[test]
    fn rle_round_trip() {
        let mut s = 5u64;
        for _ in 0..500 {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1);
            let n = 1 + (s >> 40) as usize % 316;
            let mut seq = Vec::with_capacity(n);
            while seq.len() < n {
                s = s.wrapping_mul(6364136223846793005).wrapping_add(1);
                let v = if (s >> 60) < 6 { 0 } else { ((s >> 50) % 16) as u8 };
                let run = 1 + ((s >> 20) % 200) as usize;
                for _ in 0..run.min(n - seq.len()) {
                    seq.push(v);
                }
            }
            let mut rle = Vec::new();
            rle_code_lengths(&seq, &mut rle);
            let mut dec: Vec<u8> = Vec::new();
            for &(sym, extra) in &rle {
                match sym {
                    0..=15 => dec.push(sym),
                    16 => {
                        assert!(extra <= 3);
                        let l = *dec.last().unwrap();
                        dec.extend(std::iter::repeat_n(l, 3 + usize::from(extra)));
                    }
                    17 => {
                        assert!(extra <= 7);
                        dec.extend(std::iter::repeat_n(0, 3 + usize::from(extra)));
                    }
                    18 => {
                        assert!(extra <= 127);
                        dec.extend(std::iter::repeat_n(0, 11 + usize::from(extra)));
                    }
                    _ => unreachable!(),
                }
            }
            assert_eq!(dec, seq);
        }
    }

    #[test]
    fn stored_bits_formula() {
        for phase in 0..8 {
            for len in [0usize, 1, 65_534, 65_535, 65_536, 200_000] {
                let mut out = vec![];
                let mut w = BitWriter::new(&mut out);
                w.reserve_bits(64);
                w.put(0, phase);
                let raw = vec![7u8; len];
                write_stored(&mut w, &raw, true);
                w.finish();
                // `phase` leading bits were written before the stored data.
                let expected_bytes = (u64::from(phase) + stored_bits(phase, len)).div_ceil(8);
                assert_eq!(out.len() as u64, expected_bytes, "phase {phase} len {len}");
            }
        }
    }
}
