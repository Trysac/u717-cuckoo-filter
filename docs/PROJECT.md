# Project record

## Objective

Cuckoo filter for `no_std` Rust with deletion, a false-positive rate chosen at build time, and a deterministic seed.

## Scope

- In scope: the public API documented in [README.md](../README.md): `CuckooFilter`, `Builder`, `BuildError`, `InsertError`, `DecodeError`, insertion, lookup, deletion, serialization, deterministic seed, `#![no_std]` with `alloc`, and `#![forbid(unsafe_code)]`.
- Out of scope: concurrent use, automatic growth, and hashing that resists chosen keys. `proptest` is a development dependency only. The library performs no I/O and has no runtime dependencies beyond `core` and `alloc`.

## Timeline

| Date | Event                                                 |
| ---- | ----------------------------------------------------- |
| 2026 | Repository created from the factory utility template. |
| 2026-12-26 | Windows CI rerun on a new commit after factory-ci `v1` moved to 03e4e33 (unzip-free install). |

## Effort metrics

| Metric                  | Value               |
| ----------------------- | ------------------- |
| Tokens (input / output) | 1568078 / 114909    |
| Hours (human)           | pending measurement |
| Cost (USD)              | 0.1491              |
