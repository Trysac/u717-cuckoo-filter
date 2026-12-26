# Architecture

This document describes the design of the cuckoo filter crate.

## Overview

The crate implements a cuckoo filter: each key is hashed to a fingerprint and two candidate buckets. Insertion tries to place the fingerprint in either bucket. If both are full, it evicts an existing fingerprint and relocates it to its alternate bucket, repeating up to 500 times. Every write during eviction is recorded and restored in reverse order if insertion fails, so an `InsertError::Full` does not lose previously inserted keys.

## Key decisions

- **`no_std` with `alloc`:** the crate is `#![no_std]` and uses `alloc::vec::Vec` for storage. It forbids unsafe code with `#![forbid(unsafe_code)]`.
- **Deterministic hashing:** a `u64` seed passed to the builder is mixed into the hash function. The same seed and operations produce the same `to_bytes()` output.
- **Fixed bucket size:** each bucket holds exactly 4 fingerprints (`u32` slots). This simplifies serialization and keeps memory overhead predictable.
- **Fingerprint size:** `compute_fingerprint_bits` derives the bit count from the false-positive rate using `ceil(log2(2 * bucket_size / rate))`, bounded to `1..=32` bits.
- **Fingerprint value:** a fingerprint is never 0; 0 marks an empty slot.
- **Alternate bucket:** `alternate(idx, fingerprint)` is `idx ^ low_bits(mix64(fingerprint) | 1, bucket_count)`. Applying it twice returns the original bucket, and the lowest bit is set so the two buckets differ whenever there is more than one bucket.
- **Maximum evictions:** a hard limit of 500 evictions prevents unbounded insertion loops. If no free slot is found after 500 evictions, insertion returns `InsertError::Full` after restoring the table.
- **Capacity:** `Builder::build` computes `ceil(capacity * 10 / 36)` buckets, rejects that count if it exceeds `2^28`, then rounds up to a power of two. A capacity of 0 returns `BuildError::ZeroCapacity`.
- **Serialization format:** a 19-byte header contains magic `CUKF`, version 1, fingerprint bits, bucket size 4, bucket count as `u32` big-endian, and seed as `u64` big-endian. It is followed by 4-byte big-endian slots.

## Hash function

`hash_bytes` uses seeded FNV-1a and finishes with `mix64`, a 64-bit avalanche mixer. `hash_pair` produces two independent `u64` values by hashing with `seed` and `seed ^ 0x9e37_79b9_7f4a_7c15`. The first hash selects the first bucket; the second hash produces the fingerprint. This has no external dependencies and is not intended to resist chosen-key collisions.

## Testing strategy

The repository has one integration test file, `tests/api.rs`, which exercises the public API. It includes a fixed-seed random test and a `proptest!` property test that compare insert/remove sequences against a `CountedMap` reference model and assert zero false negatives. There are no `#[cfg(test)]` unit tests in `src/`. The full gate command is `cargo run --locked --manifest-path scripts/check/Cargo.toml`.

## Future improvements

The crate does not implement variable bucket sizes, automatic growth, concurrent use or chosen-key-resistant hashing; concurrent use, automatic growth and chosen-key-resistant hashing are out of scope.
