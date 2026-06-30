//! 64-bit SimHash for near-duplicate detection of observed user text.
//!
//! Why SimHash (trade-off vs. MinHash):
//!   * SimHash gives a single 64-bit fingerprint whose Hamming distance
//!     approximates cosine similarity of the token-frequency vectors. It is
//!     extremely cheap to compute and compare (one XOR + popcount), which suits
//!     the on-device, low-power dedup pass over the user's typing stream.
//!   * MinHash (Jaccard) is better when we need banded LSH over millions of
//!     documents; for the per-user corpus sizes here SimHash + a small Hamming
//!     index is sufficient and far lighter. The spec lists both; we implement
//!     SimHash first as the hot-path filter and reserve MinHash-LSH for the
//!     larger offline corpus build in Phase 5.
//!
//! Privacy note: this operates only on text the user has opted in to having
//! observed, always on-device; fingerprints are never transmitted.

/// Tokenizes Japanese-ish text into character bigrams (shingles). Bigrams work
/// well for Japanese where whitespace tokenization is unavailable; they capture
/// local character co-occurrence and are robust to small edits.
fn shingles(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() < 2 {
        return chars.iter().map(|c| c.to_string()).collect();
    }
    chars.windows(2).map(|w| w.iter().collect()).collect()
}

/// FNV-1a 64-bit hash — small, dependency-free, good enough for SimHash feature
/// hashing (we are not using it for security).
fn fnv1a(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

#[derive(Default)]
pub struct SimHasher;

impl SimHasher {
    /// Compute the 64-bit SimHash fingerprint of `text`.
    pub fn fingerprint(text: &str) -> u64 {
        // Per-bit signed accumulator weighted by shingle frequency.
        let mut v = [0i32; 64];
        for shingle in shingles(text) {
            let h = fnv1a(&shingle);
            for (i, slot) in v.iter_mut().enumerate() {
                if (h >> i) & 1 == 1 {
                    *slot += 1;
                } else {
                    *slot -= 1;
                }
            }
        }
        let mut fp = 0u64;
        for (i, slot) in v.iter().enumerate() {
            if *slot > 0 {
                fp |= 1u64 << i;
            }
        }
        fp
    }
}

/// Hamming distance between two fingerprints. <= 3 is the conventional
/// near-duplicate threshold for 64-bit SimHash.
#[inline]
pub fn hamming_distance(a: u64, b: u64) -> u32 {
    (a ^ b).count_ones()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_text_zero_distance() {
        let a = SimHasher::fingerprint("今日はいい天気ですね");
        let b = SimHasher::fingerprint("今日はいい天気ですね");
        assert_eq!(hamming_distance(a, b), 0);
    }

    #[test]
    fn near_duplicate_small_distance() {
        let a = SimHasher::fingerprint("明日の会議は十時からです");
        let b = SimHasher::fingerprint("明日の会議は十時からですよ"); // tiny edit
        assert!(hamming_distance(a, b) <= 8, "near-dup should be close");
    }

    #[test]
    fn unrelated_text_large_distance() {
        let a = SimHasher::fingerprint("吾輩は猫である名前はまだ無い");
        let b = SimHasher::fingerprint("プログラミング言語のコンパイラを実装する");
        assert!(hamming_distance(a, b) > 12, "unrelated should be far");
    }
}
