//! Adler-32 (RFC 1950 section 8.2), the checksum in the zlib trailer.
//!
//! The sums are reduced modulo 65521 only every 5552 bytes (the largest count for which
//! the 32-bit accumulators cannot overflow, as in zlib), and bytes are processed in blocks of
//! 16 using the closed form `b += 16 * a + sum((16 - i) * x[i])`, which lets the compiler
//! vectorise the inner loop. Tests check it against the byte-at-a-time definition.

const MOD: u32 = 65_521;
/// Largest `n` with `255 * n * (n + 1) / 2 + (n + 1) * (MOD - 1) <= u32::MAX`. A multiple of 16.
const NMAX: usize = 5552;

/// Incremental Adler-32 hasher.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Adler32 {
    a: u32,
    b: u32,
}

impl Default for Adler32 {
    fn default() -> Self {
        Self::new()
    }
}

impl Adler32 {
    /// A hasher that has seen no data (value 1).
    pub const fn new() -> Self {
        Adler32 { a: 1, b: 0 }
    }

    /// Continues from a previously returned value.
    pub const fn from_value(value: u32) -> Self {
        Adler32 { a: value & 0xFFFF, b: value >> 16 }
    }

    /// Feeds `data` into the checksum.
    pub fn update(&mut self, data: &[u8]) {
        let (mut a, mut b) = (self.a, self.b);
        for chunk in data.chunks(NMAX) {
            let mut blocks = chunk.chunks_exact(16);
            for blk in &mut blocks {
                b += a * 16;
                let mut sa = 0u32;
                let mut sb = 0u32;
                for (i, &x) in blk.iter().enumerate() {
                    sa += u32::from(x);
                    sb += (16 - i as u32) * u32::from(x);
                }
                a += sa;
                b += sb;
            }
            for &x in blocks.remainder() {
                a += u32::from(x);
                b += a;
            }
            a %= MOD;
            b %= MOD;
        }
        self.a = a;
        self.b = b;
    }

    /// Adler-32 of all data fed so far.
    pub const fn value(&self) -> u32 {
        (self.b << 16) | self.a
    }
}

/// Adler-32 of `data`. `adler32(b"Wikipedia") == 0x11E60398`.
pub fn adler32(data: &[u8]) -> u32 {
    let mut h = Adler32::new();
    h.update(data);
    h.value()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn adler32_naive(data: &[u8]) -> u32 {
        let (mut a, mut b) = (1u64, 0u64);
        for &x in data {
            a = (a + u64::from(x)) % u64::from(MOD);
            b = (b + a) % u64::from(MOD);
        }
        ((b << 16) | a) as u32
    }

    #[test]
    fn known_vectors() {
        assert_eq!(adler32(b""), 1);
        assert_eq!(adler32(b"a"), 0x0062_0062);
        assert_eq!(adler32(b"abc"), 0x024D_0127);
        assert_eq!(adler32(b"Wikipedia"), 0x11E6_0398);
    }

    #[test]
    fn worst_case_bytes_do_not_overflow() {
        // All 0xFF maximises both sums; cross several NMAX boundaries and odd remainders.
        for len in [NMAX - 1, NMAX, NMAX + 1, 3 * NMAX + 15, 100_000] {
            let data = vec![0xFFu8; len];
            assert_eq!(adler32(&data), adler32_naive(&data), "len {len}");
        }
    }

    #[test]
    fn matches_naive_and_incremental() {
        let mut s = 12345u64;
        let data: Vec<u8> = (0..20_000)
            .map(|_| {
                s ^= s << 13;
                s ^= s >> 7;
                s ^= s << 17;
                s as u8
            })
            .collect();
        for len in [0, 1, 15, 16, 17, 5551, 5552, 5553, 20_000] {
            assert_eq!(adler32(&data[..len]), adler32_naive(&data[..len]));
        }
        let whole = adler32(&data);
        for split in [1, 16, 999, 5552, 19_999] {
            let mut h = Adler32::new();
            h.update(&data[..split]);
            h.update(&data[split..]);
            assert_eq!(h.value(), whole);
            let mut g = Adler32::from_value(adler32(&data[..split]));
            g.update(&data[split..]);
            assert_eq!(g.value(), whole);
        }
    }
}
