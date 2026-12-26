//! Error types for the cuckoo filter.

use core::fmt;

/// Why a cuckoo filter could not be built.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum BuildError {
    /// The false positive rate must be strictly between 0.0 and 1.0.
    InvalidRate,
    /// The capacity must be at least 1.
    ZeroCapacity,
    /// The capacity needs more than 2^28 buckets.
    CapacityTooLarge,
}

impl fmt::Display for BuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRate => {
                f.write_str("false positive rate must be in (0.0, 1.0) and at least 2^-29")
            }
            Self::ZeroCapacity => f.write_str("capacity must be at least 1"),
            Self::CapacityTooLarge => f.write_str("capacity needs more than 2^28 buckets"),
        }
    }
}

/// Why an insertion failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum InsertError {
    /// The filter is full and no free slot was found after the maximum number of evictions.
    Full,
}

impl fmt::Display for InsertError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Full => f.write_str("cuckoo filter is full"),
        }
    }
}

/// Why a byte slice could not be decoded into a `CuckooFilter`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum DecodeError {
    /// The input is too short to contain the header.
    Truncated,
    /// The magic bytes are wrong.
    InvalidMagic,
    /// The version is unsupported.
    UnsupportedVersion,
    /// The fingerprint bit count is outside 1..=32.
    InvalidFingerprintBits,
    /// The bucket size is zero.
    InvalidBucketSize,
    /// The number of buckets is zero.
    InvalidBucketCount,
    /// The input length does not match the expected serialized size.
    InvalidDataLength,
    /// A stored fingerprint is wider than the declared fingerprint bits.
    InvalidFingerprint,
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated => f.write_str("input is truncated"),
            Self::InvalidMagic => f.write_str("invalid magic bytes"),
            Self::UnsupportedVersion => f.write_str("unsupported serialization version"),
            Self::InvalidFingerprintBits => f.write_str("fingerprint bits must be in 1..=32"),
            Self::InvalidBucketSize => f.write_str("bucket size must be 4"),
            Self::InvalidBucketCount => {
                f.write_str("bucket count must be a power of two up to 2^28")
            }
            Self::InvalidDataLength => f.write_str("input length does not match expected size"),
            Self::InvalidFingerprint => {
                f.write_str("a fingerprint is wider than the declared fingerprint bits")
            }
        }
    }
}

impl core::error::Error for BuildError {}

impl core::error::Error for InsertError {}

impl core::error::Error for DecodeError {}
