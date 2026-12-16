//! The fixed combine order of [`JobSystem::map_reduce_ordered`](crate::JobSystem::map_reduce_ordered).
//!
//! # Shape
//!
//! For `n > 0` mapped values `v[0..n]`:
//!
//! 1. The values are split into consecutive *blocks* of [`REDUCE_BLOCK_LEN`] values (the last
//!    block may be shorter). Each block is folded left to right, starting from its first value:
//!    `b = combine(...combine(combine(v[s], v[s+1]), v[s+2])..., v[e-1])`.
//! 2. The `m` block values are combined by the left-aligned pairwise tree `T(lo, hi, size)` over
//!    power-of-two ranges, with `T(0, m, m.next_power_of_two())` as the root:
//!    - `T(lo, hi, 1) = b[lo]`;
//!    - `T(lo, hi, size) = T(lo, hi, size / 2)` if `lo + size / 2 >= hi`;
//!    - otherwise `combine(T(lo, mid, size / 2), T(mid, hi, size / 2))` with `mid = lo + size / 2`.
//!
//! The shape depends only on `n`. A *group* of `G` blocks starting at a multiple of `G` (with `G` a
//! power of two) is exactly one subtree, so groups can be reduced on different threads and their
//! values combined with the same tree, giving bit-identical results for any group size, worker
//! count and schedule. The streaming evaluation below (a binary counter of complete subtrees,
//! collapsed right to left at the end) computes exactly this tree.

use crate::config::{AUTO_CHUNK_COUNT, Chunking};

/// Number of consecutive items folded sequentially before the pairwise tree takes over.
///
/// Part of the result definition of [`JobSystem::map_reduce_ordered`](crate::JobSystem::map_reduce_ordered):
/// changing it changes floating-point results. For an `f32` sum, the rounding error bound grows
/// with `REDUCE_BLOCK_LEN + log2(n / REDUCE_BLOCK_LEN)` instead of `n` for a naive left fold.
pub const REDUCE_BLOCK_LEN: usize = 256;

/// Streaming evaluation of the pairwise tree: a stack of complete subtrees with their levels.
pub(crate) struct Tree<R> {
    stack: Vec<(u32, R)>,
}

impl<R> Tree<R> {
    pub(crate) fn new() -> Self {
        Tree { stack: Vec::new() }
    }

    /// Appends the next leaf. Complete subtrees of equal level are merged as soon as they exist.
    pub(crate) fn push(&mut self, mut value: R, combine: &impl Fn(R, R) -> R) {
        let mut level = 0u32;
        loop {
            match self.stack.pop() {
                Some((top, left)) if top == level => {
                    value = combine(left, value);
                    level += 1;
                }
                Some(other) => {
                    self.stack.push(other);
                    break;
                }
                None => break,
            }
        }
        self.stack.push((level, value));
    }

    /// Collapses the remaining subtrees right to left. `None` if no leaf was pushed.
    pub(crate) fn finish(mut self, combine: &impl Fn(R, R) -> R) -> Option<R> {
        let (_, mut acc) = self.stack.pop()?;
        while let Some((_, left)) = self.stack.pop() {
            acc = combine(left, acc);
        }
        Some(acc)
    }
}

/// The pairwise tree over `leaves` (no blocking). `None` for no leaves.
pub(crate) fn tree<R>(leaves: impl IntoIterator<Item = R>, combine: &impl Fn(R, R) -> R) -> Option<R> {
    let mut tree = Tree::new();
    for leaf in leaves {
        tree.push(leaf, combine);
    }
    tree.finish(combine)
}

/// The full shape for `len` values: splits `0..len` into consecutive blocks of
/// [`REDUCE_BLOCK_LEN`], asks `fold_block(start, end)` for each block's value (which must be the
/// left fold of that block's values, starting from its first value) and combines the block values
/// with the pairwise tree. `None` if `len == 0`. Must be applied at a block boundary.
pub(crate) fn reduce_blocks<R>(
    len: usize,
    mut fold_block: impl FnMut(usize, usize) -> R,
    combine: &impl Fn(R, R) -> R,
) -> Option<R> {
    let mut tree = Tree::new();
    let mut start = 0;
    while start < len {
        let end = start.saturating_add(REDUCE_BLOCK_LEN).min(len);
        tree.push(fold_block(start, end), combine);
        start = end;
    }
    tree.finish(combine)
}

/// Left fold of the mapped values of a non-empty slice whose first item has index `offset`:
/// `combine(...combine(map(offset, x0), map(offset + 1, x1))..., map(offset + k, xk))`.
/// A plain slice loop, so the compiler keeps the loop state in registers.
pub(crate) fn fold_mapped<I, R>(
    items: &[I],
    offset: usize,
    map: &impl Fn(usize, &I) -> R,
    combine: &impl Fn(R, R) -> R,
) -> R {
    let mut acc = map(offset, &items[0]);
    for (k, item) in items[1..].iter().enumerate() {
        acc = combine(acc, map(offset + 1 + k, item));
    }
    acc
}

/// The full shape over already mapped values (used when maps ran item by item).
pub(crate) fn reduce_values<R>(values: Vec<R>, combine: &impl Fn(R, R) -> R) -> Option<R> {
    let len = values.len();
    let mut values = values.into_iter();
    reduce_blocks(
        len,
        |start, end| {
            let mut block = values.by_ref().take(end - start);
            match block.next() {
                Some(first) => block.fold(first, combine),
                None => unreachable!("vx-jobs: block ranges cover exactly `len` values"),
            }
        },
        combine,
    )
}

