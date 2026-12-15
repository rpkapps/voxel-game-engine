//! The only `unsafe` code of `vx-bench` (ARCHITECTURE rule 5: `unsafe` lives in `*_unsafe.rs`
//! modules): a [`GlobalAlloc`] wrapper around [`System`] that reports events to
//! [`crate::alloc`]'s counters.
//!
//! The wrapper never changes what the system allocator returns; it only observes sizes. The
//! bookkeeping in `crate::alloc::record` uses only atomics and a `const`-initialised,
//! destructor-free thread-local, so it never allocates (no re-entrancy into the allocator).
//!
//! Tests: `tests/alloc_counting.rs` installs this allocator and checks exact counts. It passes
//! under Miri with the pinned nightly (AGENTS.md §3):
//! `cargo +nightly-2026-12-01 miri test -p vx-bench --test alloc_counting`.

use crate::alloc::{Event, record};
use std::alloc::{GlobalAlloc, Layout, System};

/// Counting global allocator (see [`crate::alloc`]). Zero-sized; delegates to [`System`].
#[derive(Debug, Default, Clone, Copy)]
pub struct CountingAlloc;

impl CountingAlloc {
    /// A new instance (for `static` initialisation).
    pub const fn new() -> Self {
        CountingAlloc
    }
}

// SAFETY: every method forwards its arguments unchanged to `System`, which upholds the
// `GlobalAlloc` contract; the returned pointers and the memory they denote are exactly those of
// `System`. Bookkeeping only reads `layout.size()` / `new_size` and performs atomic operations,
// never allocates, never unwinds and never touches the memory being managed.
unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller guarantees `layout` has non-zero size (GlobalAlloc::alloc contract);
        // we pass it through unchanged.
        let p = unsafe { System.alloc(layout) };
        if !p.is_null() {
            record(Event::Alloc(layout.size()));
        }
        p
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: same contract as `alloc`, forwarded unchanged.
        let p = unsafe { System.alloc_zeroed(layout) };
        if !p.is_null() {
            record(Event::Alloc(layout.size()));
        }
        p
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: the caller guarantees `ptr` was allocated by this allocator (hence by `System`,
        // since we only ever return `System` pointers) with `layout`.
        unsafe { System.dealloc(ptr, layout) };
        record(Event::Dealloc(layout.size()));
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // SAFETY: the caller guarantees `ptr` came from this allocator (i.e. from `System`) with
        // `layout`, and that `new_size` is valid for `layout.align()`; forwarded unchanged.
        let p = unsafe { System.realloc(ptr, layout, new_size) };
        if !p.is_null() {
            record(Event::Realloc { old: layout.size(), new: new_size });
        }
        p
    }
}
