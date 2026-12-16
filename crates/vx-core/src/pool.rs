//! Generational slot map ([`Pool`]) and typed bump arena ([`Arena`]).
//!
//! # `Pool<T>`
//!
//! A vector of slots, each holding an optional value and a 32-bit generation.
//!
//! * [`Pool::insert`] reuses the **lowest** free slot index (a min-heap of free indices), so the
//!   layout after any sequence of operations depends only on that sequence: it is deterministic
//!   and independent of hashing or allocation addresses. If no slot is free a new slot is
//!   appended.
//! * [`Pool::remove`] takes the value out and increments the slot generation, so every handle
//!   issued for the removed value becomes stale. [`Pool::get`] / [`Pool::get_mut`] /
//!   [`Pool::contains`] validate the handle's generation and return `None` / `false` for stale
//!   handles.
//! * Generations never wrap. A slot whose value was issued with generation `u32::MAX` is
//!   **retired** when that value is removed: it is never reused, so a stale handle can never
//!   become valid again (no ABA). A slot therefore serves at most 2^32 values.
//! * Iteration ([`Pool::iter`], [`Pool::iter_mut`], [`Pool::handles`]) visits live values in
//!   increasing slot-index order.
//! * [`Pool::clear`] removes every value as if by [`Pool::remove`] (generations are bumped,
//!   handles become stale) but keeps the slot storage.
//!
//! Complexity: `insert` and `remove` are O(log f) where f is the number of free slots (amortized
//! O(1) extra when a slot is appended); `get`, `get_mut`, `contains`, `len` are O(1); iteration
//! and `clear` are O(number of slots ever created) plus O(n log f) for `clear`.
//!
//! # `Arena<T>`
//!
//! An append-only typed vector: [`Arena::alloc`] returns an [`ArenaIndex<T>`] (a `u32`), values
//! are never removed individually, and [`Arena::clear`] drops everything. Indices are not
//! generational: an index kept across [`Arena::clear`] may refer to a later value.

use core::cmp::{Ordering, Reverse};
use core::fmt;
use core::hash::{Hash, Hasher};
use core::marker::PhantomData;
use core::ops::{Index, IndexMut};
use std::collections::BinaryHeap;

use crate::handle::Handle;

#[derive(Clone)]
struct Slot<T> {
    /// Generation of the current occupant, or of the next occupant if the slot is free.
    /// Meaningless once the slot is retired.
    generation: u32,
    /// `Some` when the slot is occupied.
    value: Option<T>,
}

/// Generational slot map with lowest-free-index reuse. See the [module docs](self).
#[derive(Clone)]
pub struct Pool<T> {
    slots: Vec<Slot<T>>,
    /// Free, non-retired slot indices (min-heap).
    free: BinaryHeap<Reverse<u32>>,
    len: usize,
    retired: usize,
}

impl<T> Default for Pool<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Pool<T> {
    /// Creates an empty pool. Does not allocate.
    pub const fn new() -> Self {
        Self { slots: Vec::new(), free: BinaryHeap::new(), len: 0, retired: 0 }
    }

    /// Creates an empty pool with room for `capacity` slots before reallocating.
    pub fn with_capacity(capacity: usize) -> Self {
        Self { slots: Vec::with_capacity(capacity), free: BinaryHeap::new(), len: 0, retired: 0 }
    }

    /// Number of live values.
    #[inline]
    pub fn len(&self) -> usize {
        self.len
    }

    /// `true` if the pool holds no live values.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Number of slots ever created (live + free + retired). Iteration cost is proportional to
    /// this, not to [`Pool::len`].
    #[inline]
    pub fn slot_count(&self) -> usize {
        self.slots.len()
    }

    /// Number of retired slots (slots whose generation space is exhausted; never reused).
    #[inline]
    pub fn retired_count(&self) -> usize {
        self.retired
    }

