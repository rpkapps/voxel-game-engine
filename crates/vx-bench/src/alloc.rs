//! Tagged allocation counters for `alloc` mode (report 07 §6.1).
//!
//! Opt-in: a benchmark binary installs [`CountingAlloc`] as its global allocator:
//!
//! ```no_run
//! #[global_allocator]
//! static ALLOC: vx_bench::alloc::CountingAlloc = vx_bench::alloc::CountingAlloc::new();
//! # fn main() {}
//! ```
//!
//! Every allocation event is attributed to the **current tag of the calling thread**, set with
//! the RAII guard [`scope`]. Counters are `AtomicU64`/`AtomicI64` with relaxed ordering (exact
//! counts; no ordering is implied between counters). Counting is globally switched off by default
//! ([`set_enabled`]), in which case the allocator costs one relaxed load per call on top of the
//! system allocator.
//!
//! Attribution rules (documented limitations):
//! - a free is attributed to the tag active on the *freeing* thread, not to the tag that
//!   allocated the block (no per-block header is stored);
//! - `realloc` counts as one realloc event with `bytes_allocated += new_size` and
//!   `bytes_freed += old_size`;
//! - live and peak bytes are tracked globally only (signed, relative to when counting started).

pub use crate::alloc_unsafe::CountingAlloc;
use std::cell::Cell;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering::Relaxed};

/// Maximum number of tags, including the default tag 0 ("untagged").
pub const MAX_TAGS: usize = 64;

/// An allocation tag (index into the counter table). Obtain one with [`register_tag`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Tag(u16);

impl Tag {
    /// The default tag of every thread.
    pub const UNTAGGED: Tag = Tag(0);

    /// The table index.
    pub fn index(self) -> usize {
        usize::from(self.0)
    }
}

/// Counters of one tag (or of all tags, for [`AllocSnapshot::global`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    /// `alloc` + `alloc_zeroed` calls.
    pub allocs: u64,
    /// `dealloc` calls.
    pub deallocs: u64,
    /// `realloc` calls.
    pub reallocs: u64,
    /// Bytes requested by allocations and reallocations (new size).
    pub bytes_allocated: u64,
    /// Bytes released by deallocations and reallocations (old size).
    pub bytes_freed: u64,
}

impl Counts {
    /// Component-wise `self - earlier` (wrapping, since counters only grow).
    pub fn since(&self, earlier: &Counts) -> Counts {
        Counts {
            allocs: self.allocs.wrapping_sub(earlier.allocs),
            deallocs: self.deallocs.wrapping_sub(earlier.deallocs),
            reallocs: self.reallocs.wrapping_sub(earlier.reallocs),
            bytes_allocated: self.bytes_allocated.wrapping_sub(earlier.bytes_allocated),
            bytes_freed: self.bytes_freed.wrapping_sub(earlier.bytes_freed),
        }
    }

    /// True when every counter is zero.
    pub fn is_zero(&self) -> bool {
        *self == Counts::default()
    }
}

pub(crate) struct Slot {
    allocs: AtomicU64,
    deallocs: AtomicU64,
    reallocs: AtomicU64,
    bytes_allocated: AtomicU64,
    bytes_freed: AtomicU64,
}

impl Slot {
    const fn new() -> Self {
        Self {
            allocs: AtomicU64::new(0),
            deallocs: AtomicU64::new(0),
            reallocs: AtomicU64::new(0),
            bytes_allocated: AtomicU64::new(0),
            bytes_freed: AtomicU64::new(0),
        }
    }

    fn load(&self) -> Counts {
        Counts {
            allocs: self.allocs.load(Relaxed),
            deallocs: self.deallocs.load(Relaxed),
            reallocs: self.reallocs.load(Relaxed),
            bytes_allocated: self.bytes_allocated.load(Relaxed),
            bytes_freed: self.bytes_freed.load(Relaxed),
        }
    }
}

