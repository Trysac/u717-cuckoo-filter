//! Integration tests for the cuckoo filter public API.

use proptest::prelude::*;
use std::collections::HashMap;

use cuckoo_filter::{BuildError, CuckooFilter, DecodeError, InsertError};

#[test]
fn crate_is_no_std_uses_alloc_and_forbids_unsafe() {
    let lib = include_str!("../src/lib.rs");
    assert!(lib.contains("#![no_std]"), "crate must be #![no_std]");
    assert!(lib.contains("extern crate alloc;"), "crate must use alloc");
    assert!(
        lib.contains("#![forbid(unsafe_code)]"),
        "crate must forbid unsafe code"
    );
}

#[test]
fn builder_accepts_valid_parameters() {
    let mut filter = CuckooFilter::builder(1000)
        .false_positive_rate(0.01)
        .seed(42)
        .build()
        .unwrap();
    assert_eq!(filter.insert(b""), Ok(())); // Empty key is valid.
    assert!(filter.contains(b""));
}

#[test]
fn builder_rejects_invalid_rate() {
    let result = CuckooFilter::builder(100).false_positive_rate(0.0).build();
    assert_eq!(result, Err(BuildError::InvalidRate));
    let result = CuckooFilter::builder(100).false_positive_rate(1.0).build();
    assert_eq!(result, Err(BuildError::InvalidRate));
}

#[test]
fn builder_rejects_zero_capacity() {
    let result = CuckooFilter::builder(0).build();
    assert_eq!(result, Err(BuildError::ZeroCapacity));
}

#[test]
fn insert_contains_remove_basic() {
    let mut filter = CuckooFilter::builder(10)
        .false_positive_rate(0.01)
        .seed(42)
        .build()
        .unwrap();
    assert_eq!(filter.insert(b"a"), Ok(()));
    assert!(filter.contains(b"a"));
    assert!(filter.remove(b"a"));
    assert!(!filter.contains(b"a"));
    assert!(!filter.remove(b"a"));
}

#[test]
fn no_false_negatives_for_capacity() {
    let mut filter = CuckooFilter::builder(1000)
        .false_positive_rate(0.01)
        .seed(42)
        .build()
        .unwrap();
    for i in 0..1000u64 {
        let key = i.to_le_bytes();
        assert_eq!(filter.insert(&key), Ok(()), "insertion failed for {i}");
    }
    for i in 0..1000u64 {
        let key = i.to_le_bytes();
        assert!(filter.contains(&key), "false negative for {i}");
    }
}

#[test]
fn false_positive_rate_within_bound() {
    let mut filter = CuckooFilter::builder(1000)
        .false_positive_rate(0.01)
        .seed(42)
        .build()
        .unwrap();
    for i in 0..1000u64 {
        let key = i.to_le_bytes();
        filter.insert(&key).unwrap();
    }
    let mut false_positives = 0;
    for i in 1000..101_000u64 {
        let key = i.to_le_bytes();
        if filter.contains(&key) {
            false_positives += 1;
        }
    }
    assert!(
        false_positives <= 1500,
        "too many false positives: {false_positives}"
    );
}

#[test]
fn full_filter_returns_full() {
    let mut filter = CuckooFilter::builder(1)
        .false_positive_rate(0.01)
        .seed(42)
        .build()
        .unwrap();
    // Fill all 4 slots of the only bucket.
    for i in 0..4u64 {
        let key = i.to_le_bytes();
        filter.insert(&key).unwrap();
    }
    // The 5th insertion must fail after evictions.
    let key = 42u64.to_le_bytes();
    assert_eq!(filter.insert(&key), Err(InsertError::Full));
    // All previously inserted keys must still be present.
    for i in 0..4u64 {
        let key = i.to_le_bytes();
        assert!(filter.contains(&key), "key {i} lost");
    }
}

#[test]
fn serialization_roundtrip_and_truncation() {
    let mut filter = CuckooFilter::builder(10)
        .false_positive_rate(0.01)
        .seed(42)
        .build()
        .unwrap();
    filter.insert(b"hello").unwrap();
    filter.insert(b"world").unwrap();
    let bytes = filter.to_bytes();
    let restored = CuckooFilter::from_bytes(&bytes).unwrap();
    assert!(restored.contains(b"hello"));
    assert!(restored.contains(b"world"));
    assert_eq!(restored.to_bytes(), bytes);

    // Truncated.
    let truncated = &bytes[..bytes.len() - 1];
    assert_eq!(
        CuckooFilter::from_bytes(truncated),
        Err(DecodeError::Truncated)
    );
}

/// With high rates the fingerprints are short, so every one of them must still reach the
/// whole table; small tables must give every key two different buckets.
#[test]
fn capacity_is_reached_for_every_size_rate_and_seed() {
    for rate in [0.9, 0.5, 0.1, 0.01] {
        for capacity in [1u64, 2, 3, 4, 5, 7, 14, 28, 100, 460, 921, 7372, 58982] {
            for seed in 0..5 {
                let mut filter = CuckooFilter::builder(usize::try_from(capacity).unwrap())
                    .false_positive_rate(rate)
                    .seed(seed)
                    .build()
                    .unwrap();
                for i in 0..capacity {
                    assert_eq!(
                        filter.insert(&i.to_le_bytes()),
                        Ok(()),
                        "key {i} of {capacity}, rate {rate}, seed {seed}"
                    );
                }
            }
        }
    }
}

