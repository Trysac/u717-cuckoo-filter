//! Deterministic hashing utilities for the cuckoo filter.

/// Finalize a 64-bit hash with a strong avalanche mixer.
pub(crate) fn mix64(mut x: u64) -> u64 {
    x ^= x >> 30;
    x = x.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x ^= x >> 27;
    x = x.wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^= x >> 31;
    x
}

/// Hash a byte slice into a `u64` using FNV-1a with a seed.
///
/// The seed is combined with the initial offset basis to provide per-filter determinism.
#[must_use]
pub(crate) fn hash_bytes(data: &[u8], seed: u64) -> u64 {
    const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
    const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;
    let mut hash = FNV_OFFSET_BASIS ^ seed;
    for &byte in data {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    mix64(hash)
}

/// Hash a byte slice into two independent `u64` values.
///
/// The second value uses a different seed derived from the original seed.
#[must_use]
pub(crate) fn hash_pair(data: &[u8], seed: u64) -> (u64, u64) {
    let h1 = hash_bytes(data, seed);
    let h2 = hash_bytes(data, seed ^ 0x9e37_79b9_7f4a_7c15);
    (h1, h2)
}
