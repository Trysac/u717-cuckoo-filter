//! Cuckoo filter implementation.

use alloc::{vec, vec::Vec};
use core::fmt;

use super::error::{BuildError, DecodeError, InsertError};
use super::hash::{hash_pair, mix64};

const BUCKET_SIZE: usize = 4;
const BUCKET_SIZE_U8: u8 = 4;
const MAX_EVICTIONS: usize = 500;
const EMPTY: u32 = 0; // `compute_fingerprint` never returns 0.
const MAX_BUCKETS: usize = 1 << 28; // 4 GiB of slots; it also fits the `u32` of the serialized header.
const MAGIC: &[u8; 4] = b"CUKF";
const VERSION: u8 = 1;
const MIN_RATE: f64 = 1.0 / 536_870_912.0; // 2 buckets * 4 slots / 2^32 fingerprints.
const HEADER_LEN: usize = 4 + 1 + 1 + 1 + 4 + 8; // magic + version + fingerprint_bits + bucket_size + num_buckets + seed

/// A builder for [`CuckooFilter`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Builder {
    capacity: usize,
    false_positive_rate: f64,
    seed: u64,
}

impl Builder {
    /// Creates a new builder with the given capacity.
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            false_positive_rate: 0.01,
            seed: 0,
        }
    }

    /// Sets the false positive rate (must be strictly between 0.0 and 1.0).
    ///
    /// Fingerprints have at most 32 bits, so the lowest rate a filter can keep is 2^-29
    /// (about 1.9e-9).
    #[must_use]
    pub fn false_positive_rate(mut self, rate: f64) -> Self {
        self.false_positive_rate = rate;
        self
    }

    /// Sets the deterministic seed.
    #[must_use]
    pub fn seed(mut self, seed: u64) -> Self {
        self.seed = seed;
        self
    }

    /// Builds the cuckoo filter.
    ///
    /// # Errors
    ///
    /// Returns [`BuildError::ZeroCapacity`] if `capacity` is 0,
    /// [`BuildError::InvalidRate`] if `false_positive_rate` is not in (0.0, 1.0) or is below
    /// 2^-29, and [`BuildError::CapacityTooLarge`] if the table would need more than 2^28
    /// buckets.
    pub fn build(self) -> Result<CuckooFilter, BuildError> {
        if self.capacity == 0 {
            return Err(BuildError::ZeroCapacity);
        }
        if self.false_positive_rate.is_nan()
            || self.false_positive_rate < MIN_RATE
            || self.false_positive_rate >= 1.0
        {
            return Err(BuildError::InvalidRate);
        }

        let fingerprint_bits = compute_fingerprint_bits(self.false_positive_rate);
        // Leave headroom (about 10% extra slots) so insertions do not saturate the table.
        let scaled = self.capacity.saturating_mul(10);
        let bucket_count = scaled.div_ceil(BUCKET_SIZE * 9);
        if bucket_count > MAX_BUCKETS {
            return Err(BuildError::CapacityTooLarge);
        }
        let num_buckets = bucket_count.next_power_of_two();
        let buckets = vec![[EMPTY; BUCKET_SIZE]; num_buckets];

        Ok(CuckooFilter {
            fingerprint_bits,
            seed: self.seed,
            buckets,
        })
    }
}

/// A cuckoo filter with deletion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CuckooFilter {
    fingerprint_bits: u8,
    seed: u64,
    buckets: Vec<[u32; BUCKET_SIZE]>,
}

impl CuckooFilter {
    /// Returns a builder for the filter.
    #[must_use]
    pub fn builder(capacity: usize) -> Builder {
        Builder::new(capacity)
    }

