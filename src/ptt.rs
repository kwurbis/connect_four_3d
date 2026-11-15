//! Pattern table: results generalized over the stones a proof did not use
//! (idea 22, partition search with monotone patterns).
//!
//! An entry is an occupancy plus a stone set. A *win* entry `(occ, R)` says:
//! in every position with these occupied cells whose attacker stones include
//! `R`, the attacker wins. A *no-win* entry `(occ, S)`: the attacker does not
//! win when the defender's stones include `S`. Both follow from monotonicity:
//! with the same occupancy and side to move, a player with a superset of
//! stones can copy the strategy (only lines completed by a new stone count).
//!
//! A bucket holds `ways` win entries followed by `ways` no-win entries, the
//! most recent first. The table is meant for one thread: an entry is two
//! words, and a torn pair written by two threads could be unsound.

use crate::board::{bit, geo, lines_within, rep, Pos};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

pub struct PatternTT {
    data: Vec<AtomicU64>,
    bits: u32,
    ways: usize,
    /// measurement aid: nothing is stored or found
    pub dummy: bool,
}

impl PatternTT {
    /// A table of about `bytes` bytes with `ways` entries of each kind per bucket.
    pub fn new(bytes: usize, ways: usize) -> Self {
        let bucket = 32 * ways;
        let n = (bytes / bucket).max(2);
        let bits = 63 - (n as u64).leading_zeros();
        let len = (1usize << bits) * ways * 4;
        // SAFETY: AtomicU64 has the layout of u64, and zeroed memory is a valid
        // empty table; calloc maps the pages lazily
        let data = unsafe {
            let layout = std::alloc::Layout::array::<AtomicU64>(len).unwrap();
            let p = std::alloc::alloc_zeroed(layout) as *mut AtomicU64;
            assert!(!p.is_null(), "pattern table allocation failed");
            Vec::from_raw_parts(p, len, len)
        };
        crate::tt::advise_huge_pages(&data[..]);
        PatternTT { data, bits, ways, dummy: false }
    }