/// Blocks per scheduling group: a power of two derived from the chunking. Never affects results.
pub(crate) fn group_blocks(blocks: usize, chunking: Chunking) -> usize {
    let wanted = match chunking {
        Chunking::Auto => blocks / AUTO_CHUNK_COUNT,
        Chunking::Len(len) => len / REDUCE_BLOCK_LEN,
    };
    prev_power_of_two(wanted.max(1))
}

/// Largest power of two `<= x`, for `x >= 1`.
fn prev_power_of_two(x: usize) -> usize {
    debug_assert!(x >= 1);
    1 << (usize::BITS - 1 - x.leading_zeros())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Direct transcription of the recursive definition in the module documentation.
    fn tree_rec(b: &[String], lo: usize, hi: usize, size: usize) -> String {
        if size == 1 {
            return b[lo].clone();
        }
        let mid = lo + size / 2;
        if mid >= hi {
            return tree_rec(b, lo, hi, size / 2);
        }
        format!("({}+{})", tree_rec(b, lo, mid, size / 2), tree_rec(b, mid, hi, size / 2))
    }

    fn cat(a: String, b: String) -> String {
        format!("({a}+{b})")
    }

    #[test]
    fn streaming_tree_matches_recursive_definition() {
        for m in 1..=70usize {
            let leaves: Vec<String> = (0..m).map(|i| i.to_string()).collect();
            let expected = tree_rec(&leaves, 0, m, m.next_power_of_two());
            assert_eq!(tree(leaves.clone(), &cat).unwrap(), expected, "m = {m}");
        }
        assert_eq!(tree(Vec::<String>::new(), &cat), None);
    }

    #[test]
    fn known_small_shapes() {
        let leaves = |m: usize| (0..m).map(|i| i.to_string()).collect::<Vec<_>>();
        assert_eq!(tree(leaves(1), &cat).unwrap(), "0");
        assert_eq!(tree(leaves(3), &cat).unwrap(), "((0+1)+2)");
        assert_eq!(tree(leaves(5), &cat).unwrap(), "(((0+1)+(2+3))+4)");
        assert_eq!(tree(leaves(7), &cat).unwrap(), "(((0+1)+(2+3))+((4+5)+6))");
    }

    #[test]
    fn aligned_groups_are_subtrees() {
        for m in 1..=70usize {
            let leaves: Vec<String> = (0..m).map(|i| i.to_string()).collect();
            let whole = tree(leaves.clone(), &cat).unwrap();
            for g in [1usize, 2, 4, 8, 16, 64, 128] {
                let groups: Vec<String> = leaves.chunks(g).map(|c| tree(c.to_vec(), &cat).unwrap()).collect();
                assert_eq!(tree(groups, &cat).unwrap(), whole, "m = {m}, g = {g}");
            }
        }
    }

    #[test]
    fn blocks_are_folded_then_treed() {
        let n = 3 * REDUCE_BLOCK_LEN + 5;
        let values: Vec<u64> = (0..n as u64).collect();
        // A non-associative combine exposes the exact shape.
        let f = |a: u64, b: u64| a.wrapping_mul(1_000_003).wrapping_add(b);
        let blocks: Vec<u64> =
            values.chunks(REDUCE_BLOCK_LEN).map(|c| c[1..].iter().fold(c[0], |a, &b| f(a, b))).collect();
        assert_eq!(blocks.len(), 4);
        // Four blocks: the tree is ((b0 + b1) + (b2 + b3)).
        let expected = f(f(blocks[0], blocks[1]), f(blocks[2], blocks[3]));
        let naive = values[1..].iter().fold(values[0], |a, &b| f(a, b));
        assert_ne!(expected, naive, "sanity: the combine must expose the shape");
        let map = |i: usize, x: &u64| {
            assert_eq!(i as u64, *x, "map must receive the item index");
            *x
        };
        let fused = reduce_blocks(n, |s, e| fold_mapped(&values[s..e], s, &map, &f), &f);
        assert_eq!(fused, Some(expected));
        assert_eq!(reduce_values(values, &f), Some(expected));
        assert_eq!(reduce_values(Vec::<u64>::new(), &f), None);
        assert_eq!(reduce_blocks(0, |_, _| 1u64, &f), None);
    }

    #[test]
    fn group_blocks_is_a_power_of_two() {
        assert_eq!(prev_power_of_two(1), 1);
        assert_eq!(prev_power_of_two(2), 2);
        assert_eq!(prev_power_of_two(3), 2);
        assert_eq!(prev_power_of_two(600), 512);
        assert_eq!(prev_power_of_two(usize::MAX), 1 << (usize::BITS - 1));
        assert_eq!(group_blocks(65536, Chunking::Auto), 512);
        assert_eq!(group_blocks(100, Chunking::Auto), 1);
        assert_eq!(group_blocks(100, Chunking::Len(1)), 1);
        assert_eq!(group_blocks(100, Chunking::Len(3 * REDUCE_BLOCK_LEN)), 2);
        assert_eq!(
            group_blocks(100, Chunking::Len(usize::MAX)),
            prev_power_of_two(usize::MAX / REDUCE_BLOCK_LEN)
        );
    }
}