    /// Inserts a key into the filter.
    ///
    /// # Errors
    ///
    /// Returns [`InsertError::Full`] if the filter is full and no free slot was found
    /// after the maximum number of evictions.
    pub fn insert(&mut self, key: &[u8]) -> Result<(), InsertError> {
        let (fingerprint, idx1, idx2) = self.locate(key);

        // Try to insert directly into an empty slot.
        if self.place(idx1, fingerprint) || self.place(idx2, fingerprint) {
            return Ok(());
        }

        // Cuckoo eviction, recording every write so a failure can be rolled back.
        let mut changes: Vec<(usize, usize, u32)> = Vec::new();
        let mut current_fingerprint = fingerprint;
        let mut current_idx = idx1;
        let mut rng_state = mix64(self.seed ^ u64::from(fingerprint)) | 1;

        for _ in 0..MAX_EVICTIONS {
            rng_state = xorshift64(rng_state);
            let slot = low_bits(rng_state, BUCKET_SIZE);
            let evicted = self.buckets[current_idx][slot];
            changes.push((current_idx, slot, evicted));
            self.buckets[current_idx][slot] = current_fingerprint;
            current_fingerprint = evicted;
            current_idx = self.alternate(current_idx, current_fingerprint);
            // Check if the alternate bucket has space.
            if self.place(current_idx, current_fingerprint) {
                return Ok(());
            }
        }

        // Restore the previous state so no already inserted key is lost.
        for (bucket, slot, previous) in changes.into_iter().rev() {
            self.buckets[bucket][slot] = previous;
        }
        Err(InsertError::Full)
    }

    /// Returns `true` if the key is present in the filter (possibly a false positive).
    #[must_use]
    pub fn contains(&self, key: &[u8]) -> bool {
        let (fingerprint, idx1, idx2) = self.locate(key);
        self.buckets[idx1].contains(&fingerprint) || self.buckets[idx2].contains(&fingerprint)
    }

    /// Removes one instance of the key from the filter.
    ///
    /// Returns `true` if a fingerprint was removed, `false` otherwise.
    #[must_use]
    pub fn remove(&mut self, key: &[u8]) -> bool {
        let (fingerprint, idx1, idx2) = self.locate(key);
        for idx in [idx1, idx2] {
            if let Some(slot) = self.buckets[idx].iter_mut().find(|s| **s == fingerprint) {
                *slot = EMPTY;
                return true;
            }
        }
        false
    }

