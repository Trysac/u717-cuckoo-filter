# Security notes

## Threat model

`trysac-cuckoo-filter` is a pure library with no I/O. The code is `#![no_std]` with `alloc` and `#![forbid(unsafe_code)]`.

Defended:

- **Malformed serialized input:** `CuckooFilter::from_bytes` checks the header length, magic bytes `CUKF`, version 1, fingerprint bits in `1..=32`, bucket size 4, a power-of-two bucket count up to `2^28`, the exact data length, and that every stored fingerprint fits the declared fingerprint bits. It returns a `DecodeError` instead of panicking.
- **Memory safety:** unsafe code is forbidden crate-wide; there is no FFI or I/O.
- **Supply chain:** the library depends only on `core` and `alloc`; `proptest` is a development dependency.

Not defended:

- **Chosen-key collisions:** hashing is deterministic FNV-1a with a 64-bit avalanche mixer, not a cryptographic hash. An adversary who knows the seed can craft keys with colliding fingerprints, causing false positives and, with deletion, removal of another key.
- **Deletion of absent keys:** `remove` deletes a fingerprint match. Removing a key that was never inserted can remove another key whose fingerprint collides. Callers must only delete keys they inserted.
- **Resource exhaustion:** `from_bytes` allocates storage proportional to the validated bucket count, up to `2^28` buckets (about 4 GiB of slot data); a large valid input can therefore cause a large allocation. There is no limit beyond the format's own maximum.
- **Concurrency:** the filter is not thread-safe and has no internal synchronization.
- **False positives:** `contains` may return `true` for a key that was not inserted, up to the configured rate. It never returns `false` for a key that was inserted and not removed.

## Publishing

Releases are git tags; publishing to crates.io needs a registry token, which is never stored in the repository.
