//! kotobax-engine: hybrid classic + neural conversion engine.
//!
//! Phase 1 scope: a `ClassicEngine` that owns a LOUDS dictionary and can do
//! exact and common-prefix lookups. Real conversion (lattice + Viterbi) lands
//! in Phase 2; neural verification in Phase 3. The public API is shaped now so
//! the broker can call it without churn later.

use kotobax_dict::{LoudsTrie, LoudsTrieBuilder};

/// A single dictionary entry's value (parallel to the trie's terminal nodes).
#[derive(Clone, Debug, PartialEq)]
pub struct WordValue {
    /// Surface (display) form, e.g. "今日".
    pub surface: String,
    /// Part-of-speech id (index into the connection-cost matrix in Phase 2).
    pub pos_id: u16,
    /// Unigram word cost (lower = more likely). Mozc-style integer cost.
    pub cost: i32,
}

/// The classic conversion layer. In Phase 1 it answers dictionary queries; the
/// lattice search that turns a reading into ranked candidates is Phase 2.
pub struct ClassicEngine {
    trie: LoudsTrie,
    values: Vec<WordValue>,
}

impl ClassicEngine {
    /// Build from an in-memory entry list. Multiple surfaces may share a
    /// reading; we store them as separate value rows and let the trie's
    /// terminal node point at the *first* row, with the rest chained by equal
    /// reading (Phase 2 introduces a proper multi-value layout). For Phase 1 we
    /// keep one value per unique reading for clarity.
    pub fn from_entries(entries: Vec<(String, WordValue)>) -> Self {
        let mut builder = LoudsTrieBuilder::new();
        let mut values = Vec::with_capacity(entries.len());
        for (reading, value) in entries {
            let idx = values.len() as u32;
            builder.insert(&reading, idx);
            values.push(value);
        }
        ClassicEngine { trie: builder.build(), values }
    }

    /// Exact dictionary lookup: reading -> value.
    pub fn lookup(&self, reading: &str) -> Option<&WordValue> {
        let node = self.trie.lookup(reading)?;
        let vi = self.trie.value_index(node)? as usize;
        self.values.get(vi)
    }

    /// Every stored word that is a prefix of `reading` (drives the lattice).
    pub fn prefix_words(&self, reading: &str) -> Vec<(usize, &WordValue)> {
        self.trie
            .common_prefix_search(reading)
            .into_iter()
            .filter_map(|(len, node)| {
                let vi = self.trie.value_index(node)? as usize;
                self.values.get(vi).map(|v| (len, v))
            })
            .collect()
    }

    pub fn vocab_size(&self) -> usize {
        self.values.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> ClassicEngine {
        ClassicEngine::from_entries(vec![
            ("きょう".into(), WordValue { surface: "今日".into(), pos_id: 1, cost: 100 }),
            ("きょうと".into(), WordValue { surface: "京都".into(), pos_id: 2, cost: 120 }),
            ("は".into(), WordValue { surface: "は".into(), pos_id: 3, cost: 50 }),
            ("いい".into(), WordValue { surface: "良い".into(), pos_id: 4, cost: 200 }),
            ("てんき".into(), WordValue { surface: "天気".into(), pos_id: 5, cost: 150 }),
        ])
    }

    #[test]
    fn exact_lookup_returns_surface() {
        let e = sample();
        assert_eq!(e.lookup("きょう").unwrap().surface, "今日");
        assert_eq!(e.lookup("てんき").unwrap().surface, "天気");
        assert!(e.lookup("そんざいしない").is_none());
    }

    #[test]
    fn prefix_words_for_lattice() {
        let e = sample();
        // "きょうと" prefixes that are words: "きょう"(3) and "きょうと"(4).
        let hits = e.prefix_words("きょうと");
        let surfaces: Vec<&str> = hits.iter().map(|(_, v)| v.surface.as_str()).collect();
        assert!(surfaces.contains(&"今日"));
        assert!(surfaces.contains(&"京都"));
    }

    #[test]
    fn vocab_size_counts_entries() {
        assert_eq!(sample().vocab_size(), 5);
    }
}
