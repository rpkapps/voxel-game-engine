//! Bit sets: growable [`BitSet`], fixed 8×8×8 voxel mask [`Bits512`], 4×4×4 mask [`Bits64`].
//!
//! All iteration is in increasing bit-index order, so results are deterministic.
//!
//! # Layouts
//!
//! * [`Bits512`] stores an 8×8×8 occupancy mask in `[u64; 8]`. Bit index
//!   **`i = x + 8·y + 64·z`** (`x, y, z` in `0..8`); bit `i` lives in word `i / 64 = z`, bit
//!   `i % 64 = x + 8·y`. So each word is one z-slice, byte `y` of a word is one x-row, and bit `x`
//!   of that byte is one voxel. Shifting a word left by 1 / 8 moves voxels by +1 in x / y (with
//!   wrap-around between rows that the caller must mask), and word `z ± 1` is the z-neighbour.
//! * [`Bits64`] stores a 4×4×4 mask in a `u64` with bit index **`i = x + 4·y + 16·z`**
//!   (`x, y, z` in `0..4`).
//!
//! # Rank and select
//!
//! `rank(i)` is the number of set bits with index `< i`. `select(k)` is the index of the set bit
//! with rank `k` (0-based), i.e. the inverse: `rank(select(k)) == k` and `select(rank(i)) == i`
//! for every set bit `i`. Both are O(words) with hardware popcount.

use core::fmt;
use core::hash::{Hash, Hasher};
use core::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign, BitXor, BitXorAssign, Not};

/// Index (0-based, from the least significant bit) of the set bit of rank `k` in `word` (the
/// `k`-th set bit, 0-based), or `None` if `k >= word.count_ones()`.
///
/// O(1): at most 8 byte popcounts plus at most 8 bit steps.
#[inline]
pub fn select_u64(word: u64, k: u32) -> Option<u32> {
    if k >= word.count_ones() {
        return None;
    }
    let mut k = k;
    let mut base = 0u32;
    let mut w = word;
    loop {
        let c = (w & 0xFF).count_ones();
        if k < c {
            break;
        }
        k -= c;
        w >>= 8;
        base += 8;
    }
    // The answer is in the low byte of `w`: drop the k lowest set bits.
    for _ in 0..k {
        w &= w - 1;
    }
    Some(base + w.trailing_zeros())
}

/// Iterator over the set bits of a word sequence, in increasing index order.
#[derive(Clone, Debug)]
struct OnesIter<I> {
    words: I,
    current: u64,
    base: usize,
}

impl<I: Iterator<Item = u64>> OnesIter<I> {
    fn new(mut words: I) -> Self {
        let current = words.next().unwrap_or(0);
        Self { words, current, base: 0 }
    }
}

impl<I: Iterator<Item = u64>> Iterator for OnesIter<I> {
    type Item = usize;
    #[inline]
    fn next(&mut self) -> Option<usize> {
        while self.current == 0 {
            self.current = self.words.next()?;
            self.base += 64;
        }
        let tz = self.current.trailing_zeros() as usize;
        self.current &= self.current - 1;
        Some(self.base + tz)
    }
}

// ---------------------------------------------------------------------------------------------
// BitSet
// ---------------------------------------------------------------------------------------------

/// Growable bit set backed by `Vec<u64>`.
///
/// Bit `i` is bit `i % 64` of word `i / 64`. [`BitSet::set`] grows the storage as needed (memory
/// is O(max index set / 64), so setting a huge index allocates accordingly); all queries on
/// indices beyond the storage return `false`. Equality and hashing ignore trailing zero words, so
/// two sets with the same members are equal regardless of their capacity.
#[derive(Clone, Default)]
pub struct BitSet {
    words: Vec<u64>,
}

impl BitSet {
    /// Creates an empty set. Does not allocate.
    pub const fn new() -> Self {
        Self { words: Vec::new() }
    }

    /// Creates an empty set with storage for bits `0..bits` (no reallocation below that).
    pub fn with_capacity(bits: usize) -> Self {
        Self { words: vec![0; bits.div_ceil(64)] }
    }

    /// Creates a set from raw words (bit `i` = bit `i % 64` of `words[i / 64]`).
    pub fn from_words(words: Vec<u64>) -> Self {
        Self { words }
    }

    /// Raw words, including any trailing zero words.
    #[inline]
    pub fn words(&self) -> &[u64] {
        &self.words
    }

