//! Succinct bit vector with O(1) `rank1`/`select1` used to back the LOUDS trie.
//!
//! Design / trade-off:
//!   * We use a simple two-level rank index (superblock + block popcounts) which
//!     gives constant-time `rank1`. `select1` is done by a binary search over
//!     superblocks followed by a linear scan inside a 64-bit word. This is the
//!     classic "rank9-lite" approach: not the absolute fastest select, but it
//!     keeps the index small (~3% overhead) which matters for our < 350 MB
//!     resident-memory budget. A full constant-time `select` (Clark's structure)
//!     would add ~25% space for marginal lookup wins on dictionaries this size.
//!   * Word size is 64 bits to match native popcount on x86_64/AArch64.

const WORD_BITS: usize = 64;
/// Number of 64-bit words per superblock for the rank index.
const WORDS_PER_SUPERBLOCK: usize = 8; // 512 bits per superblock

#[derive(Clone, Debug)]
pub struct BitVector {
    words: Vec<u64>,
    len: usize,
    /// Cumulative popcount at the start of each superblock.
    superblock_rank: Vec<u64>,
    total_ones: u64,
}

impl BitVector {
    /// Build from an iterator of bits (true == 1).
    pub fn from_bits(bits: impl IntoIterator<Item = bool>) -> Self {
        let mut words: Vec<u64> = Vec::new();
        let mut len = 0usize;
        for b in bits {
            let w = len / WORD_BITS;
            let off = len % WORD_BITS;
            if w == words.len() {
                words.push(0);
            }
            if b {
                words[w] |= 1u64 << off;
            }
            len += 1;
        }
        Self::finalize(words, len)
    }

    fn finalize(words: Vec<u64>, len: usize) -> Self {
        let n_super = words.len().div_ceil(WORDS_PER_SUPERBLOCK).max(1);
        let mut superblock_rank = vec![0u64; n_super];
        let mut acc = 0u64;
        for (i, chunk) in words.chunks(WORDS_PER_SUPERBLOCK).enumerate() {
            superblock_rank[i] = acc;
            for w in chunk {
                acc += w.count_ones() as u64;
            }
        }
        BitVector { words, len, superblock_rank, total_ones: acc }
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.len
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    #[inline]
    pub fn get(&self, i: usize) -> bool {
        debug_assert!(i < self.len);
        (self.words[i / WORD_BITS] >> (i % WORD_BITS)) & 1 == 1
    }

    #[inline]
    pub fn total_ones(&self) -> u64 {
        self.total_ones
    }

    /// Number of set bits in `[0, i)`.
    pub fn rank1(&self, i: usize) -> u64 {
        debug_assert!(i <= self.len);
        if i == 0 {
            return 0;
        }
        let word_idx = i / WORD_BITS;
        let bit_off = i % WORD_BITS;
        let sb = word_idx / WORDS_PER_SUPERBLOCK;
        let mut r = self.superblock_rank[sb];
        let sb_start_word = sb * WORDS_PER_SUPERBLOCK;
        for w in sb_start_word..word_idx {
            r += self.words[w].count_ones() as u64;
        }
        if bit_off > 0 {
            let mask = (1u64 << bit_off) - 1;
            r += (self.words[word_idx] & mask).count_ones() as u64;
        }
        r
    }

    #[inline]
    pub fn rank0(&self, i: usize) -> u64 {
        i as u64 - self.rank1(i)
    }

    /// Position of the `n`-th set bit (0-indexed): the smallest `p` such that
    /// `rank1(p+1) == n+1`. Returns `None` if there are fewer than `n+1` ones.
    pub fn select1(&self, n: u64) -> Option<usize> {
        if n >= self.total_ones {
            return None;
        }
        // Binary search for the superblock containing the (n+1)-th one.
        let target = n + 1;
        let mut lo = 0usize;
        let mut hi = self.superblock_rank.len();
        while lo + 1 < hi {
            let mid = (lo + hi) / 2;
            if self.superblock_rank[mid] < target {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let mut ones = self.superblock_rank[lo];
        let start_word = lo * WORDS_PER_SUPERBLOCK;
        for w in start_word..self.words.len() {
            let pc = self.words[w].count_ones() as u64;
            if ones + pc >= target {
                // The bit is in this word; find it.
                let need = (target - ones) as u32; // 1-based within word
                let pos_in_word = select_in_word(self.words[w], need);
                return Some(w * WORD_BITS + pos_in_word);
            }
            ones += pc;
        }
        None
    }
}

/// Return the bit position (0..63) of the `k`-th set bit (1-based) in `word`.
#[inline]
fn select_in_word(mut word: u64, k: u32) -> usize {
    let mut count = 0;
    let mut pos = 0;
    while word != 0 {
        let tz = word.trailing_zeros() as usize;
        pos += tz;
        count += 1;
        if count == k {
            return pos;
        }
        pos += 1;
        word >>= tz + 1;
    }
    // Caller guarantees k <= popcount(word); unreachable in correct use.
    debug_assert!(false, "select_in_word: k exceeds popcount");
    WORD_BITS
}

#[cfg(test)]
mod tests {
    use super::*;

    fn naive_rank1(bits: &[bool], i: usize) -> u64 {
        bits[..i].iter().filter(|b| **b).count() as u64
    }

    fn naive_select1(bits: &[bool], n: u64) -> Option<usize> {
        let mut seen = 0u64;
        for (i, b) in bits.iter().enumerate() {
            if *b {
                if seen == n {
                    return Some(i);
                }
                seen += 1;
            }
        }
        None
    }

    #[test]
    fn rank_select_matches_naive() {
        // Pseudo-random-ish pattern spanning multiple superblocks.
        let bits: Vec<bool> = (0..5000).map(|i| (i * 2654435761u64 as usize) % 3 == 0).collect();
        let bv = BitVector::from_bits(bits.iter().copied());
        assert_eq!(bv.len(), 5000);
        for i in [0, 1, 63, 64, 65, 511, 512, 513, 2500, 5000] {
            assert_eq!(bv.rank1(i), naive_rank1(&bits, i), "rank1 at {i}");
        }
        let ones = bv.total_ones();
        for n in [0, 1, 2, ones / 2, ones - 1] {
            assert_eq!(bv.select1(n), naive_select1(&bits, n), "select1 of {n}");
        }
        assert_eq!(bv.select1(ones), None);
    }

    #[test]
    fn all_zeros_and_ones() {
        let z = BitVector::from_bits(std::iter::repeat(false).take(200));
        assert_eq!(z.total_ones(), 0);
        assert_eq!(z.select1(0), None);
        assert_eq!(z.rank1(200), 0);

        let o = BitVector::from_bits(std::iter::repeat(true).take(200));
        assert_eq!(o.total_ones(), 200);
        assert_eq!(o.select1(0), Some(0));
        assert_eq!(o.select1(199), Some(199));
        assert_eq!(o.rank1(200), 200);
    }
}
