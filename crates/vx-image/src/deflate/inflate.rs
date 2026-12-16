//! DEFLATE decompressor with full validation. See [`crate::deflate`] for the accepted language.

use super::{CL_ORDER, DIST_BASE, DIST_EXTRA, LENGTH_BASE, LENGTH_EXTRA, fixed_litlen_lengths};
use crate::Error;

/// Primary table index width for the literal/length code.
const LIT_PRIMARY: u32 = 10;
/// Primary table index width for the distance code.
const DIST_PRIMARY: u32 = 8;
/// Primary table index width for the code-length code (its codes are at most 7 bits).
const CL_PRIMARY: u32 = 7;
/// Worst-case DEFLATE expansion is below 1032:1 (258 bytes from one 2-bit-ish symbol pair).
const MAX_EXPANSION: usize = 1032;

/// LSB-first bit reader. Invariant: bits of `buf` at positions `>= n` are zero, and `n` counts
/// only bits actually present in the input.
struct Bits<'a> {
    data: &'a [u8],
    pos: usize,
    buf: u64,
    n: u32,
}

impl<'a> Bits<'a> {
    fn new(data: &'a [u8]) -> Self {
        Bits { data, pos: 0, buf: 0, n: 0 }
    }

    /// Tops the buffer up to at least 56 bits (at most 63), or to all remaining input.
    #[inline(always)]
    fn refill(&mut self) {
        if let Some(chunk) = self.data.get(self.pos..self.pos + 8) {
            let w = u64::from_le_bytes(chunk.try_into().unwrap_or([0; 8]));
            let take = (63 - self.n) / 8;
            self.buf |= w << self.n;
            self.n += take * 8;
            self.buf &= (1u64 << self.n) - 1;
            self.pos += take as usize;
        } else {
            // `n <= 55` keeps `n <= 63`, so `1 << n` and `63 - n` stay in range.
            while self.n <= 55 && self.pos < self.data.len() {
                self.buf |= u64::from(self.data[self.pos]) << self.n;
                self.pos += 1;
                self.n += 8;
            }
        }
    }

    /// Reads `k <= 32` bits.
    #[inline(always)]
    fn take(&mut self, k: u32, what: &'static str) -> Result<u32, Error> {
        if self.n < k {
            self.refill();
            if self.n < k {
                return Err(Error::UnexpectedEof(what));
            }
        }
        let v = (self.buf & ((1u64 << k) - 1)) as u32;
        self.buf >>= k;
        self.n -= k;
        Ok(v)
    }

    /// Discards bits up to the next byte boundary.
    fn align(&mut self) {
        let r = self.n % 8;
        self.buf >>= r;
        self.n -= r;
    }

    /// Bytes of input consumed so far (a partially consumed byte counts as consumed).
    fn consumed(&self) -> usize {
        self.pos - (self.n / 8) as usize
    }
}

/// Which alphabet a table decodes; determines which incomplete codes are accepted.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    CodeLength,
    LitLen,
    Dist,
}

/// Two-level decoding table. Entry layout (u32):
/// - leaf: `symbol << 16 | code_length` (code_length 1..=15);
/// - pointer: `offset << 16 | 0x8000 | sub_bits`;
/// - invalid (code not assigned): 0.
struct Table {
    entries: Vec<u32>,
    primary: u32,
}

impl Table {
    fn new(primary: u32) -> Self {
        Table { entries: Vec::new(), primary }
    }

