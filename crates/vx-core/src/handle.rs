//! Generational handles: a typed `(index, generation)` pair used by [`Pool`](crate::pool::Pool).
//!
//! A [`Handle<T>`] names a slot in a pool *and* the generation of the value that occupied the
//! slot when the handle was issued. When the value is removed the slot's generation changes, so
//! stale handles are detected instead of silently aliasing a newer value.
//!
//! `Handle<T>` is `Copy`, `Eq`, `Ord` (by index, then generation), `Hash` and `Debug` for every
//! `T`: the trait impls are written by hand so they do not require `T` to implement anything
//! (derives would add `T: Clone`, `T: Eq`, ... bounds). The type parameter is carried as
//! `PhantomData<fn() -> T>`, which makes the handle `Send + Sync` and covariant regardless of `T`.

use core::cmp::Ordering;
use core::fmt;
use core::hash::{Hash, Hasher};
use core::marker::PhantomData;

/// A typed generational handle: slot `index` plus the slot `generation` it was issued for.
///
/// Handles are plain data; they do not keep anything alive. Whether a handle is valid can only be
/// answered by the pool that issued it. Handles from different pools of the same `T` are not
/// distinguished.
pub struct Handle<T> {
    index: u32,
    generation: u32,
    _marker: PhantomData<fn() -> T>,
}

impl<T> Handle<T> {
    /// Creates a handle from raw parts. Mainly useful for serialization and tests; a handle made
    /// up this way is only meaningful to a pool whose slot `index` currently has `generation`.
    #[inline]
    pub const fn new(index: u32, generation: u32) -> Self {
        Self { index, generation, _marker: PhantomData }
    }

    /// The slot index.
    #[inline]
    pub const fn index(self) -> u32 {
        self.index
    }

    /// The slot generation this handle was issued for.
    #[inline]
    pub const fn generation(self) -> u32 {
        self.generation
    }

    /// Packs the handle into a `u64`: `generation << 32 | index`. Inverse of [`Handle::from_bits`].
    #[inline]
    pub const fn to_bits(self) -> u64 {
        ((self.generation as u64) << 32) | self.index as u64
    }

    /// Unpacks a handle produced by [`Handle::to_bits`].
    #[inline]
    pub const fn from_bits(bits: u64) -> Self {
        Self::new(bits as u32, (bits >> 32) as u32)
    }

    /// Reinterprets the handle as a handle to another type, keeping index and generation.
    #[inline]
    pub const fn cast<U>(self) -> Handle<U> {
        Handle::new(self.index, self.generation)
    }
}

impl<T> Clone for Handle<T> {
    #[inline]
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Handle<T> {}

impl<T> PartialEq for Handle<T> {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.index == other.index && self.generation == other.generation
    }
}

impl<T> Eq for Handle<T> {}

impl<T> PartialOrd for Handle<T> {
    #[inline]
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<T> Ord for Handle<T> {
    /// Orders by index, then by generation.
    #[inline]
    fn cmp(&self, other: &Self) -> Ordering {
        (self.index, self.generation).cmp(&(other.index, other.generation))
    }
}

impl<T> Hash for Handle<T> {
    /// Hashes `index` then `generation` (two `u32` writes).
    #[inline]
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_u32(self.index);
        state.write_u32(self.generation);
    }
}

impl<T> fmt::Debug for Handle<T> {
    /// Formats as `Handle(index v generation)`, e.g. `Handle(3v1)`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Handle({}v{})", self.index, self.generation)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hash::StableHasher;

    /// A type that implements none of the traits, to prove the impls are unbounded.
    struct Opaque;

    fn assert_traits<X: Copy + Eq + Ord + Hash + fmt::Debug + Send + Sync + 'static>() {}

    #[test]
    fn traits_do_not_require_t_bounds() {
        assert_traits::<Handle<Opaque>>();
        assert_traits::<Handle<*const u8>>(); // raw pointers are !Send/!Sync; the handle is not.
        assert_eq!(core::mem::size_of::<Handle<Opaque>>(), 8);
    }

    #[test]
    fn accessors_bits_and_cast() {
        let h = Handle::<Opaque>::new(7, 0xDEAD_BEEF);
        assert_eq!(h.index(), 7);
        assert_eq!(h.generation(), 0xDEAD_BEEF);
        assert_eq!(h.to_bits(), 0xDEAD_BEEF_0000_0007);
        assert_eq!(Handle::<Opaque>::from_bits(h.to_bits()), h);
        let c: Handle<u8> = h.cast();
        assert_eq!((c.index(), c.generation()), (7, 0xDEAD_BEEF));
        for bits in [0u64, 1, u64::MAX, 1 << 32, (1 << 32) - 1, 0x0123_4567_89AB_CDEF] {
            assert_eq!(Handle::<Opaque>::from_bits(bits).to_bits(), bits);
        }
    }

    #[test]
    fn equality_ordering_hash_debug() {
        let a = Handle::<Opaque>::new(1, 5);
        let b = Handle::<Opaque>::new(1, 6);
        let c = Handle::<Opaque>::new(2, 0);
        let a2 = a; // Copy
        assert_eq!(a, a2);
        assert_ne!(a, b);
        assert!(a < b && b < c && a < c);
        assert_eq!(a.cmp(&a2), Ordering::Equal);
        assert_eq!(c.partial_cmp(&a), Some(Ordering::Greater));
        let mut v = vec![c, b, a];
        v.sort();
        assert_eq!(v, vec![a, b, c]);

        let hash = |h: Handle<Opaque>| {
            let mut s = StableHasher::new();
            h.hash(&mut s);
            s.finish()
        };
        let mut manual = StableHasher::new();
        manual.write_u32(1);
        manual.write_u32(5);
        assert_eq!(hash(a), manual.finish());
        assert_eq!(hash(a), hash(a2));
        assert_ne!(hash(a), hash(b));

        assert_eq!(format!("{a:?}"), "Handle(1v5)");
        assert_eq!(format!("{:?}", Handle::<Opaque>::new(u32::MAX, 0)), "Handle(4294967295v0)");
    }
}
