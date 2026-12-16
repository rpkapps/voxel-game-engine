//! Exact allocation counts through the real `#[global_allocator]` path.
//!
//! Counters are process-global and libtest may run other threads, so every check uses a
//! dedicated tag (attribution is per calling thread) and everything is in one test function
//! (enable/disable is process-wide).

use std::hint::black_box;
use vx_bench::alloc::{self, CountingAlloc, Counts, register_tag, scope, snapshot};

#[global_allocator]
static ALLOC: CountingAlloc = CountingAlloc::new();

fn delta(tag: alloc::Tag, f: impl FnOnce()) -> Counts {
    let before = snapshot().tags[tag.index()];
    f();
    snapshot().tags[tag.index()].since(&before)
}

#[test]
fn counting_allocator_exact_counts() {
    assert!(alloc::installed(), "the counting allocator must have seen libtest's allocations");
    alloc::set_enabled(true);

    // One allocation and one free of exactly 800 bytes.
    let t = register_tag("it-vec");
    let d = delta(t, || {
        let _g = scope(t);
        let v: Vec<u64> = Vec::with_capacity(100);
        drop(black_box(v));
    });
    assert_eq!(d, Counts { allocs: 1, deallocs: 1, reallocs: 0, bytes_allocated: 800, bytes_freed: 800 });

    // alloc_zeroed path (vec![0; n]) counts as an allocation.
    let t = register_tag("it-zeroed");
    let d = delta(t, || {
        let _g = scope(t);
        drop(black_box(vec![0u8; 1000]));
    });
    assert_eq!(d, Counts { allocs: 1, deallocs: 1, reallocs: 0, bytes_allocated: 1000, bytes_freed: 1000 });

    // realloc: grow 16 -> 100 bytes exactly, then free 100.
    let t = register_tag("it-realloc");
    let d = delta(t, || {
        let _g = scope(t);
        let mut v: Vec<u8> = Vec::with_capacity(16);
        v.reserve_exact(100);
        assert_eq!(v.capacity(), 100);
        drop(black_box(v));
    });
    assert_eq!(d, Counts { allocs: 1, deallocs: 1, reallocs: 1, bytes_allocated: 116, bytes_freed: 116 });

    // Nested scopes attribute to the innermost tag; the outer tag sees only its own events.
    let outer = register_tag("it-outer");
    let inner = register_tag("it-inner");
    let b_out = snapshot().tags[outer.index()];
    let b_in = snapshot().tags[inner.index()];
    {
        let _g = scope(outer);
        let a = black_box(Box::new(1u64));
        {
            let _h = scope(inner);
            let b = black_box(Box::new([0u32; 4]));
            let c = black_box(Box::new([0u8; 3]));
            drop((b, c));
        }
        drop(a);
    }
    let d_out = snapshot().tags[outer.index()].since(&b_out);
    let d_in = snapshot().tags[inner.index()].since(&b_in);
    assert_eq!(d_out, Counts { allocs: 1, deallocs: 1, reallocs: 0, bytes_allocated: 8, bytes_freed: 8 });
    assert_eq!(d_in, Counts { allocs: 2, deallocs: 2, reallocs: 0, bytes_allocated: 19, bytes_freed: 19 });

    // A free on another tag is attributed to the freeing tag (documented limitation).
    let ta = register_tag("it-alloc-here");
    let tf = register_tag("it-free-here");
    let (ba, bf) = (snapshot().tags[ta.index()], snapshot().tags[tf.index()]);
    let x = {
        let _g = scope(ta);
        black_box(Box::new(7u64))
    };
    {
        let _g = scope(tf);
        drop(x);
    }
    assert_eq!(snapshot().tags[ta.index()].since(&ba).allocs, 1);
    assert_eq!(snapshot().tags[ta.index()].since(&ba).deallocs, 0);
    assert_eq!(snapshot().tags[tf.index()].since(&bf).deallocs, 1);

    // Another thread with its own tag.
    let tt = register_tag("it-thread");
    let before = snapshot().tags[tt.index()];
    std::thread::spawn(move || {
        let _g = scope(tt);
        for _ in 0..3 {
            drop(black_box(Box::new(1u16)));
        }
    })
    .join()
    .unwrap();
    let d = snapshot().tags[tt.index()].since(&before);
    assert_eq!((d.allocs, d.deallocs, d.bytes_allocated), (3, 3, 6));

    // Peak tracking: a 1 MiB block raises the peak at least 1 MiB above the starting live count.
    let s0 = snapshot();
    alloc::reset_peak();
    let big = black_box(vec![1u8; 1 << 20]);
    drop(big);
    let s1 = snapshot();
    assert!(s1.peak_live_bytes - s0.live_bytes >= 1 << 20, "{} {}", s1.peak_live_bytes, s0.live_bytes);

    // Disabled: nothing is counted.
    let t = register_tag("it-disabled");
    alloc::set_enabled(false);
    let d = delta(t, || {
        let _g = scope(t);
        drop(black_box(vec![1u8; 64]));
    });
    assert!(d.is_zero());
    alloc::set_enabled(true);
}