    /// Inserts `value` into the lowest free slot (or a new slot) and returns its handle.
    ///
    /// # Panics
    /// If all 2^32 slot indices are in use or retired.
    pub fn insert(&mut self, value: T) -> Handle<T> {
        let index = match self.free.pop() {
            Some(Reverse(i)) => i,
            None => {
                let i = u32::try_from(self.slots.len()).expect("Pool: slot index space (2^32) exhausted");
                self.slots.push(Slot { generation: 0, value: None });
                i
            }
        };
        let slot = &mut self.slots[index as usize];
        debug_assert!(slot.value.is_none());
        slot.value = Some(value);
        self.len += 1;
        Handle::new(index, slot.generation)
    }

    /// Releases slot `index` whose value has just been taken: bumps its generation and either
    /// returns it to the free list or retires it.
    fn release(&mut self, index: u32) {
        let slot = &mut self.slots[index as usize];
        match slot.generation.checked_add(1) {
            Some(g) => {
                slot.generation = g;
                self.free.push(Reverse(index));
            }
            None => self.retired += 1,
        }
        self.len -= 1;
    }

    /// Removes and returns the value `handle` refers to; `None` (and no change) if the handle is
    /// stale or out of range. Invalidates every copy of `handle`.
    pub fn remove(&mut self, handle: Handle<T>) -> Option<T> {
        let slot = self.slots.get_mut(handle.index() as usize)?;
        if slot.generation != handle.generation() {
            return None;
        }
        let value = slot.value.take()?;
        self.release(handle.index());
        Some(value)
    }

    /// Shared access to the value `handle` refers to, or `None` if the handle is stale.
    #[inline]
    pub fn get(&self, handle: Handle<T>) -> Option<&T> {
        let slot = self.slots.get(handle.index() as usize)?;
        if slot.generation == handle.generation() { slot.value.as_ref() } else { None }
    }

    /// Mutable access to the value `handle` refers to, or `None` if the handle is stale.
    #[inline]
    pub fn get_mut(&mut self, handle: Handle<T>) -> Option<&mut T> {
        let slot = self.slots.get_mut(handle.index() as usize)?;
        if slot.generation == handle.generation() { slot.value.as_mut() } else { None }
    }

    /// `true` if `handle` refers to a live value.
    #[inline]
    pub fn contains(&self, handle: Handle<T>) -> bool {
        self.get(handle).is_some()
    }

    /// The handle of the live value in slot `index`, if any.
    pub fn handle_at(&self, index: u32) -> Option<Handle<T>> {
        let slot = self.slots.get(index as usize)?;
        slot.value.as_ref().map(|_| Handle::new(index, slot.generation))
    }

    /// Removes every value (dropping them in increasing index order). All outstanding handles
    /// become stale; generations are bumped exactly as by [`Pool::remove`]. Slot storage is kept.
    ///
    /// If a value's `Drop` panics, the panic propagates after that slot has been released; the
    /// pool stays consistent (the values not yet reached remain live and counted by `len`).
    pub fn clear(&mut self) {
        for i in 0..self.slots.len() {
            if let Some(value) = self.slots[i].value.take() {
                // Release before dropping so a panicking `Drop` cannot leave a slot that is
                // neither occupied nor free (and `len` overcounting). `i < 2^32` because slot
                // indices are created from `u32`s.
                self.release(i as u32);
                drop(value);
            }
        }
        debug_assert_eq!(self.len, 0);
    }

    /// Iterates `(handle, &value)` over live values in increasing slot-index order.
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = (Handle<T>, &T)> {
        self.slots
            .iter()
            .enumerate()
            .filter_map(|(i, s)| s.value.as_ref().map(|v| (Handle::new(i as u32, s.generation), v)))
    }

    /// Iterates `(handle, &mut value)` over live values in increasing slot-index order.
    pub fn iter_mut(&mut self) -> impl DoubleEndedIterator<Item = (Handle<T>, &mut T)> {
        self.slots
            .iter_mut()
            .enumerate()
            .filter_map(|(i, s)| s.value.as_mut().map(|v| (Handle::new(i as u32, s.generation), v)))
    }

