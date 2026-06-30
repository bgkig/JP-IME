//! LOUDS (Level-Order Unary Degree Sequence) trie over `char` edge labels.
//!
//! Why LOUDS (trade-off):
//!   * Mozc and many production IMEs store their system dictionary as a LOUDS
//!     trie because it is *succinct*: ~2 bits per node plus the edge labels,
//!     vs. pointer-based tries that cost 8-16 bytes per child pointer. For a
//!     2M-entry dictionary this is the difference between ~50 MB and ~hundreds
//!     of MB — decisive for our <= 350 MB resident budget.
//!   * Traversal is O(1) per edge using rank/select on the LOUDS bit vector.
//!
//! Node numbering: we use the standard LOUDS scheme where the bit vector is the
//! level-order concatenation of each node's degree in unary (`1`*degree then
//! `0`). We prepend a virtual super-root so node ids start at 1 and the
//! formulas match the textbook (Jacobson / Delpratt) layout:
//!   * `first_child(node)  = select0(node) - node + 1` ... handled via helpers
//! To keep the implementation auditable we use the well-known formulation:
//!   * bit index `m = select1(node-1)` gives the node's block; children are the
//!     consecutive 1-bits. We expose `children()` and `child_label()` and build
//!     a parallel `labels` array indexed by *edge ordinal* (the rank1 of the
//!     1-bit), which is the simplest correct mapping.

use crate::bitvec::BitVector;

/// A built LOUDS trie. `labels[k]` is the `char` on the edge whose LOUDS 1-bit
/// is the `k`-th one (0-indexed). `is_terminal[node]` marks word ends, and
/// `value_index[node]` (when terminal) points into an external value table.
#[derive(Clone, Debug)]
pub struct LoudsTrie {
    louds: BitVector,
    /// Edge labels indexed by edge ordinal (rank1 of the LOUDS 1-bit).
    labels: Vec<char>,
    /// Per-node terminal flag. Node 0 is the virtual super-root; node 1 is the
    /// real (empty-string) root.
    is_terminal: Vec<bool>,
    /// Per-node value table index (only meaningful when terminal).
    value_index: Vec<u32>,
    node_count: usize,
}

/// Opaque node handle.
pub type Node = usize;

/// The real root of the trie (the empty prefix).
pub const ROOT: Node = 1;

impl LoudsTrie {
    /// Number of nodes (including the virtual super-root at index 0).
    pub fn node_count(&self) -> usize {
        self.node_count
    }

    pub fn is_terminal(&self, node: Node) -> bool {
        self.is_terminal.get(node).copied().unwrap_or(false)
    }

    pub fn value_index(&self, node: Node) -> Option<u32> {
        if self.is_terminal(node) {
            Some(self.value_index[node])
        } else {
            None
        }
    }

    /// Iterate (label, child_node) pairs for `node`.
    ///
    /// LOUDS child enumeration: the 1-bits belonging to `node` occupy the bit
    /// positions `[select0(node-1)+1 .. select0(node))`. Each such 1-bit, say
    /// the `k`-th one overall, corresponds to child node `k+1` and edge label
    /// `labels[k]`.
    pub fn children(&self, node: Node) -> Vec<(char, Node)> {
        let mut out = Vec::new();
        // The LOUDS bit vector starts with the super-root encoding "10" so that
        // node 1 is the root. The block of node `v` is delimited by the
        // `(v-1)`-th and `v`-th 0-bits.
        let begin = if node == 0 {
            0
        } else {
            match self.louds.select1_zero(node - 1) {
                Some(p) => p + 1,
                None => return out,
            }
        };
        let end = match self.louds.select1_zero(node) {
            Some(p) => p,
            None => self.louds.len(),
        };
        for bit_pos in begin..end {
            if self.louds.get(bit_pos) {
                // `rank1(bit_pos)` counts all 1-bits before this one, including
                // the super-root's single 1-bit at position 0. The child node
                // id equals that rank + 1 (super-root == id 0, root == id 1).
                let ones_before = self.louds.rank1(bit_pos) as usize;
                let child = ones_before + 1; // child node id
                // `labels` excludes the super-root edge, so its index is the
                // edge ordinal minus the one super-root 1-bit.
                let label_idx = ones_before - 1;
                if let Some(&label) = self.labels.get(label_idx) {
                    out.push((label, child));
                }
            }
        }
        out
    }

