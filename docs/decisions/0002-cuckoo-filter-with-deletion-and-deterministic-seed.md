# Cuckoo filter with deletion and deterministic seed

Status: accepted (generated, pending human review)

## Context

We need a probabilistic data structure that supports deletion, works in no_std environments, and lets the user choose the false positive rate. Existing solutions either lack deletion, are not no_std, or do not expose a deterministic seed.

## Decision

Implement a cuckoo filter with a builder that sets capacity, false positive rate, and seed. Use fixed bucket size and a maximum eviction count. Provide serialization to bytes for persistence.

## Consequences

The filter is deterministic and reproducible. It never reports false negatives, but deletion of a never-inserted key can remove another key due to fingerprint collisions. The filter does not grow automatically; capacity must be chosen upfront.