    /// Number of bits the current storage can hold without growing (a multiple of 64).
    #[inline]
    pub fn capacity_bits(&self) -> usize {
        self.words.len() * 64
    }

    /// Sets bit `i`, growing if needed. Returns `true` if the bit was previously clear.
    pub fn set(&mut self, i: usize) -> bool {
        let w = i / 64;
        if w >= self.words.len() {
            self.words.resize(w + 1, 0);
        }
        let m = 1u64 << (i % 64);
        let was = self.words[w] & m != 0;
        self.words[w] |= m;
        !was
    }

    /// Clears bit `i`. Returns `true` if the bit was previously set. Never grows.
    pub fn clear(&mut self, i: usize) -> bool {
        match self.words.get_mut(i / 64) {
            Some(word) => {
                let m = 1u64 << (i % 64);
                let was = *word & m != 0;
                *word &= !m;
                was
            }
            None => false,
        }
    }

    /// Flips bit `i` (growing if needed) and returns its new value.
    pub fn toggle(&mut self, i: usize) -> bool {
        if self.test(i) {
            self.clear(i);
            false
        } else {
            self.set(i);
            true
        }
    }

    /// Returns bit `i` (`false` beyond the storage).
    #[inline]
    pub fn test(&self, i: usize) -> bool {
        self.words.get(i / 64).is_some_and(|w| w >> (i % 64) & 1 != 0)
    }

    /// Number of set bits. O(words).
    pub fn count(&self) -> usize {
        self.words.iter().map(|w| w.count_ones() as usize).sum()
    }

    /// `true` if no bit is set. O(words).
    pub fn is_empty(&self) -> bool {
        self.words.iter().all(|&w| w == 0)
    }

    /// Clears every bit, keeping the storage.
    pub fn clear_all(&mut self) {
        self.words.fill(0);
    }

    /// Iterates the indices of set bits in increasing order.
    pub fn iter_ones(&self) -> impl Iterator<Item = usize> + Clone {
        OnesIter::new(self.words.iter().copied())
    }

    /// `self |= other` (grows to `other`'s storage if needed).
    pub fn union_with(&mut self, other: &BitSet) {
        if other.words.len() > self.words.len() {
            self.words.resize(other.words.len(), 0);
        }
        for (a, b) in self.words.iter_mut().zip(&other.words) {
            *a |= b;
        }
    }

    /// `self &= other`.
    pub fn intersect_with(&mut self, other: &BitSet) {
        let n = other.words.len().min(self.words.len());
        for (a, b) in self.words[..n].iter_mut().zip(&other.words) {
            *a &= b;
        }
        self.words[n..].fill(0);
    }

    /// `self &= !other` (remove every member of `other`).
    pub fn difference_with(&mut self, other: &BitSet) {
        for (a, b) in self.words.iter_mut().zip(&other.words) {
            *a &= !b;
        }
    }

    /// `self ^= other` (grows to `other`'s storage if needed).
    pub fn symmetric_difference_with(&mut self, other: &BitSet) {
        if other.words.len() > self.words.len() {
            self.words.resize(other.words.len(), 0);
        }
        for (a, b) in self.words.iter_mut().zip(&other.words) {
            *a ^= b;
        }
    }

    /// New set `self ∪ other`.
    pub fn union(&self, other: &BitSet) -> BitSet {
        let mut r = self.clone();
        r.union_with(other);
        r
    }

    /// New set `self ∩ other`.
    pub fn intersection(&self, other: &BitSet) -> BitSet {
        let n = self.words.len().min(other.words.len());
        BitSet { words: self.words[..n].iter().zip(&other.words).map(|(a, b)| a & b).collect() }
    }

    /// `true` if every member of `self` is in `other`.
    pub fn is_subset(&self, other: &BitSet) -> bool {
        self.words.iter().enumerate().all(|(i, &a)| a & !other.words.get(i).copied().unwrap_or(0) == 0)
    }

    /// Number of words up to and including the last non-zero word.
    fn significant_len(&self) -> usize {
        self.words.iter().rposition(|&w| w != 0).map_or(0, |p| p + 1)
    }
}

impl PartialEq for BitSet {
    fn eq(&self, other: &Self) -> bool {
        let n = self.significant_len();
        n == other.significant_len() && self.words[..n] == other.words[..n]
    }
}

impl Eq for BitSet {}