    #[inline(always)]
    fn bucket(&self, occ: u64) -> usize {
        let h = (occ ^ (occ >> 29)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        ((h >> (64 - self.bits)) as usize) * self.ways * 4
    }

    #[inline(always)]
    pub fn prefetch(&self, occ: u64) {
        #[cfg(target_arch = "x86_64")]
        // SAFETY: prefetching never faults; the index is within the table
        unsafe {
            use std::arch::x86_64::{_mm_prefetch, _MM_HINT_T0};
            _mm_prefetch(self.data.as_ptr().add(self.bucket(occ)) as *const i8, _MM_HINT_T0);
        }
        #[cfg(not(target_arch = "x86_64"))]
        let _ = occ;
    }

    /// A stored result covering the position: (attacker wins, stone set).
    #[inline(always)]
    pub fn get(&self, occ: u64, attacker: u64, defender: u64) -> Option<(bool, u64)> {
        if occ == 0 || self.dummy {
            return None;
        }
        let b = self.bucket(occ);
        for i in 0..self.ways {
            let k = b + 2 * i;
            if self.data[k].load(Relaxed) == occ {
                let m = self.data[k + 1].load(Relaxed);
                if m & !attacker == 0 {
                    return Some((true, m));
                }
            }
            let k = k + 2 * self.ways;
            if self.data[k].load(Relaxed) == occ {
                let m = self.data[k + 1].load(Relaxed);
                if m & !defender == 0 {
                    return Some((false, m));
                }
            }
        }
        None
    }

    /// Stores a result with its stone set (a subset of the winner's stones:
    /// the attacker's for a win, the defender's otherwise).
    pub fn put(&self, occ: u64, win: bool, mask: u64) {
        if occ == 0 || self.dummy {
            return;
        }
        let b = self.bucket(occ) + if win { 0 } else { 2 * self.ways };
        let mut at = self.ways - 1;
        for i in 0..self.ways {
            let k = b + 2 * i;
            if self.data[k].load(Relaxed) == occ {
                let m = self.data[k + 1].load(Relaxed);
                if m & !mask == 0 {
                    return; // an entry at least as general is there
                }
                if mask & !m == 0 {
                    at = i; // the new entry is more general: it replaces this one
                    break;
                }
            }
        }
        // move the more recent entries down by one and put the new one first
        for i in (0..at).rev() {
            let k = b + 2 * i;
            self.data[k + 2].store(self.data[k].load(Relaxed), Relaxed);
            self.data[k + 3].store(self.data[k + 1].load(Relaxed), Relaxed);
        }
        self.data[b].store(occ, Relaxed);
        self.data[b + 1].store(mask, Relaxed);
    }

    /// All entries: (occupancy, attacker wins, stone set).
    pub fn entries(&self) -> Vec<(u64, bool, u64)> {
        let per = self.ways * 4;
        let mut v = Vec::new();
        for (j, c) in self.data.chunks(2).enumerate() {
            let occ = c[0].load(Relaxed);
            if occ != 0 {
                v.push((occ, (2 * j) % per < 2 * self.ways, c[1].load(Relaxed)));
            }
        }
        v
    }
}

/// The three stones of a line of `pl` through its threat cell `t`.
#[inline]
pub fn line_stones(p: &Pos, pl: usize, t: usize) -> u64 {
    let g = geo();
    for &l in &g.cell_lines[t][..g.cell_nlines[t] as usize] {
        let s = l & p.stones[pl];
        if s.count_ones() == 3 && l & p.stones[pl ^ 1] == 0 {
            return s;
        }
    }
    unreachable!("no threat line through the cell")
}

/// Adds to `have` stones of `by` that keep the other player from completing
/// a line with one move: one per line that is full except for a playable
/// cell (a stone already in `have` serves if there is one).
#[inline]
pub fn witnesses(p: &Pos, by: usize, mut have: u64) -> u64 {
    let occ = p.occ();
    let pl = p.playable();
    // lines made of occupied and playable cells that are not full
    let mut ls = lines_within(occ | pl) & !lines_within(occ);
    let lines = &geo().lines;
    while ls != 0 {
        let l = lines[ls.trailing_zeros() as usize];
        ls &= ls - 1;
        if (l & pl).count_ones() == 1 {
            let w = l & p.stones[by];
            if w & have == 0 {
                have |= w & w.wrapping_neg();
            }
        }
    }
    have
}

/// Stones of `own` such that every line in `need` (a mask over line indices,
/// each containing an own stone) contains one of them.
#[inline]
pub fn cover(own: u64, mut need: u128) -> u64 {
    let g = geo();
    let mut keep = 0u64;
    // stones on several uncovered lines first
    for min in [3, 1] {
        let mut m = own & !keep;
        while m != 0 && need != 0 {
            let s = m.trailing_zeros() as usize;
            m &= m - 1;
            let c = g.cell_line_mask[s] & need;
            if c.count_ones() >= min {
                keep |= bit(s);
                need &= !c;
            }
        }
    }
    keep
}

/// The same occupancy with the stones `keep` for player `winner` and every
/// other stone for the opponent: the hardest position a pattern covers.
#[inline]
pub fn weakened(p: &Pos, winner: usize, keep: u64) -> Pos {
    let rest = p.occ() & !keep;
    if winner == 0 {
        Pos::from_stones(keep, rest)
    } else {
        Pos::from_stones(rest, keep)
    }
}

/// A reduced stone set of `winner` for a static rule that fired on `p`.
/// `fires` re-evaluates the rule; a set is accepted only if the rule still
/// fires on the weakened position, which by monotonicity proves the pattern.
/// Tried in turn: stones that keep every line blocked that no claimeven cell
/// of the winner blocks; stones that keep every line blocked that has a
/// winner stone; all stones.
pub fn rule_stones(p: &Pos, winner: usize, fires: impl Fn(&Pos) -> bool) -> u64 {
    let own = p.stones[winner];
    let occ = p.occ();
    let all: u128 = (1u128 << geo().lines.len()) - 1;
    // lines with a winner stone
    let need = all & !lines_within(!own);
    // upper cells of pairs in columns with an even number of empty cells
    let even = !(occ ^ (occ >> 16) ^ (occ >> 32) ^ (occ >> 48)) & 0xFFFF;
    let guard = !occ & 0xFFFF_0000_FFFF_0000 & rep(even);
    let k1 = cover(own, need & lines_within(!guard));
    if fires(&weakened(p, winner, k1)) {
        return k1;
    }
    let k2 = k1 | cover(own & !k1, need & lines_within(!k1));
    if k2 != own && fires(&weakened(p, winner, k2)) {
        return k2;
    }
    own
}