#[allow(clippy::declare_interior_mutable_const)] // used only as an array-repeat initialiser
const SLOT_INIT: Slot = Slot::new();
static TAGS: [Slot; MAX_TAGS] = [SLOT_INIT; MAX_TAGS];
static GLOBAL: Slot = Slot::new();
static LIVE: AtomicI64 = AtomicI64::new(0);
static PEAK: AtomicI64 = AtomicI64::new(0);
static ENABLED: AtomicBool = AtomicBool::new(false);
static INSTALLED: AtomicBool = AtomicBool::new(false);
static NAMES: Mutex<[Option<&'static str>; MAX_TAGS]> = Mutex::new({
    let mut n = [None; MAX_TAGS];
    n[0] = Some("untagged");
    n
});

thread_local! {
    // `const` initialisation and no destructor: accessing it never allocates and never
    // registers a TLS destructor, so it is safe to use from inside the global allocator.
    static CURRENT: Cell<u16> = const { Cell::new(0) };
}

/// Registers (or looks up) a tag by name. Idempotent: the same name returns the same tag.
///
/// # Panics
/// Panics if more than [`MAX_TAGS`] distinct names are registered.
pub fn register_tag(name: &'static str) -> Tag {
    let mut names = NAMES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(i) = names.iter().position(|n| *n == Some(name)) {
        return Tag(i as u16);
    }
    let i = names.iter().position(Option::is_none).expect("vx_bench::alloc: more than MAX_TAGS tags");
    names[i] = Some(name);
    Tag(i as u16)
}

/// The tag with table index `i` (crate-internal: indices come from snapshots).
pub(crate) fn tag_from_index(i: usize) -> Tag {
    Tag(i.min(MAX_TAGS - 1) as u16)
}

/// The name of a registered tag.
pub fn tag_name(tag: Tag) -> Option<&'static str> {
    let names = NAMES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    names.get(tag.index()).copied().flatten()
}

/// RAII guard returned by [`scope`]; restores the previous tag of this thread on drop.
/// Not `Send`: it must be dropped on the thread that created it.
#[derive(Debug)]
#[must_use = "the tag is active only while the guard is alive"]
pub struct TagScope {
    prev: u16,
    _not_send: std::marker::PhantomData<*const ()>,
}

/// Makes `tag` the current tag of this thread until the guard is dropped. Scopes nest.
pub fn scope(tag: Tag) -> TagScope {
    let prev = CURRENT.with(|c| c.replace(tag.0));
    TagScope { prev, _not_send: std::marker::PhantomData }
}

impl Drop for TagScope {
    fn drop(&mut self) {
        CURRENT.with(|c| c.set(self.prev));
    }
}

/// The current tag of this thread.
pub fn current_tag() -> Tag {
    Tag(CURRENT.with(Cell::get))
}

/// Turns counting on or off (process-wide). Off by default.
pub fn set_enabled(on: bool) {
    ENABLED.store(on, Relaxed);
}

/// Whether counting is on.
pub fn enabled() -> bool {
    ENABLED.load(Relaxed)
}

/// Whether [`CountingAlloc`] has handled at least one allocation in this process, i.e. whether
/// it is installed as the global allocator.
pub fn installed() -> bool {
    INSTALLED.load(Relaxed)
}

/// Resets the peak to the current live byte count.
pub fn reset_peak() {
    PEAK.store(LIVE.load(Relaxed), Relaxed);
}

/// A consistent-enough copy of all counters (each counter is read atomically; the set is not a
/// single atomic snapshot if other threads allocate concurrently). Does not allocate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AllocSnapshot {
    /// All tags combined.
    pub global: Counts,
    /// Per tag, indexed by [`Tag::index`].
    pub tags: [Counts; MAX_TAGS],
    /// Live bytes (allocated − freed since counting started; may be negative).
    pub live_bytes: i64,
    /// Highest `live_bytes` since the last [`reset_peak`].
    pub peak_live_bytes: i64,
}