    /// Follow a single labelled edge from `node`. Returns the child node if a
    /// matching edge exists.
    pub fn step(&self, node: Node, label: char) -> Option<Node> {
        // Linear scan over (typically few) children. For kana the branching
        // factor is small; a sorted-children + binary search optimization is a
        // future tuning option but not needed for correctness.
        self.children(node)
            .into_iter()
            .find(|(c, _)| *c == label)
            .map(|(_, n)| n)
    }

    /// Walk the full string from ROOT. Returns the terminal node if the exact
    /// key exists.
    pub fn lookup(&self, key: &str) -> Option<Node> {
        let mut node = ROOT;
        for ch in key.chars() {
            node = self.step(node, ch)?;
        }
        if self.is_terminal(node) {
            Some(node)
        } else {
            None
        }
    }

    /// Common-prefix search: for `key`, yield every (prefix_len_in_chars, node)
    /// where the consumed prefix is a stored word. Drives lattice construction
    /// (every dictionary word starting at a given reading position).
    pub fn common_prefix_search(&self, key: &str) -> Vec<(usize, Node)> {
        let mut out = Vec::new();
        let mut node = ROOT;
        let mut consumed = 0usize;
        for ch in key.chars() {
            match self.step(node, ch) {
                Some(n) => {
                    node = n;
                    consumed += 1;
                    if self.is_terminal(node) {
                        out.push((consumed, node));
                    }
                }
                None => break,
            }
        }
        out
    }
}

// Extra bit-vector helper: select of the n-th 0-bit. Implemented here to keep
// `BitVector` minimal; uses rank/select duality via binary search on rank0.
impl BitVector {
    /// Position of the `n`-th 0-bit (0-indexed), or None.
    pub fn select1_zero(&self, n: usize) -> Option<usize> {
        let total_zeros = self.len() as u64 - self.total_ones();
        if (n as u64) >= total_zeros {
            return None;
        }
        // Binary search the smallest p with rank0(p+1) == n+1.
        let mut lo = 0usize;
        let mut hi = self.len();
        while lo < hi {
            let mid = (lo + hi) / 2;
            if self.rank0(mid + 1) >= (n as u64 + 1) {
                hi = mid;
            } else {
                lo = mid + 1;
            }
        }
        Some(lo)
    }
}

/// Builder that constructs a `LoudsTrie` from (key, value_index, ...) entries.
#[derive(Default)]
pub struct LoudsTrieBuilder {
    // Plain in-memory tree built first, then serialized level-order to LOUDS.
    nodes: Vec<BuildNode>,
}

#[derive(Default, Clone)]
struct BuildNode {
    children: Vec<(char, usize)>, // (label, node index in `nodes`)
    terminal: bool,
    value_index: u32,
}

impl LoudsTrieBuilder {
    pub fn new() -> Self {
        // index 0 == real root (empty prefix)
        LoudsTrieBuilder { nodes: vec![BuildNode::default()] }
    }

    /// Insert a key with an associated value-table index.
    pub fn insert(&mut self, key: &str, value_index: u32) {
        let mut cur = 0usize;
        for ch in key.chars() {
            // Children kept sorted by label for deterministic LOUDS order.
            let pos = self.nodes[cur].children.iter().position(|(c, _)| *c == ch);
            cur = match pos {
                Some(p) => self.nodes[cur].children[p].1,
                None => {
                    let new_idx = self.nodes.len();
                    self.nodes.push(BuildNode::default());
                    let insert_at = self.nodes[cur]
                        .children
                        .binary_search_by(|(c, _)| c.cmp(&ch))
                        .unwrap_or_else(|e| e);
                    self.nodes[cur].children.insert(insert_at, (ch, new_idx));
                    new_idx
                }
            };
        }
        self.nodes[cur].terminal = true;
        self.nodes[cur].value_index = value_index;
    }