    /// Builds the table from code lengths, applying zlib's completeness rules.
    fn build(&mut self, lengths: &[u8], kind: Kind) -> Result<(), Error> {
        let mut count = [0u16; 16];
        for &l in lengths {
            count[usize::from(l)] += 1;
        }
        count[0] = 0;
        let max_len = (1..16).rev().find(|&l| count[l] != 0).unwrap_or(0);
        let pb = self.primary;
        self.entries.clear();
        self.entries.resize(1 << pb, 0);
        if max_len == 0 {
            return match kind {
                // zlib decodes such a code-length code as all zeros and then fails on the
                // missing end-of-block code, so rejecting here is equivalent.
                Kind::CodeLength => Err(Error::Deflate("code-length code has no codes")),
                // No codes: every lookup fails (a distance-free block is valid).
                _ => Ok(()),
            };
        }
        let mut left: i32 = 1;
        for &c in &count[1..] {
            left = (left << 1) - i32::from(c);
            if left < 0 {
                return Err(Error::Deflate(match kind {
                    Kind::CodeLength => "over-subscribed code-length code",
                    Kind::LitLen => "over-subscribed literal/length code",
                    Kind::Dist => "over-subscribed distance code",
                }));
            }
        }
        if left > 0 && (kind == Kind::CodeLength || max_len != 1) {
            return Err(Error::Deflate(match kind {
                Kind::CodeLength => "incomplete code-length code",
                Kind::LitLen => "incomplete literal/length code",
                Kind::Dist => "incomplete distance code",
            }));
        }

        let mut next = [0u16; 16];
        let mut code = 0u16;
        for bits in 1..16 {
            code = (code + count[bits - 1]) << 1;
            next[bits] = code;
        }
        let pmask = (1u32 << pb) - 1;
        // Pass 1: short codes go straight into the primary table; note the deepest long code
        // under each primary prefix.
        let mut long: Vec<(u16, u32, u32)> = Vec::new(); // (symbol, length, reversed code)
        let mut sub_depth = vec![0u8; if max_len as u32 > pb { 1 << pb } else { 0 }];
        for (sym, &l) in lengths.iter().enumerate() {
            if l == 0 {
                continue;
            }
            let len = u32::from(l);
            let c = next[usize::from(l)];
            next[usize::from(l)] += 1;
            let rev = u32::from(c.reverse_bits() >> (16 - len));
            if len <= pb {
                let e = ((sym as u32) << 16) | len;
                let mut j = rev as usize;
                while j < (1 << pb) {
                    self.entries[j] = e;
                    j += 1 << len;
                }
            } else {
                let prefix = (rev & pmask) as usize;
                sub_depth[prefix] = sub_depth[prefix].max((len - pb) as u8);
                long.push((sym as u16, len, rev));
            }
        }
        // Pass 2: allocate sub-tables in prefix order and fill them.
        for (prefix, &d) in sub_depth.iter().enumerate() {
            if d > 0 {
                let off = self.entries.len() as u32;
                self.entries.resize(self.entries.len() + (1 << d), 0);
                self.entries[prefix] = (off << 16) | 0x8000 | u32::from(d);
            }
        }
        for &(sym, len, rev) in &long {
            let ptr = self.entries[(rev & pmask) as usize];
            let off = (ptr >> 16) as usize;
            let d = ptr & 0x1F;
            let e = (u32::from(sym) << 16) | len;
            let mut j = (rev >> pb) as usize;
            while j < (1 << d) {
                self.entries[off + j] = e;
                j += 1 << (len - pb);
            }
        }
        Ok(())
    }

    /// Decodes one symbol. The caller must have refilled `bits` (so that `bits.n >= 56` unless
    /// the input is exhausted).
    #[inline(always)]
    fn decode(&self, bits: &mut Bits<'_>, what: &'static str) -> Result<u32, Error> {
        let pb = self.primary;
        let mut e = self.entries[(bits.buf & ((1u64 << pb) - 1)) as usize];
        if e & 0x8000 != 0 {
            let d = e & 0x1F;
            let idx = ((bits.buf >> pb) & ((1u64 << d) - 1)) as usize;
            e = self.entries.get((e >> 16) as usize + idx).copied().unwrap_or(0);
        }
        let len = e & 0x1F;
        if len == 0 {
            // Either an unassigned code or zero padding past the end of the input.
            return Err(if bits.n < 15 && bits.pos >= bits.data.len() {
                Error::UnexpectedEof(what)
            } else {
                Error::Deflate(what)
            });
        }
        if len > bits.n {
            return Err(Error::UnexpectedEof(what));
        }
        bits.buf >>= len;
        bits.n -= len;
        Ok(e >> 16)
    }
}

