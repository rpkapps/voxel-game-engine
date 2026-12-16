//! CRC-32 as used by PNG, zlib's `crc32()`, gzip and Ethernet (ISO-HDLC): reflected polynomial
//! `0xEDB88320`, initial value and final XOR `0xFFFFFFFF`.
//!
//! The implementation is table driven with slicing-by-8 (eight 256-entry tables, built at
//! compile time), processing 8 bytes per step. A bitwise reference implementation is used by
//! the tests to check it.

const POLY: u32 = 0xEDB8_8320;

/// `TABLES[0]` is the classic byte table; `TABLES[k][b]` is the CRC of byte `b` followed by `k`
/// zero bytes, which is what slicing-by-8 needs.
static TABLES: [[u32; 256]; 8] = make_tables();

const fn make_tables() -> [[u32; 256]; 8] {
    let mut t = [[0u32; 256]; 8];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 != 0 { POLY ^ (c >> 1) } else { c >> 1 };
            k += 1;
        }
        t[0][i] = c;
        i += 1;
    }
    let mut s = 1;
    while s < 8 {
        let mut i = 0;
        while i < 256 {
            let prev = t[s - 1][i];
            t[s][i] = (prev >> 8) ^ t[0][(prev & 0xFF) as usize];
            i += 1;
        }
        s += 1;
    }
    t
}

/// Incremental CRC-32 hasher.
///
/// `Crc32::new()` followed by any split of the data into `update` calls gives the same result
/// as [`crc32`] on the concatenation.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Crc32 {
    /// CRC of the data seen so far (in final, post-XOR form).
    value: u32,
}

impl Crc32 {
    /// A hasher that has seen no data (CRC value 0).
    pub const fn new() -> Self {
        Crc32 { value: 0 }
    }

    /// Continues a CRC from a previously returned value.
    pub const fn from_value(value: u32) -> Self {
        Crc32 { value }
    }

    /// Feeds `data` into the CRC.
    pub fn update(&mut self, data: &[u8]) {
        self.value = !update_raw(!self.value, data);
    }

    /// CRC-32 of all data fed so far.
    pub const fn value(&self) -> u32 {
        self.value
    }
}

/// CRC-32 of `data`. `crc32(b"123456789") == 0xCBF43926`.
pub fn crc32(data: &[u8]) -> u32 {
    let mut c = Crc32::new();
    c.update(data);
    c.value()
}

/// Slicing-by-8 update on the raw (pre-inverted) register.
fn update_raw(mut crc: u32, data: &[u8]) -> u32 {
    let t = &TABLES;
    let mut chunks = data.chunks_exact(8);
    for c in &mut chunks {
        let lo = u32::from_le_bytes([c[0], c[1], c[2], c[3]]) ^ crc;
        let hi = u32::from_le_bytes([c[4], c[5], c[6], c[7]]);
        crc = t[7][(lo & 0xFF) as usize]
            ^ t[6][((lo >> 8) & 0xFF) as usize]
            ^ t[5][((lo >> 16) & 0xFF) as usize]
            ^ t[4][(lo >> 24) as usize]
            ^ t[3][(hi & 0xFF) as usize]
            ^ t[2][((hi >> 8) & 0xFF) as usize]
            ^ t[1][((hi >> 16) & 0xFF) as usize]
            ^ t[0][(hi >> 24) as usize];
    }
    for &b in chunks.remainder() {
        crc = t[0][((crc ^ u32::from(b)) & 0xFF) as usize] ^ (crc >> 8);
    }
    crc
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bit-at-a-time reference straight from the definition.
    fn crc32_bitwise(data: &[u8]) -> u32 {
        let mut crc = 0xFFFF_FFFFu32;
        for &b in data {
            crc ^= u32::from(b);
            for _ in 0..8 {
                crc = if crc & 1 != 0 { (crc >> 1) ^ POLY } else { crc >> 1 };
            }
        }
        !crc
    }

    fn pseudo_random(n: usize, seed: u64) -> Vec<u8> {
        let mut s = seed;
        (0..n)
            .map(|_| {
                s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                (s >> 56) as u8
            })
            .collect()
    }

    #[test]
    fn known_vectors() {
        assert_eq!(crc32(b""), 0);
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b"The quick brown fox jumps over the lazy dog"), 0x414F_A339);
        // PNG IEND chunk CRC (over the type field only).
        assert_eq!(crc32(b"IEND"), 0xAE42_6082);
    }

    #[test]
    fn matches_bitwise_reference_all_lengths() {
        let data = pseudo_random(1000, 7);
        for len in 0..data.len() {
            assert_eq!(crc32(&data[..len]), crc32_bitwise(&data[..len]), "len {len}");
        }
        // Unaligned starts.
        for start in 0..16 {
            assert_eq!(crc32(&data[start..]), crc32_bitwise(&data[start..]));
        }
    }

    #[test]
    fn incremental_equals_one_shot() {
        let data = pseudo_random(4099, 3);
        let whole = crc32(&data);
        for split in [0, 1, 7, 8, 9, 100, 4098, 4099] {
            let mut c = Crc32::new();
            c.update(&data[..split]);
            c.update(&data[split..]);
            assert_eq!(c.value(), whole);
            let mut d = Crc32::from_value(crc32(&data[..split]));
            d.update(&data[split..]);
            assert_eq!(d.value(), whole);
        }
    }
}
