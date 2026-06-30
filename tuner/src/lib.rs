//! KOTOBA-X personal-adaptation tuner.
//!
//! Phase 1 ships the platform-neutral near-duplicate detector used to dedup
//! observed user text before it feeds vocabulary extraction / LoRA training.
//! UI Automation observation (Windows-only) and LoRA/DoRA adapter generation
//! land in Phase 5.

pub mod simhash;

pub use simhash::{hamming_distance, SimHasher};
