//! KOTOBA-X classic dictionary layer.
//!
//! Phase 1 scope: the succinct LOUDS-trie data structure and its bit-vector
//! backing. Phases 2+ add the value dictionary, connection-cost matrix,
//! segmenter, and Viterbi lattice search on top of this trie.
//!
//! This crate is platform-neutral and fully unit-tested on Linux CI so the
//! core data structures are validated independently of the Windows TSF layer.

pub mod bitvec;
pub mod louds;

pub use bitvec::BitVector;
pub use louds::{LoudsTrie, LoudsTrieBuilder, Node, ROOT};
