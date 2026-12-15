//! Length-limited prefix codes for the compressor.
//!
//! [`limited_lengths`] computes optimal code lengths under a maximum length: a Huffman code
//! (`O(n log n)` for the sort, linear after) when its longest code fits, otherwise the
//! package-merge algorithm (Larmore & Hirschberg 1990), in `O(n * max_bits)` time.
//! [`canonical_codes`] turns lengths into the canonical codes of RFC 1951 3.2.2, bit-reversed so
//! they can be written LSB-first.

/// Computes optimal length-limited code lengths for `freqs` into `lengths`
/// (`lengths.len() == freqs.len()`).
///
/// Symbols with frequency 0 get length 0. If exactly one symbol has a nonzero frequency it gets
/// length 1 (an incomplete code); with none, all lengths are 0. Ties between equal frequencies
/// are broken by symbol index, so the result is deterministic.
///
/// Method: an unrestricted Huffman code is built first (linear two-queue construction on the
/// sorted weights); it is optimal, so it is used whenever its longest code fits `max_bits`.
/// Otherwise the package-merge algorithm computes the optimal restricted code.
///
/// Panics (debug assertion) if more than `2^max_bits` symbols are used, which callers rule out
/// statically (286 <= 2^15, 19 <= 2^7).
pub(crate) fn limited_lengths(freqs: &[u32], max_bits: u32, lengths: &mut [u8]) {
    debug_assert_eq!(freqs.len(), lengths.len());
    lengths.fill(0);
    let mut leaves: Vec<(u32, u16)> =
        freqs.iter().enumerate().filter(|&(_, &f)| f > 0).map(|(i, &f)| (f, i as u16)).collect();
    let n = leaves.len();
    if n == 0 {
        return;
    }
    if n == 1 {
        lengths[usize::from(leaves[0].1)] = 1;
        return;
    }
    debug_assert!(n <= 1usize << max_bits);
    leaves.sort_unstable();
    if huffman_sorted(&leaves, max_bits, lengths) {
        return;
    }
    lengths.fill(0);
    package_merge(&leaves, max_bits, lengths);
}

/// Unrestricted Huffman code lengths for leaves sorted by weight (two-queue construction).
/// Writes them to `lengths` and returns `true` if none exceeds `max_bits`.
fn huffman_sorted(leaves: &[(u32, u16)], max_bits: u32, lengths: &mut [u8]) -> bool {
    let n = leaves.len();
    // Nodes 0..n are the leaves, n..2n-1 the internal nodes in creation order (which is also
    // non-decreasing weight order, so the internal nodes form the second sorted queue).
    let mut weight: Vec<u64> = Vec::with_capacity(2 * n - 1);
    weight.extend(leaves.iter().map(|&(f, _)| u64::from(f)));
    let mut parent = vec![0usize; 2 * n - 1];
    let (mut leaf, mut node) = (0usize, n);
    for next in n..2 * n - 1 {
        let mut pick = || {
            // Ties prefer the leaf, for determinism.
            if leaf < n && (node >= next || weight[leaf] <= weight[node]) {
                leaf += 1;
                leaf - 1
            } else {
                node += 1;
                node - 1
            }
        };
        let (a, b) = (pick(), pick());
        weight.push(weight[a] + weight[b]);
        parent[a] = next;
        parent[b] = next;
    }
    // Depths from the root (the last node) down; parents always have larger indices.
    let mut depth = vec![0u32; 2 * n - 1];
    for i in (0..2 * n - 2).rev() {
        depth[i] = depth[parent[i]] + 1;
    }
    if depth[..n].iter().any(|&d| d > max_bits) {
        return false;
    }
    for (i, &(_, sym)) in leaves.iter().enumerate() {
        lengths[usize::from(sym)] = depth[i] as u8;
    }
    true
}

