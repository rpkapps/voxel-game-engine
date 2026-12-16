//! ADR 0020 §6: `BrickId`, the id allocator and generations.
//!
//! * `BrickId(u32)`, `u32::MAX` invalid. Every non-empty LOD-0 brick has an id: in a Node it is in
//!   the side array, in a Uniform chunk it is B + N2 index.
//! * The world builder allocates from a fresh allocator as a running counter: chunks in Morton
//!   order, bricks of a Node in N2 rank order, a Uniform chunk takes the next 512 consecutive ids.
//! * Edits retire and allocate in the sequential commit pass (retire first, then allocate single
//!   ids lowest-free-first, both in Morton order of `BrickKey`). Retired ids are reusable within
//!   the same pass.
//! * Generations are `u16` in a dense array indexed by id. Entries start at 0 and are never reset.
//!   **Every** allocation, the builder's included, sets `generation = old + 1` (wrapping), so a
//!   builder-allocated brick has generation 1. A brick that is non-empty before and after an apply
//!   with net different content gets +1 once per apply (applied by the world). A pair
//!   (id, generation) recurs only after 65,536 changes to one id.

use std::collections::BTreeSet;

/// A stable 32-bit brick id (ADR 0006 §1). `u32::MAX` is invalid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BrickId(pub u32);

impl BrickId {
    /// The invalid id.
    pub const INVALID: BrickId = BrickId(u32::MAX);

    /// `true` unless this is [`BrickId::INVALID`].
    #[inline]
    pub const fn is_valid(self) -> bool {
        self.0 != u32::MAX
    }
}

/// The id allocator with its generation array.
#[derive(Clone, Debug, Default)]
pub(crate) struct IdAllocator {
    /// Ids `0..next` have been allocated at least once.
    next: u32,
    /// Retired ids below `next`.
    free: BTreeSet<u32>,
    /// Generation per id, length `next`.
    gens: Vec<u16>,
}

/// The id space (u32 minus the invalid id) is exhausted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IdsExhausted;

impl IdAllocator {
    /// A fresh allocator (no id allocated).
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Builder allocation: the next `n` consecutive ids from the running counter (no reuse).
    pub(crate) fn alloc_block(&mut self, n: u32) -> Result<u32, IdsExhausted> {
        let base = self.next;
        let end = (base as u64) + n as u64;
        if end > u32::MAX as u64 {
            return Err(IdsExhausted);
        }
        self.next = end as u32;
        self.gens.resize(self.next as usize, 0);
        for g in &mut self.gens[base as usize..end as usize] {
            *g = g.wrapping_add(1);
        }
        Ok(base)
    }

    /// Commit-pass allocation of one id: the lowest free id.
    pub(crate) fn alloc_lowest(&mut self) -> Result<u32, IdsExhausted> {
        let id = match self.free.pop_first() {
            Some(id) => id,
            None => {
                if self.next == u32::MAX {
                    return Err(IdsExhausted);
                }
                self.next += 1;
                self.gens.push(0);
                self.next - 1
            }
        };
        let g = &mut self.gens[id as usize];
        *g = g.wrapping_add(1);
        Ok(id)
    }

    /// The number of ids `alloc_lowest` can still hand out.
    pub(crate) fn available(&self) -> u64 {
        self.free.len() as u64 + (u32::MAX - self.next) as u64
    }

    /// Retires an allocated id (it becomes the candidate for lowest-free reuse).
    pub(crate) fn retire(&mut self, id: u32) {
        debug_assert!(id < self.next);
        let fresh = self.free.insert(id);
        debug_assert!(fresh, "id {id} retired twice");
    }

    /// Content change of a live brick: generation + 1 (wrapping).
    pub(crate) fn bump(&mut self, id: u32) {
        let g = &mut self.gens[id as usize];
        *g = g.wrapping_add(1);
    }

    /// The current generation of an id (0 if never allocated).
    pub(crate) fn generation(&self, id: u32) -> u16 {
        self.gens.get(id as usize).copied().unwrap_or(0)
    }

    /// Ids ever allocated (`next`).
    pub(crate) fn high_water(&self) -> u32 {
        self.next
    }

    /// Number of retired ids waiting for reuse.
    #[cfg(test)]
    pub(crate) fn free_count(&self) -> usize {
        self.free.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_then_lowest_free_reuse_and_generations() {
        let mut a = IdAllocator::new();
        assert_eq!(a.alloc_block(3), Ok(0));
        assert_eq!(a.alloc_block(512), Ok(3));
        assert_eq!(a.high_water(), 515);
        assert!((0..515).all(|i| a.generation(i) == 1));
        a.retire(10);
        a.retire(4);
        assert_eq!(a.free_count(), 2);
        // Lowest free first, generation old + 1.
        assert_eq!(a.alloc_lowest(), Ok(4));
        assert_eq!(a.generation(4), 2);
        assert_eq!(a.alloc_lowest(), Ok(10));
        assert_eq!(a.alloc_lowest(), Ok(515));
        assert_eq!(a.generation(515), 1);
        a.bump(515);
        assert_eq!(a.generation(515), 2);
    }

    #[test]
    fn generations_wrap_and_are_never_reset() {
        let mut a = IdAllocator::new();
        assert_eq!(a.alloc_lowest(), Ok(0));
        for _ in 0..65_534 {
            a.bump(0);
        }
        assert_eq!(a.generation(0), u16::MAX);
        a.retire(0);
        assert_eq!(a.generation(0), u16::MAX, "retiring does not reset");
        assert_eq!(a.alloc_lowest(), Ok(0));
        assert_eq!(a.generation(0), 0, "wraps after 65,536 changes");
    }

    #[test]
    fn exhaustion_is_reported() {
        // A counter at the top of the id space, without materialising 2^32 generations.
        let mut a = IdAllocator { next: u32::MAX - 1, free: BTreeSet::new(), gens: Vec::new() };
        assert_eq!(a.available(), 1);
        assert_eq!(a.alloc_block(2), Err(IdsExhausted));
        let mut b = IdAllocator { next: u32::MAX, free: BTreeSet::new(), gens: vec![0; 8] };
        assert_eq!(b.available(), 0);
        assert_eq!(b.alloc_lowest(), Err(IdsExhausted));
        assert_eq!(b.alloc_block(1), Err(IdsExhausted));
        b.retire(5);
        assert_eq!(b.alloc_lowest(), Ok(5));
        assert_eq!(b.generation(5), 1);
    }
}