#[test]
fn builder_rejects_what_it_cannot_keep() {
    let rate = |rate| CuckooFilter::builder(10).false_positive_rate(rate).build();
    assert_eq!(rate(1e-10), Err(BuildError::InvalidRate));
    assert_eq!(rate(f64::NAN), Err(BuildError::InvalidRate));
    assert!(rate(2e-9).is_ok());
    assert_eq!(
        CuckooFilter::builder(usize::MAX).build(),
        Err(BuildError::CapacityTooLarge)
    );
}

/// Byte 5 holds the fingerprint bits, bytes 7 to 10 the bucket count and 19 on the slots.
#[test]
fn decoding_rejects_tables_the_filter_cannot_have_written() {
    let bytes = CuckooFilter::builder(10).build().unwrap().to_bytes();
    assert_eq!(bytes[7..11], [0, 0, 0, 4]);

    let mut three_buckets = bytes[..bytes.len() - 16].to_vec();
    three_buckets[10] = 3;
    assert_eq!(
        CuckooFilter::from_bytes(&three_buckets),
        Err(DecodeError::InvalidBucketCount)
    );

    let mut wide = bytes;
    wide[19] = 0xff;
    assert_eq!(
        CuckooFilter::from_bytes(&wide),
        Err(DecodeError::InvalidFingerprint)
    );
}

#[test]
fn ninth_copy_of_a_key_returns_full() {
    let mut filter = CuckooFilter::builder(1000).build().unwrap();
    for _ in 0..8 {
        assert_eq!(filter.insert(b"same"), Ok(()));
    }
    assert_eq!(filter.insert(b"same"), Err(InsertError::Full));
}

/// A counted map: the simple correct version (reference model) of the multiset of
/// inserted keys. It counts how many times each key was inserted so removals are exact.
#[derive(Debug, Default)]
struct CountedMap {
    counts: HashMap<Vec<u8>, usize>,
}

impl CountedMap {
    fn insert(&mut self, key: &[u8]) {
        *self.counts.entry(key.to_vec()).or_insert(0) += 1;
    }

    fn remove(&mut self, key: &[u8]) -> bool {
        let Some(count) = self.counts.get_mut(key) else {
            return false;
        };
        *count -= 1;
        if *count == 0 {
            self.counts.remove(key);
        }
        true
    }

    fn contains(&self, key: &[u8]) -> bool {
        self.counts.contains_key(key)
    }

    fn keys(&self) -> impl Iterator<Item = &Vec<u8>> {
        self.counts.keys()
    }
}

#[test]
fn random_insert_remove_matches_counted_map_reference_model() {
    let mut filter = CuckooFilter::builder(1000)
        .false_positive_rate(0.000_001)
        .seed(12345)
        .build()
        .unwrap();
    let mut reference = CountedMap::default();
    let mut state = 0x9e37_79b9_7f4a_7c15u64;
    for _ in 0..1000 {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        let key = ((state >> 8) % 200).to_le_bytes();
        match state % 3 {
            0 => {
                filter.insert(&key).unwrap();
                reference.insert(&key);
            }
            1 => {
                if reference.contains(&key) {
                    assert!(filter.contains(&key), "false negative for key {key:?}");
                }
            }
            _ => {
                if reference.remove(&key) {
                    assert!(
                        filter.remove(&key),
                        "removal failed for present key {key:?}"
                    );
                }
            }
        }
    }
    // Every key of the simple correct version must still be found: 0 false negatives.
    for key in reference.keys() {
        assert!(filter.contains(key), "false negative for key {key:?}");
    }
}

proptest! {
    #[test]
    fn property_random_ops_against_counted_map_model_no_false_negatives(
        mut ops in proptest::collection::vec(any::<(u8, u64)>(), 0..200)
    ) {
        let mut filter = CuckooFilter::builder(1000)
            .false_positive_rate(0.000_001)
            .seed(12345)
            .build()
            .unwrap();
        let mut reference = CountedMap::default();

        for (op, key) in ops.drain(..) {
            let key_bytes = key.to_le_bytes();
            match op % 3 {
                0 => {
                    filter.insert(&key_bytes).unwrap();
                    reference.insert(&key_bytes);
                }
                1 => {
                    if reference.contains(&key_bytes) {
                        prop_assert!(
                            filter.contains(&key_bytes),
                            "false negative for key {key}"
                        );
                    }
                }
                _ => {
                    if reference.remove(&key_bytes) {
                        prop_assert!(
                            filter.remove(&key_bytes),
                            "removal failed for present key {key}"
                        );
                    }
                }
            }
        }

        for key in reference.keys() {
            prop_assert!(
                filter.contains(key),
                "false negative for key {key:?}"
            );
        }
    }
}
