# Testing

## Running

```sh
cargo test                                                # integration and property tests
cargo llvm-cov                                            # the same with a coverage summary
cargo run --locked --manifest-path scripts/check/Cargo.toml   # every gate, as CI and the factory run it
```

## Policy

- The only test file is `tests/api.rs`; it exercises the public API only and asserts returned values and errors (`assert_eq!(filter.insert(&key), Err(InsertError::Full))`, `assert_eq!(CuckooFilter::from_bytes(truncated), Err(DecodeError::Truncated))`).
- The property test in `tests/api.rs` is written with `proptest!` and checks random insert/remove sequences against a `CountedMap` reference model for false negatives.
- Tests are deterministic: they use fixed seeds and no network, wall clock or test-order dependence.
- Each bug fix starts with a failing test that reproduces it.

## Tiers

There is no separate CI conformance tier in this repository. All tests run with `cargo test` and are listed below.

## Layout

The integration and property tests live in `tests/api.rs`. There are no `#[cfg(test)]` unit tests in `src/` and no `tests/fixtures/` directory.

`tests/api.rs` contains:

- `crate_is_no_std_uses_alloc_and_forbids_unsafe`: checks the crate attributes in `src/lib.rs`.
- `builder_accepts_valid_parameters`, `builder_rejects_invalid_rate`, `builder_rejects_zero_capacity`, `builder_rejects_what_it_cannot_keep`: builder and `BuildError`.
- `insert_contains_remove_basic`, `no_false_negatives_for_capacity`, `false_positive_rate_within_bound`, `full_filter_returns_full`, `ninth_copy_of_a_key_returns_full`: insertion, lookup, deletion, false-positive bound and `InsertError::Full`.
- `serialization_roundtrip_and_truncation`, `decoding_rejects_tables_the_filter_cannot_have_written`: `to_bytes`/`from_bytes` and `DecodeError`.
- `capacity_is_reached_for_every_size_rate_and_seed`: insertion across capacities, rates and seeds.
- `random_insert_remove_matches_counted_map_reference_model`: fixed-seed random operations against `CountedMap`.
- `property_random_ops_against_counted_map_model_no_false_negatives`: `proptest!` property against `CountedMap`.