    /// Iterates the handles of live values in increasing slot-index order.
    pub fn handles(&self) -> impl DoubleEndedIterator<Item = Handle<T>> {
        self.iter().map(|(h, _)| h)
    }

    /// Test hook: sets the generation of a free slot (to exercise generation exhaustion without
    /// 2^32 insert/remove cycles).
    #[cfg(test)]
    fn force_generation(&mut self, index: u32, generation: u32) {
        let slot = &mut self.slots[index as usize];
        assert!(slot.value.is_none());
        slot.generation = generation;
    }
}

impl<T> Index<Handle<T>> for Pool<T> {
    type Output = T;
    /// # Panics
    /// If the handle is stale.
    #[track_caller]
    fn index(&self, handle: Handle<T>) -> &T {
        match self.get(handle) {
            Some(v) => v,
            None => panic!("Pool: stale or invalid handle {handle:?}"),
        }
    }
}

impl<T> IndexMut<Handle<T>> for Pool<T> {
    /// # Panics
    /// If the handle is stale.
    #[track_caller]
    fn index_mut(&mut self, handle: Handle<T>) -> &mut T {
        match self.get_mut(handle) {
            Some(v) => v,
            None => panic!("Pool: stale or invalid handle {handle:?}"),
        }
    }
}

impl<T: fmt::Debug> fmt::Debug for Pool<T> {
    /// Formats live values as a map `{Handle(iVg): value, ...}` in index order.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_map().entries(self.iter()).finish()
    }
}

/// Typed index into an [`Arena<T>`]: a `u32` position. `Copy`, `Eq`, `Ord`, `Hash` and `Debug` for
/// every `T` (hand-written impls, no bounds on `T`).
pub struct ArenaIndex<T> {
    index: u32,
    _marker: PhantomData<fn() -> T>,
}

impl<T> ArenaIndex<T> {
    /// Creates an index from its raw position.
    #[inline]
    pub const fn new(index: u32) -> Self {
        Self { index, _marker: PhantomData }
    }

    /// The raw position.
    #[inline]
    pub const fn index(self) -> u32 {
        self.index
    }
}

impl<T> Clone for ArenaIndex<T> {
    #[inline]
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for ArenaIndex<T> {}
impl<T> PartialEq for ArenaIndex<T> {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.index == other.index
    }
}
impl<T> Eq for ArenaIndex<T> {}
impl<T> PartialOrd for ArenaIndex<T> {
    #[inline]
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl<T> Ord for ArenaIndex<T> {
    #[inline]
    fn cmp(&self, other: &Self) -> Ordering {
        self.index.cmp(&other.index)
    }
}
impl<T> Hash for ArenaIndex<T> {
    /// Hashes the index as one `u32` write.
    #[inline]
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_u32(self.index);
    }
}
impl<T> fmt::Debug for ArenaIndex<T> {
    /// Formats as `ArenaIndex(i)`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ArenaIndex({})", self.index)
    }
}

/// Append-only typed arena returning [`ArenaIndex`]es. See the [module docs](self).
#[derive(Clone)]
pub struct Arena<T> {
    items: Vec<T>,
}

impl<T> Default for Arena<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Arena<T> {
    /// Creates an empty arena. Does not allocate.
    pub const fn new() -> Self {
        Self { items: Vec::new() }
    }

    /// Creates an empty arena with room for `capacity` values.
    pub fn with_capacity(capacity: usize) -> Self {
        Self { items: Vec::with_capacity(capacity) }
    }

    /// Appends `value` and returns its index (0, 1, 2, ... in allocation order). Amortized O(1).
    ///
    /// # Panics
    /// If the arena already holds 2^32 values.
    pub fn alloc(&mut self, value: T) -> ArenaIndex<T> {
        let i = u32::try_from(self.items.len()).expect("Arena: index space (2^32) exhausted");
        self.items.push(value);
        ArenaIndex::new(i)
    }