/// Takes an [`AllocSnapshot`].
pub fn snapshot() -> AllocSnapshot {
    let mut tags = [Counts::default(); MAX_TAGS];
    for (t, s) in tags.iter_mut().zip(TAGS.iter()) {
        *t = s.load();
    }
    AllocSnapshot {
        global: GLOBAL.load(),
        tags,
        live_bytes: LIVE.load(Relaxed),
        peak_live_bytes: PEAK.load(Relaxed),
    }
}

#[inline]
fn bump(slot: &Slot, allocs: u64, deallocs: u64, reallocs: u64, alloc_bytes: u64, freed_bytes: u64) {
    if allocs != 0 {
        slot.allocs.fetch_add(allocs, Relaxed);
    }
    if deallocs != 0 {
        slot.deallocs.fetch_add(deallocs, Relaxed);
    }
    if reallocs != 0 {
        slot.reallocs.fetch_add(reallocs, Relaxed);
    }
    if alloc_bytes != 0 {
        slot.bytes_allocated.fetch_add(alloc_bytes, Relaxed);
    }
    if freed_bytes != 0 {
        slot.bytes_freed.fetch_add(freed_bytes, Relaxed);
    }
}

/// Event kinds reported by the allocator.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Event {
    Alloc(usize),
    Dealloc(usize),
    Realloc { old: usize, new: usize },
}

/// Records one allocator event (called by [`CountingAlloc`]; never allocates).
#[inline]
pub(crate) fn record(ev: Event) {
    if !INSTALLED.load(Relaxed) {
        INSTALLED.store(true, Relaxed);
    }
    if !ENABLED.load(Relaxed) {
        return;
    }
    // `try_with` fails only during TLS teardown; attribute such events to "untagged".
    let tag = CURRENT.try_with(Cell::get).unwrap_or(0) as usize;
    let slot = &TAGS[tag.min(MAX_TAGS - 1)];
    let (a, d, r, ab, fb, delta) = match ev {
        Event::Alloc(n) => (1, 0, 0, n as u64, 0, n as i64),
        Event::Dealloc(n) => (0, 1, 0, 0, n as u64, -(n as i64)),
        Event::Realloc { old, new } => (0, 0, 1, new as u64, old as u64, new as i64 - old as i64),
    };
    bump(slot, a, d, r, ab, fb);
    bump(&GLOBAL, a, d, r, ab, fb);
    let live = LIVE.fetch_add(delta, Relaxed) + delta;
    if delta > 0 {
        PEAK.fetch_max(live, Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The unit-test binary does not install CountingAlloc; `record` is exercised directly here
    // and the real allocator path in tests/alloc_counting.rs. Counters are process-global, so
    // these tests use a dedicated tag and compare per-tag deltas.

    #[test]
    fn tags_register_idempotently_and_scope_nests() {
        let a = register_tag("unit-a");
        let b = register_tag("unit-b");
        assert_ne!(a, b);
        assert_eq!(register_tag("unit-a"), a);
        assert_eq!(tag_name(a), Some("unit-a"));
        assert_eq!(tag_name(Tag::UNTAGGED), Some("untagged"));
        assert_eq!(current_tag(), Tag::UNTAGGED);
        {
            let _ga = scope(a);
            assert_eq!(current_tag(), a);
            {
                let _gb = scope(b);
                assert_eq!(current_tag(), b);
            }
            assert_eq!(current_tag(), a);
        }
        assert_eq!(current_tag(), Tag::UNTAGGED);
    }

    #[test]
    fn record_attributes_to_current_tag() {
        let t = register_tag("unit-record");
        set_enabled(true);
        let before = snapshot();
        {
            let _g = scope(t);
            record(Event::Alloc(100));
            record(Event::Realloc { old: 100, new: 250 });
            record(Event::Dealloc(250));
        }
        let after = snapshot();
        let d = after.tags[t.index()].since(&before.tags[t.index()]);
        assert_eq!(d, Counts { allocs: 1, deallocs: 1, reallocs: 1, bytes_allocated: 350, bytes_freed: 350 });
        assert!(installed());
    }
}
