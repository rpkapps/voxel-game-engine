//! ADR 0020 §9: the LOD rule (ADR 0005 §4) as a pure function over 8 children.
//!
//! A parent voxel is occupied iff at least 2 of its 8 children are non-empty. Its material is the
//! most frequent material among the non-empty children; a tie goes to the smallest `MaterialId`.
//! M1 stores no LOD > 0 data; storing it comes with `vx-world` (M2).

use crate::key::MaterialId;

/// The parent of 8 child voxels (any order): 0 if fewer than 2 are non-empty, else the most
/// frequent non-empty material, ties to the smallest id.
pub fn lod_parent(children: [MaterialId; 8]) -> MaterialId {
    let mut v = children;
    v.sort_unstable();
    let first_nonempty = v.iter().position(|&m| m != 0).unwrap_or(8);
    if 8 - first_nonempty < 2 {
        return 0;
    }
    // Runs of equal materials in ascending order; a strictly larger run wins, so ties keep the
    // smaller material.
    let (mut best, mut best_n) = (0, 0);
    let mut i = first_nonempty;
    while i < 8 {
        let m = v[i];
        let mut j = i;
        while j < 8 && v[j] == m {
            j += 1;
        }
        if j - i > best_n {
            best = m;
            best_n = j - i;
        }
        i = j;
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    /// Naive reference written from the rule's text.
    fn naive(children: [MaterialId; 8]) -> MaterialId {
        let nonempty: Vec<MaterialId> = children.iter().copied().filter(|&m| m != 0).collect();
        if nonempty.len() < 2 {
            return 0;
        }
        let mut freq: BTreeMap<MaterialId, usize> = BTreeMap::new();
        for m in nonempty {
            *freq.entry(m).or_default() += 1;
        }
        let max = *freq.values().max().unwrap();
        // BTreeMap iterates ascending: the first material with the maximal count is the smallest.
        *freq.iter().find(|&(_, &n)| n == max).unwrap().0
    }

    #[test]
    fn exhaustive_occupancy_patterns_with_materials_1_2_3() {
        // Every one of the 2^8 occupancy patterns, and for each every assignment of materials
        // from {1, 2, 3} to its non-empty children: sum over k of C(8, k) 3^k = 4^8 = 65,536 cases.
        let mut cases = 0u32;
        for pattern in 0u32..256 {
            let slots: Vec<usize> = (0..8).filter(|&c| pattern >> c & 1 == 1).collect();
            let combos = 3u32.pow(slots.len() as u32);
            for code in 0..combos {
                let mut children = [0u16; 8];
                let mut c = code;
                for &s in &slots {
                    children[s] = (c % 3 + 1) as u16;
                    c /= 3;
                }
                let got = lod_parent(children);
                assert_eq!(got, naive(children), "{children:?}");
                assert_eq!(got != 0, slots.len() >= 2);
                cases += 1;
            }
        }
        assert_eq!(cases, 65_536);
    }

    #[test]
    fn tie_goes_to_smallest_and_large_ids() {
        assert_eq!(lod_parent([0, 0, 0, 0, 0, 0, 0, 7]), 0);
        assert_eq!(lod_parent([0, 0, 0, 0, 0, 0, 9, 7]), 7);
        assert_eq!(lod_parent([5, 5, 9, 9, 0, 0, 0, 0]), 5);
        assert_eq!(lod_parent([9, 9, 9, 5, 5, 0, 0, 0]), 9);
        assert_eq!(lod_parent([u16::MAX, u16::MAX, 1, 0, 0, 0, 0, 0]), u16::MAX);
        assert_eq!(lod_parent([u16::MAX, 2, 1, 3, 4, 5, 6, 7]), 1);
    }
}