    /// Shared access, or `None` if `index` is out of range.
    #[inline]
    pub fn get(&self, index: ArenaIndex<T>) -> Option<&T> {
        self.items.get(index.index as usize)
    }

    /// Mutable access, or `None` if `index` is out of range.
    #[inline]
    pub fn get_mut(&mut self, index: ArenaIndex<T>) -> Option<&mut T> {
        self.items.get_mut(index.index as usize)
    }

    /// Number of values.
    #[inline]
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// `true` if the arena is empty.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Drops all values (in allocation order). Indices restart at 0, so old indices may refer to
    /// new values.
    pub fn clear(&mut self) {
        self.items.clear();
    }

    /// All values in allocation order.
    #[inline]
    pub fn as_slice(&self) -> &[T] {
        &self.items
    }

    /// All values in allocation order, mutably.
    #[inline]
    pub fn as_mut_slice(&mut self) -> &mut [T] {
        &mut self.items
    }

    /// Iterates `(index, &value)` in allocation order.
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = (ArenaIndex<T>, &T)> + ExactSizeIterator {
        self.items.iter().enumerate().map(|(i, v)| (ArenaIndex::new(i as u32), v))
    }

    /// Iterates `(index, &mut value)` in allocation order.
    pub fn iter_mut(
        &mut self,
    ) -> impl DoubleEndedIterator<Item = (ArenaIndex<T>, &mut T)> + ExactSizeIterator {
        self.items.iter_mut().enumerate().map(|(i, v)| (ArenaIndex::new(i as u32), v))
    }
}

impl<T> Index<ArenaIndex<T>> for Arena<T> {
    type Output = T;
    /// # Panics
    /// If `index` is out of range.
    #[inline]
    #[track_caller]
    fn index(&self, index: ArenaIndex<T>) -> &T {
        &self.items[index.index as usize]
    }
}

impl<T> IndexMut<ArenaIndex<T>> for Arena<T> {
    /// # Panics
    /// If `index` is out of range.
    #[inline]
    #[track_caller]
    fn index_mut(&mut self, index: ArenaIndex<T>) -> &mut T {
        &mut self.items[index.index as usize]
    }
}