/// Decompresses one DEFLATE stream from `input`, appending to `out`. Returns bytes consumed.
pub(crate) fn inflate(
    input: &[u8],
    out: &mut Vec<u8>,
    max_output: usize,
    size_hint: usize,
) -> Result<usize, Error> {
    let start = out.len();
    let reserve = size_hint.min(max_output).min(input.len().saturating_mul(MAX_EXPANSION).saturating_add(64));
    // `reserve_exact`, not `reserve`: amortised growth could allocate past the limit.
    out.reserve_exact(reserve);
    let limit = start.saturating_add(max_output);
    let mut bits = Bits::new(input);
    let mut lit = Table::new(LIT_PRIMARY);
    let mut dist = Table::new(DIST_PRIMARY);
    let mut cl = Table::new(CL_PRIMARY);
    let mut fixed_built = false;
    loop {
        let header = bits.take(3, "block header")?;
        let is_final = header & 1 != 0;
        match header >> 1 {
            0 => stored_block(&mut bits, out, limit)?,
            1 => {
                if !fixed_built {
                    lit.build(&fixed_litlen_lengths(), Kind::LitLen)?;
                    dist.build(&[5u8; 32], Kind::Dist)?;
                    fixed_built = true;
                }
                huffman_block(&mut bits, out, start, limit, &lit, &dist)?;
            }
            2 => {
                fixed_built = false;
                read_dynamic_tables(&mut bits, &mut cl, &mut lit, &mut dist)?;
                huffman_block(&mut bits, out, start, limit, &lit, &dist)?;
            }
            _ => return Err(Error::Deflate("invalid block type 3")),
        }
        if is_final {
            break;
        }
    }
    bits.align();
    Ok(bits.consumed())
}

/// Makes room for `additional` more output bytes. Growth is geometric like `Vec`'s, but the
/// capacity is never raised above `limit` (the caller has checked
/// `out.len() + additional <= limit`), so a hostile stream cannot make the output buffer
/// allocate more than the caller's limit.
#[inline(always)]
fn reserve_capped(out: &mut Vec<u8>, additional: usize, limit: usize) {
    if out.capacity() - out.len() < additional {
        let target = out.capacity().saturating_mul(2).max(out.len() + additional).max(256).min(limit);
        out.reserve_exact(target - out.len());
    }
}

fn stored_block(bits: &mut Bits<'_>, out: &mut Vec<u8>, limit: usize) -> Result<(), Error> {
    bits.align();
    let len = bits.take(16, "stored block length")?;
    let nlen = bits.take(16, "stored block length")?;
    if len != !nlen & 0xFFFF {
        return Err(Error::Deflate("stored block length does not match its complement"));
    }
    let mut len = len as usize;
    if out.len().saturating_add(len) > limit {
        return Err(Error::LimitExceeded("decompressed size exceeds the output limit"));
    }
    reserve_capped(out, len, limit);
    // Drain whole bytes still in the bit buffer, then copy straight from the input.
    while len > 0 && bits.n >= 8 {
        out.push(bits.buf as u8);
        bits.buf >>= 8;
        bits.n -= 8;
        len -= 1;
    }
    if len > 0 {
        debug_assert_eq!(bits.n, 0);
        let src = bits.data.get(bits.pos..bits.pos + len).ok_or(Error::UnexpectedEof("stored block data"))?;
        out.extend_from_slice(src);
        bits.pos += len;
    }
    Ok(())
}