impl Hash for BitSet {
    /// Hashes the number of significant words (trailing zero words excluded, consistent with
    /// `Eq`) with `write_usize`, then each of those words with `write_u64`.
    ///
    /// The words are written one `write_u64` call at a time rather than as a `[u64]` slice:
    /// std's slice hashing passes integer slices to `Hasher::write` as raw native-endian bytes,
    /// which would bypass [`StableHasher`](crate::hash::StableHasher)'s little-endian encoding.
    fn hash<H: Hasher>(&self, state: &mut H) {
        let words = &self.words[..self.significant_len()];
        state.write_usize(words.len());
        for &w in words {
            state.write_u64(w);
        }
    }
}

impl fmt::Debug for BitSet {
    /// Formats as the set of member indices, e.g. `{1, 5, 64}`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_set().entries(self.iter_ones()).finish()
    }
}

impl FromIterator<usize> for BitSet {
    fn from_iter<I: IntoIterator<Item = usize>>(iter: I) -> Self {
        let mut s = BitSet::new();
        s.extend(iter);
        s
    }
}

impl Extend<usize> for BitSet {
    fn extend<I: IntoIterator<Item = usize>>(&mut self, iter: I) {
        for i in iter {
            self.set(i);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Bits512
// ---------------------------------------------------------------------------------------------

/// 512-bit set for an 8×8×8 voxel brick; bit index `x + 8·y + 64·z` (see the [module docs](self)).
///
/// Bit indices must be `< 512`; larger ones panic (word-array bounds check) in every build.
/// Coordinates must be `< 8`; this is debug-asserted, and in release builds out-of-range
/// coordinates produce a wrong index (or a panic if it is `>= 512`).
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub struct Bits512(pub [u64; 8]);

impl Hash for Bits512 {
    /// Hashes the eight words in order with `write_u64` (no length prefix). Written by hand
    /// because a derived impl would hash `[u64; 8]` as one native-endian byte slice, bypassing
    /// [`StableHasher`](crate::hash::StableHasher)'s little-endian encoding.
    fn hash<H: Hasher>(&self, state: &mut H) {
        for w in self.0 {
            state.write_u64(w);
        }
    }
}

impl Bits512 {
    /// No bits set.
    pub const EMPTY: Bits512 = Bits512([0; 8]);
    /// All 512 bits set.
    pub const FULL: Bits512 = Bits512([u64::MAX; 8]);
    /// Number of bits.
    pub const BITS: usize = 512;

    /// Bit index of voxel `(x, y, z)`: `x + 8·y + 64·z`. Debug-asserts the coordinates are `< 8`.
    #[inline]
    pub const fn index(x: u32, y: u32, z: u32) -> usize {
        debug_assert!(x < 8 && y < 8 && z < 8);
        (x + 8 * y + 64 * z) as usize
    }

    /// Coordinates `(x, y, z)` of bit index `i` (inverse of [`Bits512::index`] for `i < 512`).
    #[inline]
    pub const fn coords(i: usize) -> (u32, u32, u32) {
        debug_assert!(i < 512);
        ((i & 7) as u32, ((i >> 3) & 7) as u32, ((i >> 6) & 7) as u32)
    }

    /// Returns bit `i`.
    #[inline]
    pub fn get(&self, i: usize) -> bool {
        self.0[i >> 6] >> (i & 63) & 1 != 0
    }

    /// Sets bit `i`.
    #[inline]
    pub fn set(&mut self, i: usize) {
        self.0[i >> 6] |= 1 << (i & 63);
    }

    /// Clears bit `i`.
    #[inline]
    pub fn clear(&mut self, i: usize) {
        self.0[i >> 6] &= !(1 << (i & 63));
    }

    /// Sets bit `i` to `value`.
    #[inline]
    pub fn assign(&mut self, i: usize, value: bool) {
        let m = 1u64 << (i & 63);
        let w = &mut self.0[i >> 6];
        *w = (*w & !m) | if value { m } else { 0 };
    }

    /// Flips bit `i`.
    #[inline]
    pub fn toggle(&mut self, i: usize) {
        self.0[i >> 6] ^= 1 << (i & 63);
    }

    /// Returns voxel `(x, y, z)`.
    #[inline]
    pub fn get_xyz(&self, x: u32, y: u32, z: u32) -> bool {
        self.get(Self::index(x, y, z))
    }

    /// Sets voxel `(x, y, z)`.
    #[inline]
    pub fn set_xyz(&mut self, x: u32, y: u32, z: u32) {
        self.set(Self::index(x, y, z));
    }

    /// Clears voxel `(x, y, z)`.
    #[inline]
    pub fn clear_xyz(&mut self, x: u32, y: u32, z: u32) {
        self.clear(Self::index(x, y, z));
    }

    /// Number of set bits.
    #[inline]
    pub fn count(&self) -> u32 {
        self.0.iter().map(|w| w.count_ones()).sum()
    }

    /// `true` if no bit is set.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.0.iter().all(|&w| w == 0)
    }

    /// `true` if all 512 bits are set.
    #[inline]
    pub fn is_full(&self) -> bool {
        self.0.iter().all(|&w| w == u64::MAX)
    }

    /// Number of set bits with index `< i`, for `i` in `0..=512`.
    ///
    /// # Panics
    /// If `i > 512`.
    pub fn rank(&self, i: usize) -> u32 {
        assert!(i <= 512, "Bits512::rank: index {i} > 512");
        let w = i >> 6;
        let full: u32 = self.0[..w].iter().map(|x| x.count_ones()).sum();
        let r = i & 63;
        if r == 0 { full } else { full + (self.0[w] & ((1u64 << r) - 1)).count_ones() }
    }

    /// Index of the set bit of rank `k` (the `k`-th set bit, 0-based), or `None` if
    /// `k >= self.count()`.
    pub fn select(&self, k: u32) -> Option<usize> {
        let mut k = k;
        for (wi, &w) in self.0.iter().enumerate() {
            let c = w.count_ones();
            if k < c {
                return select_u64(w, k).map(|b| wi * 64 + b as usize);
            }
            k -= c;
        }
        None
    }

    /// Iterates set-bit indices in increasing order.
    pub fn iter_ones(&self) -> impl Iterator<Item = usize> + Clone + use<> {
        OnesIter::new(self.0.into_iter())
    }
}

impl fmt::Debug for Bits512 {
    /// Formats the eight words in hex, word 0 (z = 0) first.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Bits512([")?;
        for (i, w) in self.0.iter().enumerate() {
            if i > 0 {
                write!(f, ", ")?;
            }
            write!(f, "{w:#018x}")?;
        }
        write!(f, "])")
    }
}

macro_rules! bitop512 {
    ($Tr:ident, $f:ident, $TrA:ident, $fa:ident, $op:tt) => {
        impl $Tr for Bits512 {
            type Output = Bits512;
            #[inline]
            fn $f(self, rhs: Bits512) -> Bits512 {
                Bits512(core::array::from_fn(|i| self.0[i] $op rhs.0[i]))
            }
        }
        impl $TrA for Bits512 {
            #[inline]
            fn $fa(&mut self, rhs: Bits512) {
                for (a, b) in self.0.iter_mut().zip(rhs.0) {
                    *a = *a $op b;
                }
            }
        }
    };
}
bitop512!(BitAnd, bitand, BitAndAssign, bitand_assign, &);
bitop512!(BitOr, bitor, BitOrAssign, bitor_assign, |);
bitop512!(BitXor, bitxor, BitXorAssign, bitxor_assign, ^);

impl Not for Bits512 {
    type Output = Bits512;
    #[inline]
    fn not(self) -> Bits512 {
        Bits512(self.0.map(|w| !w))
    }
}

// ---------------------------------------------------------------------------------------------
// Bits64
// ---------------------------------------------------------------------------------------------

/// 64-bit set, also usable as a 4×4×4 voxel mask with bit index `x + 4·y + 16·z`.
///
/// Bit indices must be `< 64` and coordinates `< 4`; both are debug-asserted. In release builds
/// an out-of-range bit index is masked to its low 6 bits and out-of-range coordinates produce a
/// wrong index.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Bits64(pub u64);

impl Bits64 {
    /// No bits set.
    pub const EMPTY: Bits64 = Bits64(0);
    /// All 64 bits set.
    pub const FULL: Bits64 = Bits64(u64::MAX);

