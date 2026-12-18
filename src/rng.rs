//! Stateless randomness.
//!
//! The simulation never draws from a shared generator. Every random choice is a
//! pure function of (world seed, tick, voxel index), so the outcome does not
//! depend on how many voxels were visited before, which chunks were skipped, or
//! (later) which thread did the work.

/// SplitMix64 finaliser: a fast, well-mixed 64-bit hash.
pub fn mix64(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Random bits for one voxel in one tick.
pub fn cell_bits(seed: u64, tick: u64, index: usize) -> u64 {
    mix64(seed ^ mix64(tick ^ mix64(index as u64)))
}

/// A fixed per-voxel value in [0, 1) for colour grain (does not change over time).
pub fn grain(x: usize, y: usize, z: usize) -> f32 {
    let h = mix64(((x as u64) << 42) ^ ((y as u64) << 21) ^ z as u64);
    (h >> 40) as f32 / (1u64 << 24) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_inputs_same_bits() {
        assert_eq!(cell_bits(7, 3, 99), cell_bits(7, 3, 99));
        assert_ne!(cell_bits(7, 3, 99), cell_bits(7, 4, 99));
        assert_ne!(cell_bits(7, 3, 99), cell_bits(8, 3, 99));
    }

    #[test]
    fn low_bits_are_balanced() {
        let mut counts = [0u32; 4];
        for i in 0..40_000 {
            counts[(cell_bits(1, 2, i) % 4) as usize] += 1;
        }
        for c in counts {
            assert!((9_000..11_000).contains(&c), "{counts:?}");
        }
    }

    #[test]
    fn grain_in_unit_range() {
        for i in 0..1000 {
            let g = grain(i, i * 3, i * 7);
            assert!((0.0..1.0).contains(&g));
        }
    }
}