    /// Serialize to a succinct `LoudsTrie` via a level-order (BFS) traversal.
    pub fn build(self) -> LoudsTrie {
        // BFS assign LOUDS node ids: super-root is id 0, real root id 1.
        // LOUDS bits: super-root contributes "10" (one child = the root).
        let mut louds_bits: Vec<bool> = vec![true, false]; // super-root: 1 then 0
        let mut labels: Vec<char> = Vec::new();
        // BFS over build-tree nodes. queue holds build-tree indices in LOUDS
        // node-id order (root first).
        let mut queue: std::collections::VecDeque<usize> = std::collections::VecDeque::new();
        queue.push_back(0); // build-root
        // Map build-index -> LOUDS node id (root gets 1).
        let mut louds_id = vec![0usize; self.nodes.len()];
        louds_id[0] = 1;
        let mut next_id = 2usize;
        // Per-LOUDS-node terminal / value, sized to node_count (super-root + nodes).
        let mut is_terminal = vec![false; self.nodes.len() + 1];
        let mut value_index = vec![0u32; self.nodes.len() + 1];

        while let Some(bi) = queue.pop_front() {
            let node = &self.nodes[bi];
            let id = louds_id[bi];
            is_terminal[id] = node.terminal;
            value_index[id] = node.value_index;
            // Emit one '1' per child then a terminating '0'.
            for (label, child_bi) in &node.children {
                louds_bits.push(true);
                labels.push(*label);
                louds_id[*child_bi] = next_id;
                next_id += 1;
                queue.push_back(*child_bi);
            }
            louds_bits.push(false);
        }

        let node_count = next_id; // ids 0..next_id-1 used
        is_terminal.truncate(node_count);
        value_index.truncate(node_count);
        let louds = BitVector::from_bits(louds_bits);
        LoudsTrie { louds, labels, is_terminal, value_index, node_count }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build(words: &[&str]) -> LoudsTrie {
        let mut b = LoudsTrieBuilder::new();
        for (i, w) in words.iter().enumerate() {
            b.insert(w, i as u32);
        }
        b.build()
    }

    #[test]
    fn exact_lookup() {
        let t = build(&["あい", "あいて", "あう", "き", "きょう"]);
        assert!(t.lookup("あい").is_some());
        assert!(t.lookup("あいて").is_some());
        assert!(t.lookup("あう").is_some());
        assert!(t.lookup("きょう").is_some());
        assert!(t.lookup("あ").is_none()); // prefix but not a word
        assert!(t.lookup("あいてる").is_none());
        assert!(t.lookup("こ").is_none());
    }

    #[test]
    fn value_indices_roundtrip() {
        let words = ["か", "かさ", "かさい"];
        let t = build(&words);
        for (i, w) in words.iter().enumerate() {
            let node = t.lookup(w).unwrap();
            assert_eq!(t.value_index(node), Some(i as u32));
        }
    }

    #[test]
    fn common_prefix_search_works() {
        // "きょう" contains stored words "き" and "きょう".
        let t = build(&["き", "きょう", "きょうしつ"]);
        let hits = t.common_prefix_search("きょうし");
        let lens: Vec<usize> = hits.iter().map(|(l, _)| *l).collect();
        assert_eq!(lens, vec![1, 3]); // "き" (1 char), "きょう" (3 chars)
    }

    #[test]
    fn empty_and_single() {
        let t = build(&["あ"]);
        assert!(t.lookup("あ").is_some());
        assert!(t.lookup("い").is_none());
        assert_eq!(t.common_prefix_search("あい").len(), 1);
    }
}