    /// Bit index of voxel `(x, y, z)`: `x + 4·y + 16·z`. Debug-asserts the coordinates are `< 4`.
    #[inline]
    pub const fn index(x: u32, y: u32, z: u32) -> u32 {
        debug_assert!(x < 4 && y < 4 && z < 4);
        x + 4 * y + 16 * z
    }

    /// Coordinates `(x, y, z)` of bit index `i` (inverse of [`Bits64::index`] for `i < 64`).
    #[inline]
    pub const fn coords(i: u32) -> (u32, u32, u32) {
        debug_assert!(i < 64);
        (i & 3, (i >> 2) & 3, (i >> 4) & 3)
    }

    /// Returns bit `i`.
    #[inline]
    pub const fn get(self, i: u32) -> bool {
        debug_assert!(i < 64);
        self.0 >> (i & 63) & 1 != 0
    }

    /// Returns a copy with bit `i` set.
    #[inline]
    #[must_use]
    pub const fn with(self, i: u32) -> Bits64 {
        debug_assert!(i < 64);
        Bits64(self.0 | 1 << (i & 63))
    }

    /// Returns a copy with bit `i` cleared.
    #[inline]
    #[must_use]
    pub const fn without(self, i: u32) -> Bits64 {
        debug_assert!(i < 64);
        Bits64(self.0 & !(1 << (i & 63)))
    }