/// Package-merge (Larmore & Hirschberg) for leaves sorted by weight; `2 <= n <= 2^max_bits`.
fn package_merge(leaves: &[(u32, u16)], max_bits: u32, lengths: &mut [u8]) {
    let n = leaves.len();
    let max_bits = max_bits as usize;

    // Package-merge. `flags[level][i]` records whether item `i` of the merged list at `level` is
    // a leaf (true) or a package (false). Level `max_bits - 1` is the deepest denomination
    // (only leaves); level 0 is the shallowest. Lists are built from deepest to shallowest.
    let mut flags: Vec<Vec<bool>> = vec![Vec::new(); max_bits];
    let mut prev_weights: Vec<u64> = leaves.iter().map(|&(f, _)| u64::from(f)).collect();
    flags[max_bits - 1] = vec![true; n];
    let mut merged: Vec<u64> = Vec::with_capacity(2 * n);
    for level in (0..max_bits - 1).rev() {
        merged.clear();
        let lvl_flags = &mut flags[level];
        lvl_flags.clear();
        let packages = prev_weights.len() / 2;
        let (mut li, mut pi) = (0usize, 0usize);
        while li < n || pi < packages {
            let take_leaf = if li == n {
                false
            } else if pi == packages {
                true
            } else {
                let pw = prev_weights[2 * pi] + prev_weights[2 * pi + 1];
                u64::from(leaves[li].0) <= pw
            };
            if take_leaf {
                merged.push(u64::from(leaves[li].0));
                lvl_flags.push(true);
                li += 1;
            } else {
                merged.push(prev_weights[2 * pi] + prev_weights[2 * pi + 1]);
                lvl_flags.push(false);
                pi += 1;
            }
        }
        std::mem::swap(&mut prev_weights, &mut merged);
    }

    // Select the first 2n - 2 items of the shallowest list and propagate the selection down.
    let mut take = 2 * n - 2;
    for lvl_flags in flags.iter() {
        debug_assert!(take <= lvl_flags.len());
        let leaf_count = lvl_flags[..take].iter().filter(|&&f| f).count();
        for &(_, sym) in &leaves[..leaf_count] {
            lengths[usize::from(sym)] += 1;
        }
        take = 2 * (take - leaf_count);
    }
    debug_assert_eq!(take, 0);
}

/// Like [`limited_lengths`] but guarantees at least two nonzero lengths (giving a complete
/// code), adding symbol 0 or 1 with weight 1 when fewer than two symbols are used. This mirrors
/// zlib's encoder, so the output never relies on a decoder accepting incomplete codes.
pub(crate) fn limited_lengths_min2(freqs: &[u32], max_bits: u32, lengths: &mut [u8]) {
    let used = freqs.iter().filter(|&&f| f > 0).count();
    if used >= 2 {
        limited_lengths(freqs, max_bits, lengths);
        return;
    }
    let mut f = freqs.to_vec();
    if f[0] == 0 {
        f[0] = 1;
    }
    if f.iter().filter(|&&x| x > 0).count() < 2 {
        f[1] = 1;
    }
    limited_lengths(&f, max_bits, lengths);
}

/// Canonical codes for `lengths`, bit-reversed for LSB-first output. `codes[i]` is meaningless
/// when `lengths[i] == 0`. The lengths must not be over-subscribed.
pub(crate) fn canonical_codes(lengths: &[u8], codes: &mut [u16]) {
    debug_assert_eq!(lengths.len(), codes.len());
    let mut count = [0u16; 16];
    for &l in lengths {
        count[usize::from(l)] += 1;
    }
    count[0] = 0;
    let mut next = [0u16; 16];
    let mut code = 0u16;
    for bits in 1..16 {
        code = (code + count[bits - 1]) << 1;
        next[bits] = code;
    }
    for (i, &l) in lengths.iter().enumerate() {
        if l > 0 {
            let c = next[usize::from(l)];
            next[usize::from(l)] += 1;
            codes[i] = reverse_bits(c, u32::from(l));
        }
    }
}

