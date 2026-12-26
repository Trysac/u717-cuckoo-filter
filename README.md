# cuckoo-filter

A `no_std` cuckoo filter for Rust with deletion, a configurable false-positive rate and a deterministic seed.

A Bloom filter cannot delete entries. A cuckoo filter can delete and uses less memory at low error rates. This crate is `#![no_std]` with `alloc`, forbids unsafe code, and lets the caller choose the false-positive rate at build time. It never reports a false negative: if a key was inserted and not removed, `contains` returns `true`. False positives occur with probability bounded by the configured rate.

Security notes and the threat model are in [docs/SECURITY.md](docs/SECURITY.md).

## Features

- `#![no_std]` with `extern crate alloc`; `#![forbid(unsafe_code)]`.
- `CuckooFilter::builder(capacity)` returns a `Builder` with `false_positive_rate(rate)` (default `0.01`) and `seed(seed)` (default `0`). `build()` returns `Result<CuckooFilter, BuildError>`.
- `insert(&mut self, key: &[u8]) -> Result<(), InsertError>` inserts one copy. A key has at most 8 slots when the table has more than one bucket (two buckets of 4 slots); a one-bucket filter holds 4. An insertion that cannot find a free slot after 500 evictions returns `Err(InsertError::Full)` and restores the table to its previous state.
- `contains(&self, key: &[u8]) -> bool` checks for a fingerprint.
- `remove(&mut self, key: &[u8]) -> bool` removes one matching fingerprint and returns whether one was removed.
- `to_bytes(&self) -> Vec<u8>` serializes to a header (`CUKF`, version 1, fingerprint bits, bucket size 4, bucket count as `u32` big-endian, seed as `u64` big-endian) followed by 4-byte big-endian slots. `from_bytes(&[u8]) -> Result<CuckooFilter, DecodeError>` validates and restores it.
- Build errors: `BuildError::ZeroCapacity` for capacity 0; `BuildError::InvalidRate` for a rate that is NaN, not in `(0.0, 1.0)`, or below `2^-29`; `BuildError::CapacityTooLarge` when more than `2^28` buckets would be needed.
- Decode errors: `DecodeError::Truncated`, `InvalidMagic`, `UnsupportedVersion`, `InvalidFingerprintBits`, `InvalidBucketSize`, `InvalidBucketCount`, `InvalidDataLength`, `InvalidFingerprint`.
- Limits: bucket size 4, at most `2^28` buckets, 500 evictions per insertion, fingerprint bits in `1..=32`, minimum rate `2^-29` (about `1.9e-9`).

## Why not a Bloom filter

A Bloom filter cannot delete entries. This cuckoo filter supports deletion with `remove` and uses less memory at low false-positive rates. Deletion has a documented hazard: removing a key that was never inserted can remove another key because fingerprints collide.

## Installation

The package is not published to crates.io. Add it from the repository in `Cargo.toml`:

```toml
[dependencies]
trysac-cuckoo-filter = { git = "https://github.com/Trysac/u717-cuckoo-filter" }
```

Or use a path dependency after cloning:

```toml
[dependencies]
trysac-cuckoo-filter = { path = "../cuckoo-filter" }
```

## Usage

```rust
use cuckoo_filter::CuckooFilter;

fn main() {
    let mut filter = CuckooFilter::builder(1000).false_positive_rate(0.01).seed(42).build().unwrap();
    filter.insert(b"hello").unwrap();
    assert!(filter.contains(b"hello"));
    assert!(filter.remove(b"hello"));
}
```

## How to verify

Run all gates locally:

```bash
cargo run --locked --manifest-path scripts/check/Cargo.toml
```

Run the integration and property tests directly:

```bash
cargo test
```

## Caveats

- **Deletion hazard:** Removing a key that was never inserted can remove another key due to fingerprint collisions. Only delete keys you have previously inserted.
- **Memory:** each slot takes 4 bytes in memory and in `to_bytes()`, whatever the rate. A table has 4 slots per bucket and a power-of-two number of buckets; the builder leaves about 10% extra slots before rounding up to a power of two.
- **Repeated keys:** with more than one bucket, a key has room for 8 copies at most (two buckets of 4 slots); a one-bucket filter holds 4. One more returns `InsertError::Full`.
- **Lowest rate:** `2^-29` (about `1.9e-9`); a lower rate returns `BuildError::InvalidRate`.
- **No automatic growth:** capacity is fixed at build time. Inserting more than expected can fail with `InsertError::Full` after evictions.
- **No concurrency support:** the filter is not thread-safe; use external synchronization if needed.
- **Deterministic:** the same seed and sequence of operations produce the same `to_bytes()` output.

## License

MIT