    /// Serializes the filter into a byte vector.
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(HEADER_LEN + self.buckets.len() * BUCKET_SIZE * 4);
        bytes.extend_from_slice(MAGIC);
        bytes.push(VERSION);
        bytes.push(self.fingerprint_bits);
        bytes.push(BUCKET_SIZE_U8);
        let num_buckets = u32::try_from(self.buckets.len()).unwrap_or(u32::MAX);
        bytes.extend_from_slice(&num_buckets.to_be_bytes());
        bytes.extend_from_slice(&self.seed.to_be_bytes());
        for bucket in &self.buckets {
            for slot in bucket {
                bytes.extend_from_slice(&slot.to_be_bytes());
            }
        }
        bytes
    }

    /// Deserializes a filter from bytes produced by [`CuckooFilter::to_bytes`].
    ///
    /// # Errors
    ///
    /// Returns a [`DecodeError`] if the input is malformed.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, DecodeError> {
        if bytes.len() < HEADER_LEN {
            return Err(DecodeError::Truncated);
        }
        if &bytes[0..4] != MAGIC {
            return Err(DecodeError::InvalidMagic);
        }
        if bytes[4] != VERSION {
            return Err(DecodeError::UnsupportedVersion);
        }
        let fingerprint_bits = bytes[5];
        if !(1..=32).contains(&fingerprint_bits) {
            return Err(DecodeError::InvalidFingerprintBits);
        }
        let bucket_size = usize::from(bytes[6]);
        if bucket_size != BUCKET_SIZE {
            return Err(DecodeError::InvalidBucketSize);
        }
        let num_buckets_u32 = u32::from_be_bytes([bytes[7], bytes[8], bytes[9], bytes[10]]);
        let num_buckets = usize::try_from(num_buckets_u32).unwrap_or(0);
        // The two buckets of a key find each other only when the count is a power of two.
        if !num_buckets.is_power_of_two() || num_buckets > MAX_BUCKETS {
            return Err(DecodeError::InvalidBucketCount);
        }
        let seed = u64::from_be_bytes([
            bytes[11], bytes[12], bytes[13], bytes[14], bytes[15], bytes[16], bytes[17], bytes[18],
        ]);

        // A length that does not fit `usize` is longer than any input can be.
        let expected_len = num_buckets
            .checked_mul(BUCKET_SIZE * 4)
            .and_then(|data| data.checked_add(HEADER_LEN))
            .ok_or(DecodeError::Truncated)?;
        if bytes.len() < expected_len {
            return Err(DecodeError::Truncated);
        }
        if bytes.len() > expected_len {
            return Err(DecodeError::InvalidDataLength);
        }

        let mut buckets = vec![[EMPTY; BUCKET_SIZE]; num_buckets];
        let mask = fingerprint_mask(fingerprint_bits);
        let mut offset = HEADER_LEN;
        for bucket in &mut buckets {
            for slot in bucket.iter_mut() {
                let value = u32::from_be_bytes([
                    bytes[offset],
                    bytes[offset + 1],
                    bytes[offset + 2],
                    bytes[offset + 3],
                ]);
                offset += 4;
                if value > mask {
                    return Err(DecodeError::InvalidFingerprint);
                }
                *slot = value;
            }
        }

        Ok(Self {
            fingerprint_bits,
            seed,
            buckets,
        })
    }

    /// Returns the fingerprint of a key and its two buckets.
    fn locate(&self, key: &[u8]) -> (u32, usize, usize) {
        let (h1, h2) = hash_pair(key, self.seed);
        let fingerprint = self.compute_fingerprint(h2);
        let idx1 = low_bits(h1, self.buckets.len());
        (fingerprint, idx1, self.alternate(idx1, fingerprint))
    }

    /// Returns the other bucket of a fingerprint. Applying it twice gives the first bucket.
    ///
    /// The fingerprint is hashed so that short fingerprints reach the whole table, and the
    /// lowest bit is set so that the two buckets differ whenever there is more than one.
    fn alternate(&self, idx: usize, fingerprint: u32) -> usize {
        idx ^ low_bits(mix64(u64::from(fingerprint)) | 1, self.buckets.len())
    }

    /// Writes a fingerprint in a free slot of the bucket, if there is one.
    fn place(&mut self, idx: usize, fingerprint: u32) -> bool {
        let free = self.buckets[idx].iter_mut().find(|slot| **slot == EMPTY);
        if let Some(slot) = free {
            *slot = fingerprint;
            return true;
        }
        false
    }

    fn compute_fingerprint(&self, hash: u64) -> u32 {
        let mask = fingerprint_mask(self.fingerprint_bits);
        let fp = u32::try_from(hash & u64::from(mask)).unwrap_or(0);
        if fp == 0 { 1 } else { fp }
    }
}

impl fmt::Display for CuckooFilter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let bits = self.fingerprint_bits;
        let buckets = self.buckets.len();
        let seed = self.seed;
        write!(
            f,
            "CuckooFilter {{ fingerprint_bits: {bits}, buckets: {buckets}, seed: {seed} }}"
        )
    }
}

fn compute_fingerprint_bits(rate: f64) -> u8 {
    let target = 2.0 * f64::from(BUCKET_SIZE_U8) / rate;
    let mut bits = 1u8;
    let mut power = 2.0_f64;
    while bits < 32 && power < target {
        power *= 2.0;
        bits += 1;
    }
    bits
}

fn fingerprint_mask(bits: u8) -> u32 {
    u32::MAX >> (32 - bits)
}

/// Reduces a hash to an index below `len`, a power of two that fits 32 bits.
///
/// The mask is applied before the conversion, so 32-bit and 64-bit targets agree.
fn low_bits(hash: u64, len: usize) -> usize {
    let mask = u64::try_from(len - 1).unwrap_or(0);
    usize::try_from(hash & mask).unwrap_or(0)
}

fn xorshift64(mut x: u64) -> u64 {
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    x
}