fn read_dynamic_tables(
    bits: &mut Bits<'_>,
    cl: &mut Table,
    lit: &mut Table,
    dist: &mut Table,
) -> Result<(), Error> {
    let hlit = bits.take(5, "dynamic block header")? as usize + 257;
    let hdist = bits.take(5, "dynamic block header")? as usize + 1;
    let hclen = bits.take(4, "dynamic block header")? as usize + 4;
    if hlit > 286 || hdist > 30 {
        return Err(Error::Deflate("too many length or distance symbols"));
    }
    let mut cl_lens = [0u8; 19];
    for &s in &CL_ORDER[..hclen] {
        cl_lens[s] = bits.take(3, "code-length code lengths")? as u8;
    }
    cl.build(&cl_lens, Kind::CodeLength)?;
    let total = hlit + hdist;
    let mut lens = [0u8; 286 + 30];
    let mut i = 0;
    while i < total {
        bits.refill();
        let sym = cl.decode(bits, "code lengths")?;
        let (value, repeat) = match sym {
            0..=15 => (sym as u8, 1),
            16 => {
                if i == 0 {
                    return Err(Error::Deflate("repeat code with no previous length"));
                }
                (lens[i - 1], 3 + bits.take(2, "code lengths")? as usize)
            }
            17 => (0, 3 + bits.take(3, "code lengths")? as usize),
            _ => (0, 11 + bits.take(7, "code lengths")? as usize),
        };
        if i + repeat > total {
            return Err(Error::Deflate("code-length repeat overflows the code lengths"));
        }
        lens[i..i + repeat].fill(value);
        i += repeat;
    }
    if lens[256] == 0 {
        return Err(Error::Deflate("missing end-of-block code"));
    }
    lit.build(&lens[..hlit], Kind::LitLen)?;
    dist.build(&lens[hlit..total], Kind::Dist)?;
    Ok(())
}

fn huffman_block(
    bits: &mut Bits<'_>,
    out: &mut Vec<u8>,
    start: usize,
    limit: usize,
    lit: &Table,
    dist: &Table,
) -> Result<(), Error> {
    loop {
        bits.refill();
        let sym = lit.decode(bits, "invalid literal/length code")? as usize;
        if sym < 256 {
            if out.len() >= limit {
                return Err(Error::LimitExceeded("decompressed size exceeds the output limit"));
            }
            if out.len() == out.capacity() {
                reserve_capped(out, 1, limit);
            }
            out.push(sym as u8);
            continue;
        }
        if sym == 256 {
            return Ok(());
        }
        let lc = sym - 257;
        if lc >= 29 {
            return Err(Error::Deflate("invalid literal/length code"));
        }
        let len = usize::from(LENGTH_BASE[lc])
            + bits.take(u32::from(LENGTH_EXTRA[lc]), "length extra bits")? as usize;
        let dsym = dist.decode(bits, "invalid distance code")? as usize;
        if dsym >= 30 {
            return Err(Error::Deflate("invalid distance code"));
        }
        let d = usize::from(DIST_BASE[dsym])
            + bits.take(u32::from(DIST_EXTRA[dsym]), "distance extra bits")? as usize;
        if d > out.len() - start {
            return Err(Error::Deflate("distance too far back"));
        }
        if out.len() + len > limit {
            return Err(Error::LimitExceeded("decompressed size exceeds the output limit"));
        }
        reserve_capped(out, len, limit);
        let from = out.len() - d;
        if d >= len {
            out.extend_from_within(from..from + len);
        } else if d == 1 {
            let b = out[from];
            out.resize(out.len() + len, b);
        } else {
            // Overlapping copy: the source region is periodic with period `d`, so copying from
            // `from` in growing chunks reproduces byte-by-byte LZ77 semantics.
            let mut remaining = len;
            while remaining > 0 {
                let k = (out.len() - from).min(remaining);
                out.extend_from_within(from..from + k);
                remaining -= k;
            }
        }
    }
}