    /// Sets bit `i`.
    #[inline]
    pub fn set(&mut self, i: u32) {
        *self = self.with(i);
    }

    /// Clears bit `i`.
    #[inline]
    pub fn clear(&mut self, i: u32) {
        *self = self.without(i);
    }

    /// Returns voxel `(x, y, z)`.
    #[inline]
    pub const fn get_xyz(self, x: u32, y: u32, z: u32) -> bool {
        self.get(Self::index(x, y, z))
    }

    /// Sets voxel `(x, y, z)`.
    #[inline]
    pub fn set_xyz(&mut self, x: u32, y: u32, z: u32) {
        self.set(Self::index(x, y, z));
    }

    /// Number of set bits.
    #[inline]
    pub const fn count(self) -> u32 {
        self.0.count_ones()
    }

    /// `true` if no bit is set.
    #[inline]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Number of set bits with index `< i`, for `i` in `0..=64`.
    ///
    /// # Panics
    /// If `i > 64`.
    #[inline]
    pub const fn rank(self, i: u32) -> u32 {
        assert!(i <= 64, "Bits64::rank: index > 64");
        if i == 64 { self.0.count_ones() } else { (self.0 & ((1u64 << i) - 1)).count_ones() }
    }

    /// Index of the set bit of rank `k`, or `None` if `k >= self.count()`.
    #[inline]
    pub fn select(self, k: u32) -> Option<u32> {
        select_u64(self.0, k)
    }

    /// Index of the lowest set bit, or `None` if empty.
    #[inline]
    pub const fn first_one(self) -> Option<u32> {
        if self.0 == 0 { None } else { Some(self.0.trailing_zeros()) }
    }

    /// Iterates set-bit indices in increasing order.
    pub fn iter_ones(self) -> impl Iterator<Item = u32> + Clone {
        OnesIter::new(core::iter::once(self.0)).map(|i| i as u32)
    }
}

impl fmt::Debug for Bits64 {
    /// Formats as `Bits64(0x...)`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Bits64({:#018x})", self.0)
    }
}