impl<T: fmt::Debug> fmt::Debug for Arena<T> {
    /// Formats as a list of values in allocation order.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.items.iter()).finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rng;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[test]
    fn basic_insert_get_remove() {
        let mut p = Pool::new();
        assert!(p.is_empty());
        let a = p.insert("a");
        let b = p.insert("b");
        let c = p.insert("c");
        assert_eq!((a.index(), b.index(), c.index()), (0, 1, 2));
        assert_eq!((a.generation(), b.generation(), c.generation()), (0, 0, 0));
        assert_eq!(p.len(), 3);
        assert_eq!(p.get(b), Some(&"b"));
        assert_eq!(p[c], "c");
        *p.get_mut(a).unwrap() = "A";
        p[c] = "C";
        assert_eq!(p.remove(b), Some("b"));
        assert_eq!(p.remove(b), None);
        assert!(!p.contains(b));
        assert_eq!(p.get(b), None);
        assert_eq!(p.get_mut(b), None);
        assert_eq!(p.len(), 2);
        // Lowest free index is reused with a bumped generation.
        let b2 = p.insert("b2");
        assert_eq!((b2.index(), b2.generation()), (1, 1));
        assert_eq!(p.get(b), None, "stale handle must not see the new value");
        assert_eq!(p.get(b2), Some(&"b2"));
        assert_eq!(p.iter().map(|(_, v)| *v).collect::<Vec<_>>(), ["A", "b2", "C"]);
        // Out-of-range handles.
        assert_eq!(p.get(Handle::new(99, 0)), None);
        assert_eq!(p.remove(Handle::new(99, 0)), None);
        assert_eq!(format!("{p:?}"), r#"{Handle(0v0): "A", Handle(1v1): "b2", Handle(2v0): "C"}"#);
    }

    #[test]
    fn reuses_lowest_free_index() {
        let mut p = Pool::new();
        let hs: Vec<_> = (0..10).map(|i| p.insert(i)).collect();
        for &i in &[7usize, 2, 9, 4] {
            p.remove(hs[i]).unwrap();
        }
        let got: Vec<u32> = (0..5).map(|i| p.insert(100 + i).index()).collect();
        assert_eq!(got, vec![2, 4, 7, 9, 10]);
        assert_eq!(p.slot_count(), 11);
    }

    #[test]
    #[should_panic(expected = "stale or invalid handle")]
    fn index_stale_panics() {
        let mut p = Pool::new();
        let h = p.insert(1);
        p.remove(h);
        let _ = p[h];
    }

    #[test]
    fn clear_invalidates_and_drops_in_order() {
        let log = Rc::new(RefCell::new(Vec::new()));
        struct D(u32, Rc<RefCell<Vec<u32>>>);
        impl Drop for D {
            fn drop(&mut self) {
                self.1.borrow_mut().push(self.0);
            }
        }
        let mut p = Pool::new();
        let hs: Vec<_> = (0..5).map(|i| p.insert(D(i, log.clone()))).collect();
        drop(p.remove(hs[1]));
        assert_eq!(*log.borrow(), vec![1]);
        p.clear();
        assert_eq!(*log.borrow(), vec![1, 0, 2, 3, 4]);
        assert!(p.is_empty());
        assert_eq!(p.slot_count(), 5);
        for h in &hs {
            assert!(!p.contains(*h));
        }
        // After clear, slots are reused lowest-first with bumped generations.
        let n = p.insert(D(9, log.clone()));
        assert_eq!((n.index(), n.generation()), (0, 1));
        let n1 = p.insert(D(10, log.clone()));
        // Slot 1 was already free before clear(); clear() only bumps occupied slots.
        assert_eq!((n1.index(), n1.generation()), (1, 1));
        let n2 = p.insert(D(11, log.clone()));
        assert_eq!((n2.index(), n2.generation()), (2, 1));
        drop(p);
        assert_eq!(*log.borrow(), vec![1, 0, 2, 3, 4, 9, 10, 11]);
    }

    /// A panicking `Drop` during `clear` must leave the pool consistent: the slot being dropped is
    /// released (free, generation bumped), later values stay live, `len` matches the live values,
    /// and a second `clear` works. (Regression: the slot used to be emptied but never released,
    /// so `len` overcounted and the slot was lost from the free list.)
    #[test]
    fn clear_is_panic_safe() {
        struct Boom(bool);
        impl Drop for Boom {
            fn drop(&mut self) {
                if self.0 {
                    panic!("boom");
                }
            }
        }
        let mut p = Pool::new();
        let hs: Vec<_> = (0..4).map(|i| p.insert(Boom(i == 1))).collect();
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| p.clear()));
        assert!(r.is_err(), "the panic propagates");
        // Slots 0 and 1 were released; 2 and 3 are still live.
        assert_eq!(p.len(), 2);
        assert_eq!(p.iter().count(), 2);
        assert!(!p.contains(hs[0]) && !p.contains(hs[1]));
        assert!(p.contains(hs[2]) && p.contains(hs[3]));
        let a = p.insert(Boom(false));
        let b = p.insert(Boom(false));
        assert_eq!((a.index(), a.generation()), (0, 1));
        assert_eq!((b.index(), b.generation()), (1, 1), "the panicking slot is reusable");
        p.clear();
        assert!(p.is_empty() && p.iter().next().is_none());
    }

    #[test]
    fn generation_exhaustion_retires_slot() {
        let mut p = Pool::new();
        let a = p.insert(1);
        let _b = p.insert(2);
        p.remove(a).unwrap();
        p.force_generation(0, u32::MAX - 1);
        let x = p.insert(3);
        assert_eq!((x.index(), x.generation()), (0, u32::MAX - 1));
        p.remove(x).unwrap();
        let y = p.insert(4);
        assert_eq!((y.index(), y.generation()), (0, u32::MAX));
        assert_eq!(p.retired_count(), 0);
        p.remove(y).unwrap();
        assert_eq!(p.retired_count(), 1);
        // Slot 0 is retired: no handle to it is valid and it is never handed out again.
        for g in [0, 1, u32::MAX - 1, u32::MAX] {
            assert!(!p.contains(Handle::new(0, g)));
        }
        let z = p.insert(5);
        assert_eq!(z.index(), 2);
        // clear() also retires.
        p.remove(z).unwrap();
        p.force_generation(2, u32::MAX);
        let w = p.insert(6);
        assert_eq!((w.index(), w.generation()), (2, u32::MAX));
        p.clear();
        assert_eq!(p.retired_count(), 2);
        assert_eq!(p.insert(7).index(), 1);
        assert_eq!(p.insert(8).index(), 3);
    }

    /// Naive reference model: linear scans, no heap.
    #[derive(Default)]
    struct Model {
        gens: Vec<u32>,
        vals: Vec<Option<u64>>,
        retired: Vec<bool>,
    }

    impl Model {
        fn insert(&mut self, v: u64) -> (u32, u32) {
            let free = (0..self.vals.len()).find(|&i| self.vals[i].is_none() && !self.retired[i]);
            let i = free.unwrap_or_else(|| {
                self.gens.push(0);
                self.vals.push(None);
                self.retired.push(false);
                self.vals.len() - 1
            });
            self.vals[i] = Some(v);
            (i as u32, self.gens[i])
        }
        fn remove(&mut self, i: u32, g: u32) -> Option<u64> {
            let i = i as usize;
            if i >= self.vals.len() || self.gens[i] != g || self.vals[i].is_none() {
                return None;
            }
            let v = self.vals[i].take();
            if self.gens[i] == u32::MAX {
                self.retired[i] = true;
            } else {
                self.gens[i] += 1;
            }
            v
        }
        fn get(&self, i: u32, g: u32) -> Option<u64> {
            let i = i as usize;
            if i < self.vals.len() && self.gens[i] == g { self.vals[i] } else { None }
        }
    }

    #[test]
    fn randomized_against_reference_model() {
        for seed in 0..8u64 {
            let mut r = Rng::new(seed, 0, 77);
            let mut p: Pool<u64> = Pool::new();
            let mut m = Model::default();
            let mut issued: Vec<Handle<u64>> = Vec::new();
            for step in 0..20_000u64 {
                match r.below_u32(100) {
                    0..=44 => {
                        let h = p.insert(step);
                        assert_eq!((h.index(), h.generation()), m.insert(step));
                        issued.push(h);
                    }
                    45..=84 if !issued.is_empty() => {
                        let h = issued[r.below_u64(issued.len() as u64) as usize];
                        assert_eq!(p.remove(h), m.remove(h.index(), h.generation()));
                    }
                    85..=97 if !issued.is_empty() => {
                        let h = issued[r.below_u64(issued.len() as u64) as usize];
                        assert_eq!(p.get(h).copied(), m.get(h.index(), h.generation()));
                        if let Some(v) = p.get_mut(h) {
                            *v ^= 1 << 40;
                            let i = h.index() as usize;
                            m.vals[i] = m.vals[i].map(|x| x ^ 1 << 40);
                        }
                    }
                    98 => {
                        p.clear();
                        for i in 0..m.vals.len() {
                            if m.vals[i].is_some() {
                                m.remove(i as u32, m.gens[i]);
                            }
                        }
                    }
                    _ => {
                        // Exercise generation exhaustion on a random free slot.
                        let free: Vec<usize> =
                            (0..m.vals.len()).filter(|&i| m.vals[i].is_none() && !m.retired[i]).collect();
                        if !free.is_empty() {
                            let i = free[r.below_u64(free.len() as u64) as usize];
                            let g = u32::MAX - r.below_u32(2);
                            p.force_generation(i as u32, g);
                            m.gens[i] = g;
                        }
                    }
                }
                if step % 1000 == 0 || step == 19_999 {
                    let live: Vec<(u32, u32, u64)> =
                        p.iter().map(|(h, v)| (h.index(), h.generation(), *v)).collect();
                    let want: Vec<(u32, u32, u64)> = (0..m.vals.len())
                        .filter_map(|i| m.vals[i].map(|v| (i as u32, m.gens[i], v)))
                        .collect();
                    assert_eq!(live, want, "seed {seed} step {step}");
                    assert_eq!(p.len(), want.len());
                    assert_eq!(p.retired_count(), m.retired.iter().filter(|&&x| x).count());
                    let rev: Vec<_> = p.handles().rev().collect();
                    assert!(rev.windows(2).all(|w| w[0] > w[1]));
                    for (h, v) in p.iter_mut() {
                        assert_eq!(Some(*v), m.get(h.index(), h.generation()));
                    }
                    for (i, h) in (0..p.slot_count() as u32).map(|i| (i, p.handle_at(i))) {
                        assert_eq!(h.map(|h| h.generation()), m.vals[i as usize].map(|_| m.gens[i as usize]));
                    }
                }
            }
        }
    }

    #[test]
    fn arena_basics() {
        let mut a = Arena::new();
        assert!(a.is_empty());
        let i0 = a.alloc(String::from("x"));
        let i1 = a.alloc(String::from("y"));
        assert_eq!((i0.index(), i1.index()), (0, 1));
        assert!(i0 < i1);
        assert_eq!(a[i1], "y");
        a[i0].push('!');
        a.get_mut(i1).unwrap().push('?');
        assert_eq!(a.get(i0).map(String::as_str), Some("x!"));
        assert_eq!(a.get(ArenaIndex::new(2)), None);
        assert_eq!(a.len(), 2);
        assert_eq!(a.as_slice(), ["x!", "y?"]);
        let it: Vec<_> = a.iter().map(|(i, s)| (i.index(), s.clone())).collect();
        assert_eq!(it, vec![(0, "x!".to_string()), (1, "y?".to_string())]);
        for (_, s) in a.iter_mut() {
            s.make_ascii_uppercase();
        }
        a.as_mut_slice()[0].push('#');
        assert_eq!(format!("{a:?}"), r#"["X!#", "Y?"]"#);
        assert_eq!(format!("{i1:?}"), "ArenaIndex(1)");
        a.clear();
        assert!(a.is_empty());
        assert_eq!(a.alloc(String::new()).index(), 0);
        let c: Arena<u8> = Arena::default();
        assert_eq!(c.iter().len(), 0);
    }

    #[test]
    #[should_panic]
    fn arena_index_out_of_range_panics() {
        let a: Arena<u8> = Arena::with_capacity(4);
        let _ = a[ArenaIndex::new(0)];
    }

    #[test]
    fn arena_index_traits_unbounded() {
        struct Opaque;
        fn check<X: Copy + Eq + Ord + Hash + fmt::Debug + Send + Sync>() {}
        check::<ArenaIndex<Opaque>>();
        check::<ArenaIndex<*mut u8>>();
        let x = ArenaIndex::<Opaque>::new(3);
        let y = x;
        assert_eq!(x, y);
        assert_eq!(x.cmp(&ArenaIndex::new(4)), Ordering::Less);
        assert_eq!(x.partial_cmp(&ArenaIndex::new(2)), Some(Ordering::Greater));
    }
}
