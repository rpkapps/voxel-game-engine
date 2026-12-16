//! ADR 0020 §2: the "N2" index order inside a brick (voxels) and inside a chunk (bricks).
//!
//! For local coordinates (x, y, z) in 0..8:
//! `n2(x, y, z) = block * 64 + x4 + 4 * z4 + 16 * y4`, with `block = bx + 2 * bz + 4 * by`,
//! `bx = x >> 2`, `x4 = x & 3` (same for y and z). Within a 4³ block the order is x, then z, then
//! y; the block order uses the same axis order. N2 is **not** Morton order, and it is not
//! `vx_core::Bits512`'s linear `x + 8y + 64z` layout, which this crate never uses.
//!
//! Word `w` of an N2 bit mask (`[u64; 8]`) is exactly 4³ block `w`.

/// The N2 index (0..512) of local coordinates `(x, y, z)`, each in 0..8.
#[inline]
pub const fn n2(x: usize, y: usize, z: usize) -> usize {
    debug_assert!(x < 8 && y < 8 && z < 8);
    let block = (x >> 2) + 2 * (z >> 2) + 4 * (y >> 2);
    block * 64 + (x & 3) + 4 * (z & 3) + 16 * (y & 3)
}

/// The inverse of [`n2`]: local `[x, y, z]` of N2 index `i` (0..512).
#[inline]
pub const fn n2_inv(i: usize) -> [usize; 3] {
    debug_assert!(i < 512);
    let block = i >> 6;
    let r = i & 63;
    let x = ((block & 1) << 2) | (r & 3);
    let z = (((block >> 1) & 1) << 2) | ((r >> 2) & 3);
    let y = (((block >> 2) & 1) << 2) | ((r >> 4) & 3);
    [x, y, z]
}

/// N2 bit masks of the six face layers of a brick (or chunk), in the face order of the chunk
/// AADF: +x, −x, +y, −y, +z, −z. Mask f has a bit for every local cell whose coordinate on the
/// face's axis is 7 (positive face) or 0 (negative face).
pub const FACE_LAYER_MASKS: [[u64; 8]; 6] = face_layer_masks();

const fn face_layer_masks() -> [[u64; 8]; 6] {
    let mut out = [[0u64; 8]; 6];
    let mut i = 0;
    while i < 512 {
        let c = n2_inv(i);
        let mut f = 0;
        while f < 6 {
            let axis = f / 2;
            let want = if f % 2 == 0 { 7 } else { 0 };
            if c[axis] == want {
                out[f][i >> 6] |= 1u64 << (i & 63);
            }
            f += 1;
        }
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn n2_exhaustive_bijection_and_inverse() {
        let mut seen = [false; 512];
        for z in 0..8 {
            for y in 0..8 {
                for x in 0..8 {
                    let i = n2(x, y, z);
                    assert!(i < 512);
                    assert!(!seen[i], "n2 not injective at {x},{y},{z}");
                    seen[i] = true;
                    assert_eq!(n2_inv(i), [x, y, z]);
                    // Formula, written out independently.
                    let (bx, by, bz) = (x / 4, y / 4, z / 4);
                    let (x4, y4, z4) = (x % 4, y % 4, z % 4);
                    assert_eq!(i, (bx + 2 * bz + 4 * by) * 64 + x4 + 4 * z4 + 16 * y4);
                }
            }
        }
        assert!(seen.iter().all(|&s| s));
        for i in 0..512 {
            let [x, y, z] = n2_inv(i);
            assert_eq!(n2(x, y, z), i);
        }
    }

    #[test]
    fn n2_blocks_are_contiguous_and_ordered() {
        // Every block's 64 indices are one u64 word, ordered x, then z, then y inside the block.
        for block in 0..8 {
            let (bx, bz, by) = (block & 1, (block >> 1) & 1, (block >> 2) & 1);
            let mut expected = block * 64;
            for y4 in 0..4 {
                for z4 in 0..4 {
                    for x4 in 0..4 {
                        assert_eq!(n2(bx * 4 + x4, by * 4 + y4, bz * 4 + z4), expected);
                        expected += 1;
                    }
                }
            }
        }
    }

    #[test]
    fn n2_literal_values() {
        assert_eq!(n2(0, 0, 0), 0);
        assert_eq!(n2(1, 0, 0), 1);
        assert_eq!(n2(3, 0, 0), 3);
        assert_eq!(n2(0, 0, 1), 4);
        assert_eq!(n2(0, 1, 0), 16);
        assert_eq!(n2(4, 0, 0), 64);
        assert_eq!(n2(0, 0, 4), 128);
        assert_eq!(n2(0, 4, 0), 256);
        assert_eq!(n2(7, 7, 7), 511);
        assert_eq!(n2(5, 6, 3), (1 + 4) * 64 + 1 + 4 * 3 + 16 * 2);
    }

    #[test]
    fn face_layer_masks_match_coordinates() {
        for (f, mask) in FACE_LAYER_MASKS.iter().enumerate() {
            let mut count = 0;
            for i in 0..512 {
                let c = n2_inv(i);
                let bit = (mask[i >> 6] >> (i & 63)) & 1 == 1;
                let want = c[f / 2] == if f % 2 == 0 { 7 } else { 0 };
                assert_eq!(bit, want);
                count += bit as u32;
            }
            assert_eq!(count, 64);
        }
    }
}