/// Reverses the low `len` bits of `code`.
pub(crate) fn reverse_bits(code: u16, len: u32) -> u16 {
    debug_assert!((1..=16).contains(&len));
    code.reverse_bits() >> (16 - len)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cmp::Reverse;
    use std::collections::BinaryHeap;

    fn cost(freqs: &[u32], lengths: &[u8]) -> u64 {
        freqs.iter().zip(lengths).map(|(&f, &l)| u64::from(f) * u64::from(l)).sum()
    }

    fn kraft_ok(lengths: &[u8], max_bits: u32) -> bool {
        // Sum of 2^(max - l) must equal 2^max (complete code).
        let total: u64 = lengths.iter().filter(|&&l| l > 0).map(|&l| 1u64 << (max_bits - u32::from(l))).sum();
        total == 1u64 << max_bits && lengths.iter().all(|&l| u32::from(l) <= max_bits)
    }

    /// Unlimited Huffman code lengths (reference for the case where the limit does not bind).
    fn huffman_lengths(freqs: &[u32]) -> Vec<u8> {
        let mut heap = BinaryHeap::new();
        let mut parent: Vec<usize> = Vec::new();
        let mut node_of_sym = vec![usize::MAX; freqs.len()];
        for (i, &f) in freqs.iter().enumerate() {
            if f > 0 {
                node_of_sym[i] = parent.len();
                heap.push(Reverse((u64::from(f), parent.len())));
                parent.push(usize::MAX);
            }
        }
        while heap.len() > 1 {
            let Reverse((w1, a)) = heap.pop().unwrap();
            let Reverse((w2, b)) = heap.pop().unwrap();
            let id = parent.len();
            parent.push(usize::MAX);
            parent[a] = id;
            parent[b] = id;
            heap.push(Reverse((w1 + w2, id)));
        }
        node_of_sym
            .iter()
            .map(|&n| {
                if n == usize::MAX {
                    return 0;
                }
                let mut d = 0u8;
                let mut x = n;
                while parent[x] != usize::MAX {
                    x = parent[x];
                    d += 1;
                }
                d
            })
            .collect()
    }

    /// Exhaustive minimum cost over all complete codes with lengths in 1..=max_bits.
    fn brute_force_cost(freqs: &[u32], max_bits: u32) -> u64 {
        let used: Vec<u32> = freqs.iter().copied().filter(|&f| f > 0).collect();
        let n = used.len();
        let mut best = u64::MAX;
        let mut lens = vec![1u8; n];
        loop {
            let total: u64 = lens.iter().map(|&l| 1u64 << (max_bits - u32::from(l))).sum();
            if total == 1u64 << max_bits {
                best = best.min(used.iter().zip(&lens).map(|(&f, &l)| u64::from(f) * u64::from(l)).sum());
            }
            // Odometer increment.
            let mut i = 0;
            loop {
                if i == n {
                    return best;
                }
                if u32::from(lens[i]) < max_bits {
                    lens[i] += 1;
                    break;
                }
                lens[i] = 1;
                i += 1;
            }
        }
    }

    fn lcg(s: &mut u64) -> u32 {
        *s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (*s >> 33) as u32
    }

    #[test]
    fn trivial_cases() {
        let mut l = [9u8; 4];
        limited_lengths(&[0, 0, 0, 0], 15, &mut l);
        assert_eq!(l, [0, 0, 0, 0]);
        limited_lengths(&[0, 5, 0, 0], 15, &mut l);
        assert_eq!(l, [0, 1, 0, 0]);
        limited_lengths(&[3, 5, 0, 0], 15, &mut l);
        assert_eq!(l, [1, 1, 0, 0]);
        limited_lengths_min2(&[0, 0, 7, 0], 15, &mut l);
        assert_eq!(l, [1, 0, 1, 0]);
        limited_lengths_min2(&[9, 0, 0, 0], 15, &mut l);
        assert_eq!(l, [1, 1, 0, 0]);
        limited_lengths_min2(&[0, 0, 0, 0], 7, &mut l);
        assert_eq!(l, [1, 1, 0, 0]);
    }

    #[test]
    fn equals_huffman_when_limit_does_not_bind() {
        let mut s = 1u64;
        for _ in 0..300 {
            let n = 2 + (lcg(&mut s) % 60) as usize;
            let freqs: Vec<u32> = (0..n)
                .map(|_| if lcg(&mut s).is_multiple_of(4) { 0 } else { 1 + lcg(&mut s) % 1000 })
                .collect();
            if freqs.iter().filter(|&&f| f > 0).count() < 2 {
                continue;
            }
            let h = huffman_lengths(&freqs);
            let mut l = vec![0u8; n];
            limited_lengths(&freqs, 15, &mut l);
            assert!(*h.iter().max().unwrap() <= 15);
            assert_eq!(cost(&freqs, &l), cost(&freqs, &h), "freqs {freqs:?}");
            assert!(kraft_ok(&l, 15));
        }
    }

    #[test]
    fn optimal_against_brute_force_with_binding_limit() {
        let mut s = 99u64;
        for _ in 0..400 {
            let n = 2 + (lcg(&mut s) % 6) as usize; // up to 7 symbols
            let max_bits = 3 + lcg(&mut s) % 2; // 3 or 4 bits
            if n > 1 << max_bits {
                continue;
            }
            // Skewed weights so the limit binds often.
            let freqs: Vec<u32> = (0..n).map(|i| 1 + (lcg(&mut s) % 5) * (1 << (2 * i))).collect();
            let mut l = vec![0u8; n];
            limited_lengths(&freqs, max_bits, &mut l);
            assert!(kraft_ok(&l, max_bits), "{freqs:?} -> {l:?}");
            assert_eq!(cost(&freqs, &l), brute_force_cost(&freqs, max_bits), "{freqs:?} -> {l:?}");
        }
    }

    #[test]
    fn package_merge_matches_huffman_cost_when_unrestricted() {
        let mut s = 7u64;
        for _ in 0..300 {
            let n = 2 + (lcg(&mut s) % 100) as usize;
            let mut leaves: Vec<(u32, u16)> = (0..n).map(|i| (1 + lcg(&mut s) % 5000, i as u16)).collect();
            leaves.sort_unstable();
            let freqs: Vec<u32> = {
                let mut f = vec![0u32; n];
                for &(w, sym) in &leaves {
                    f[usize::from(sym)] = w;
                }
                f
            };
            let mut a = vec![0u8; n];
            let mut b = vec![0u8; n];
            assert!(huffman_sorted(&leaves, 15, &mut a));
            package_merge(&leaves, 15, &mut b);
            assert_eq!(cost(&freqs, &a), cost(&freqs, &b));
            assert!(kraft_ok(&a, 15) && kraft_ok(&b, 15));
        }
    }

    #[test]
    fn fibonacci_weights_respect_limit() {
        // Fibonacci frequencies give the deepest unlimited Huffman trees.
        let mut f = vec![1u32, 1];
        while f.len() < 30 {
            let k = f.len();
            f.push(f[k - 1] + f[k - 2]);
        }
        let unlimited = huffman_lengths(&f);
        assert!(*unlimited.iter().max().unwrap() > 15);
        let mut l = vec![0u8; f.len()];
        limited_lengths(&f, 15, &mut l);
        assert!(kraft_ok(&l, 15));
        assert_eq!(*l.iter().max().unwrap(), 15);
        let mut l7 = vec![0u8; 19];
        limited_lengths(&f[..19], 7, &mut l7);
        assert!(kraft_ok(&l7, 7));
    }

    #[test]
    fn canonical_codes_match_rfc_example() {
        // RFC 1951 3.2.2 example: lengths (3, 3, 3, 3, 3, 2, 4, 4) for A..H.
        let lengths = [3u8, 3, 3, 3, 3, 2, 4, 4];
        let mut codes = [0u16; 8];
        canonical_codes(&lengths, &mut codes);
        let expected = [0b010u16, 0b011, 0b100, 0b101, 0b110, 0b00, 0b1110, 0b1111];
        for i in 0..8 {
            assert_eq!(codes[i], reverse_bits(expected[i], u32::from(lengths[i])), "symbol {i}");
        }
    }
}