impl BitAnd for Bits64 {
    type Output = Bits64;
    #[inline]
    fn bitand(self, rhs: Bits64) -> Bits64 {
        Bits64(self.0 & rhs.0)
    }
}
impl BitOr for Bits64 {
    type Output = Bits64;
    #[inline]
    fn bitor(self, rhs: Bits64) -> Bits64 {
        Bits64(self.0 | rhs.0)
    }
}
impl BitXor for Bits64 {
    type Output = Bits64;
    #[inline]
    fn bitxor(self, rhs: Bits64) -> Bits64 {
        Bits64(self.0 ^ rhs.0)
    }
}
impl Not for Bits64 {
    type Output = Bits64;
    #[inline]
    fn not(self) -> Bits64 {
        Bits64(!self.0)
    }
}
impl BitAndAssign for Bits64 {
    #[inline]
    fn bitand_assign(&mut self, rhs: Bits64) {
        self.0 &= rhs.0;
    }
}
impl BitOrAssign for Bits64 {
    #[inline]
    fn bitor_assign(&mut self, rhs: Bits64) {
        self.0 |= rhs.0;
    }
}
impl BitXorAssign for Bits64 {
    #[inline]
    fn bitxor_assign(&mut self, rhs: Bits64) {
        self.0 ^= rhs.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hash::StableHasher;
    use crate::rng::Rng;

    fn naive_select(bits: &[bool], k: u32) -> Option<usize> {
        bits.iter().enumerate().filter(|(_, b)| **b).nth(k as usize).map(|(i, _)| i)
    }

    #[test]
    fn select_u64_matches_naive() {
        let mut r = Rng::new(1, 0, 0);
        let mut words = vec![0, 1, u64::MAX, 1 << 63, 0x8000_0000_0000_0001, 0xFF00, 0x0101_0101_0101_0101];
        for _ in 0..3000 {
            // Mix dense and sparse words.
            let w = r.next_u64() & r.next_u64() & if r.next_bool() { r.next_u64() } else { u64::MAX };
            words.push(w);
        }
        for w in words {
            let bits: Vec<bool> = (0..64).map(|i| w >> i & 1 != 0).collect();
            for k in 0..=64 {
                assert_eq!(select_u64(w, k).map(|x| x as usize), naive_select(&bits, k), "w={w:#x} k={k}");
            }
        }
    }

    fn hash_of<T: Hash>(t: &T) -> u64 {
        let mut s = StableHasher::new();
        t.hash(&mut s);
        s.finish()
    }

    #[test]
    fn bitset_random_against_vec_bool() {
        let mut r = Rng::new(2, 0, 0);
        let mut a = BitSet::new();
        let mut b = BitSet::with_capacity(100);
        assert_eq!(b.capacity_bits(), 128);
        let mut ra = vec![false; 1000];
        let mut rb = vec![false; 1000];
        for step in 0..20_000 {
            let i = r.below_u32(if step % 3 == 0 { 1000 } else { 300 }) as usize;
            match r.below_u32(5) {
                0 | 1 => {
                    assert_eq!(a.set(i), !ra[i]);
                    ra[i] = true;
                }
                2 => {
                    assert_eq!(a.clear(i), ra[i]);
                    ra[i] = false;
                }
                3 => {
                    assert_eq!(a.toggle(i), !ra[i]);
                    ra[i] = !ra[i];
                }
                _ => {
                    b.set(i);
                    rb[i] = true;
                }
            }
            assert_eq!(a.test(i), ra[i]);
        }
        let ones = |v: &[bool]| v.iter().enumerate().filter(|(_, x)| **x).map(|(i, _)| i).collect::<Vec<_>>();
        assert_eq!(a.iter_ones().collect::<Vec<_>>(), ones(&ra));
        assert_eq!(a.count(), ones(&ra).len());
        assert!(!a.test(5000) && !a.clear(5000));
        let zip = |f: fn(bool, bool) -> bool| ra.iter().zip(&rb).map(|(&x, &y)| f(x, y)).collect::<Vec<_>>();
        assert_eq!(a.union(&b).iter_ones().collect::<Vec<_>>(), ones(&zip(|x, y| x | y)));
        assert_eq!(a.intersection(&b).iter_ones().collect::<Vec<_>>(), ones(&zip(|x, y| x & y)));
        assert_eq!(b.intersection(&a).iter_ones().collect::<Vec<_>>(), ones(&zip(|x, y| x & y)));
        let mut c = a.clone();
        c.intersect_with(&b);
        assert_eq!(c, a.intersection(&b));
        let mut d = b.clone();
        d.intersect_with(&a);
        assert_eq!(d, c);
        let mut e = a.clone();
        e.difference_with(&b);
        assert_eq!(e.iter_ones().collect::<Vec<_>>(), ones(&zip(|x, y| x & !y)));
        let mut s = b.clone();
        s.symmetric_difference_with(&a);
        assert_eq!(s.iter_ones().collect::<Vec<_>>(), ones(&zip(|x, y| x ^ y)));
        let mut u = b.clone();
        u.union_with(&a);
        assert_eq!(u, a.union(&b));
        assert!(c.is_subset(&a) && c.is_subset(&b) && a.is_subset(&u) && !u.is_subset(&c));
        let f: BitSet = ones(&ra).into_iter().collect();
        assert_eq!(f, a);
        a.clear_all();
        assert!(a.is_empty() && a.count() == 0 && a.iter_ones().next().is_none());
    }

    #[test]
    fn bitset_eq_and_hash_ignore_capacity() {
        let mut a = BitSet::with_capacity(1024);
        let mut b = BitSet::new();
        assert_eq!(a, b);
        assert_eq!(hash_of(&a), hash_of(&b));
        a.set(3);
        b.set(3);
        b.set(700);
        b.clear(700);
        assert_eq!(a, b);
        assert_eq!(hash_of(&a), hash_of(&b));
        b.set(64);
        assert_ne!(a, b);
        assert_eq!(format!("{b:?}"), "{3, 64}");
        assert_eq!(BitSet::from_words(vec![0b101, 0, 1]).iter_ones().collect::<Vec<_>>(), vec![0, 2, 128]);
        assert_eq!(BitSet::from_words(vec![5, 0]).words(), &[5, 0]);
        assert!(BitSet::new().is_subset(&BitSet::new()));
        assert!(!BitSet::from_words(vec![0, 1]).is_subset(&BitSet::from_words(vec![1])));
    }

    /// Records the `Hasher` calls a `Hash` impl makes.
    #[derive(Default)]
    struct Recorder(Vec<String>);
    impl Hasher for Recorder {
        fn finish(&self) -> u64 {
            0
        }
        fn write(&mut self, bytes: &[u8]) {
            self.0.push(format!("bytes[{}]", bytes.len()));
        }
        fn write_u64(&mut self, v: u64) {
            self.0.push(format!("u64 {v:#x}"));
        }
        fn write_usize(&mut self, v: usize) {
            self.0.push(format!("usize {v}"));
        }
    }

    /// `BitSet` and `Bits512` must feed their words through `write_u64` (which `StableHasher`
    /// encodes as little-endian), never as a raw native-endian byte slice. (Regression: both used
    /// std's slice/array `Hash`, which calls `write` with the words' in-memory bytes.)
    #[test]
    fn hash_impls_write_words_explicitly() {
        let mut r = Recorder::default();
        BitSet::from_words(vec![5, 0, 0x7000_0000_0000_0001, 0, 0]).hash(&mut r);
        assert_eq!(r.0, ["usize 3", "u64 0x5", "u64 0x0", "u64 0x7000000000000001"]);
        let mut r = Recorder::default();
        let mut b = Bits512::EMPTY;
        b.set(0);
        b.set(511);
        b.hash(&mut r);
        let mut want = vec!["u64 0x1".to_string()];
        want.extend(std::iter::repeat_n("u64 0x0".to_string(), 6));
        want.push("u64 0x8000000000000000".to_string());
        assert_eq!(r.0, want);
        // With StableHasher this is XXH64 of the explicit little-endian stream.
        let mut bytes = Vec::new();
        for w in b.0 {
            bytes.extend(w.to_le_bytes());
        }
        assert_eq!(hash_of(&b), crate::hash::xxh64(&bytes, 0));
    }

    #[test]
    fn bits512_layout() {
        let mut b = Bits512::EMPTY;
        b.set_xyz(1, 2, 3);
        assert_eq!(Bits512::index(1, 2, 3), 1 + 16 + 192);
        assert_eq!(b.0[3], 1 << (1 + 8 * 2), "word = z, byte = y, bit = x");
        assert!(b.get_xyz(1, 2, 3) && !b.get_xyz(2, 1, 3));
        for i in 0..512 {
            let (x, y, z) = Bits512::coords(i);
            assert!(x < 8 && y < 8 && z < 8);
            assert_eq!(Bits512::index(x, y, z), i);
        }
        b.clear_xyz(1, 2, 3);
        assert!(b.is_empty());
        assert!(Bits512::FULL.is_full() && !Bits512::EMPTY.is_full());
        assert_eq!(Bits512::FULL.count(), 512);
        assert_eq!(!Bits512::EMPTY, Bits512::FULL);
        assert_eq!(Bits512::default(), Bits512::EMPTY);
        let mut d = Bits512::EMPTY;
        d.set(0);
        d.set(511);
        assert_eq!(
            format!("{d:?}"),
            "Bits512([0x0000000000000001, 0x0000000000000000, 0x0000000000000000, 0x0000000000000000, \
             0x0000000000000000, 0x0000000000000000, 0x0000000000000000, 0x8000000000000000])"
        );
    }

    fn random512(r: &mut Rng, density: u32) -> (Bits512, Vec<bool>) {
        let mut b = Bits512::EMPTY;
        let mut v = vec![false; 512];
        for (i, slot) in v.iter_mut().enumerate() {
            if r.below_u32(100) < density {
                b.set(i);
                *slot = true;
            }
        }
        (b, v)
    }

    #[test]
    fn bits512_against_naive() {
        let mut r = Rng::new(3, 0, 0);
        for round in 0..200 {
            let density = [0, 1, 10, 50, 90, 99, 100][round % 7];
            let (mut a, mut va) = random512(&mut r, density);
            let (b, vb) = random512(&mut r, 50);
            // Mutations.
            for _ in 0..50 {
                let i = r.below_u32(512) as usize;
                match r.below_u32(4) {
                    0 => {
                        a.set(i);
                        va[i] = true;
                    }
                    1 => {
                        a.clear(i);
                        va[i] = false;
                    }
                    2 => {
                        a.toggle(i);
                        va[i] = !va[i];
                    }
                    _ => {
                        let v = r.next_bool();
                        a.assign(i, v);
                        va[i] = v;
                    }
                }
            }
            for (i, &want) in va.iter().enumerate() {
                assert_eq!(a.get(i), want);
            }
            let ones: Vec<usize> = (0..512).filter(|&i| va[i]).collect();
            assert_eq!(a.iter_ones().collect::<Vec<_>>(), ones);
            assert_eq!(a.count() as usize, ones.len());
            assert_eq!(a.is_empty(), ones.is_empty());
            assert_eq!(a.is_full(), ones.len() == 512);
            for i in 0..=512 {
                assert_eq!(a.rank(i) as usize, va[..i].iter().filter(|x| **x).count());
            }
            for k in 0..=513u32 {
                assert_eq!(a.select(k), naive_select(&va, k));
            }
            for &i in &ones {
                assert_eq!(a.select(a.rank(i)), Some(i));
            }
            let check = |got: Bits512, f: fn(bool, bool) -> bool| {
                for i in 0..512 {
                    assert_eq!(got.get(i), f(va[i], vb[i]));
                }
            };
            check(a & b, |x, y| x & y);
            check(a | b, |x, y| x | y);
            check(a ^ b, |x, y| x ^ y);
            check(!a, |x, _| !x);
            let mut c = a;
            c &= b;
            assert_eq!(c, a & b);
            c = a;
            c |= b;
            assert_eq!(c, a | b);
            c = a;
            c ^= b;
            assert_eq!(c, a ^ b);
        }
    }

    #[test]
    #[should_panic(expected = "Bits512::rank")]
    fn bits512_rank_out_of_range_panics() {
        let _ = Bits512::FULL.rank(513);
    }

    #[test]
    fn bits64_against_naive() {
        let mut r = Rng::new(4, 0, 0);
        for i in 0..64 {
            let (x, y, z) = Bits64::coords(i);
            assert!(x < 4 && y < 4 && z < 4);
            assert_eq!(Bits64::index(x, y, z), i);
        }
        assert_eq!(Bits64::index(1, 2, 3), 1 + 8 + 48);
        for round in 0..2000 {
            let w = match round % 4 {
                0 => r.next_u64(),
                1 => r.next_u64() & r.next_u64() & r.next_u64(),
                2 => r.next_u64() | r.next_u64() | r.next_u64(),
                _ => [0, u64::MAX, 1, 1 << 63][(round / 4) % 4],
            };
            let b = Bits64(w);
            let v: Vec<bool> = (0..64).map(|i| w >> i & 1 != 0).collect();
            for i in 0..64u32 {
                assert_eq!(b.get(i), v[i as usize]);
                assert!(b.with(i).get(i) && !b.without(i).get(i));
                let (x, y, z) = Bits64::coords(i);
                assert_eq!(b.get_xyz(x, y, z), v[i as usize]);
            }
            for i in 0..=64u32 {
                assert_eq!(b.rank(i) as usize, v[..i as usize].iter().filter(|x| **x).count());
            }
            for k in 0..=65u32 {
                assert_eq!(b.select(k).map(|x| x as usize), naive_select(&v, k));
            }
            let ones: Vec<u32> = (0..64).filter(|&i| v[i as usize]).collect();
            assert_eq!(b.iter_ones().collect::<Vec<_>>(), ones);
            assert_eq!(b.first_one(), ones.first().copied());
            assert_eq!(b.count() as usize, ones.len());
            assert_eq!(b.is_empty(), ones.is_empty());
            let o = Bits64(r.next_u64());
            assert_eq!((b & o).0, w & o.0);
            assert_eq!((b | o).0, w | o.0);
            assert_eq!((b ^ o).0, w ^ o.0);
            assert_eq!((!b).0, !w);
            let mut m = b;
            m &= o;
            m |= Bits64(1);
            m ^= Bits64(2);
            assert_eq!(m.0, ((w & o.0) | 1) ^ 2);
        }
        let mut s = Bits64::EMPTY;
        s.set_xyz(3, 3, 3);
        s.set(0);
        s.clear(0);
        assert_eq!(s, Bits64(1 << 63));
        assert_eq!(format!("{s:?}"), "Bits64(0x8000000000000000)");
        assert_eq!(Bits64::FULL.count(), 64);
    }
}
