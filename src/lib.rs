#![no_std]
#![forbid(unsafe_code)]
#![warn(missing_docs)]
//! Cuckoo filter for `no_std` Rust with deletion and configurable false-positive rate.
//!
//! This crate provides a space-efficient probabilistic data structure that supports
//! insertions, lookups and deletions. A cuckoo filter never reports false negatives:
//! if a key was inserted and not removed, [`CuckooFilter::contains`] always returns
//! `true`. It may report false positives with probability at most the configured rate.
//!
//! Deletion is supported, but removing a key that was never inserted can remove another
//! key due to fingerprint collisions. This is documented in the README.
//!
//! The filter uses a deterministic seed provided at build time, so the same sequence of
//! operations produces the same serialized bytes.

extern crate alloc;

mod error;
mod filter;
mod hash;

pub use error::{BuildError, DecodeError, InsertError};
pub use filter::{Builder, CuckooFilter};
