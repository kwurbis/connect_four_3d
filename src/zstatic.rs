//! A sound endgame rule from the zugzwang game of idea 26 (idea 30).
//!
//! A player F is *frozen* if F can never get a new threat: every line
//! without a stone of the other player has at most one empty cell. Then F's
//! wins are exactly its current threat cells, for the rest of the game.
//!
//! The *half-static game* for a beneficiary B (`Static::value`): the real
//! game, except that B wins only on its current threat cells (B's new
//! threats do not count). If F = the other player is frozen, this is the
//! static game of idea 26. Soundness, for attacker A and defender D:
//!
//! * B = A, and A wins the half-static game => A wins the real game.
//!   D's wins are the same in both games, A's wins in the half-static game
//!   are real wins, so A's winning strategy works unchanged.
//! * B = D, and A does not win the half-static game => A cannot win.
//!   A's wins are the same in both games; D's strategy that keeps A from
//!   winning does so in the real game too (which may only end earlier,
//!   with a win of D).

use crate::board::{geo, lines_within, threat_cells, Pos, LAYER0};
const MEMO_BITS: u32 = 14;
const MEMO: usize = 1 << MEMO_BITS;

/// True if player `f` can never get a new threat in `pos`.
pub fn frozen(pos: &Pos, f: usize) -> bool {
    let empty = !pos.occ();
    let mut m = lines_within(pos.stones[f] | empty);
    let lines = &geo().lines;
    while m != 0 {
        let i = m.trailing_zeros() as usize;
        m &= m - 1;
        if (lines[i] & empty).count_ones() >= 2 {
            return false;
        }
    }
    true
}

/// Exact solver of the half-static game for a beneficiary B: B wins only
/// on its current threat cells (its new threats do not count), the other
/// player F plays the real game (its threats are recomputed from its
/// stones). If F is frozen, this is the static game.
///
/// * B wins the half-static game => B wins the real game (F's wins are
///   exact, B's are a subset of the real ones).
/// * B = defender and the attacker F does not win the half-static game =>
///   F cannot win the real game (the defender is weaker in it).
///
/// Columns without a cell of a live line of F or a threat cell of B are
/// pooled: their empty cells are interchangeable tempo moves.
pub struct Static {
    /// direct-mapped memo: (occ, F stones on live cells, pool, stamp), value
    memo: Vec<(u64, u64, u32, i8)>,
    stamp: u32,
    b: usize,
    tb: u64,
    live: u64,
    nodes: u64,
    budget: u64,
    /// solves and their nodes, summed over all calls
    pub calls: u64,
    pub total: u64,
}

impl Static {
    pub fn new() -> Self {
        Static { memo: Vec::new(), stamp: 0, b: 0, tb: 0, live: 0, nodes: 0, budget: 0, calls: 0, total: 0 }
    }

    /// Value of the half-static game of `pos` for the beneficiary `b` (1: b
    /// wins, 0: draw, -1: the other player wins); None if more than
    /// `budget` nodes would be needed.
    pub fn value(&mut self, pos: &Pos, b: usize, budget: u64) -> Option<i8> {
        let occ = pos.occ();
        let empty = !occ;
        let f = b ^ 1;
        // cells of the live lines of F (no stone of B)
        let mut live = 0u64;
        let mut m = lines_within(pos.stones[f] | empty);
        let lines = &geo().lines;
        while m != 0 {
            let i = m.trailing_zeros() as usize;
            m &= m - 1;
            live |= lines[i];
        }
        live &= empty;
        let tb = pos.threats[b] & empty;
        let rel = live | tb;
        let mut c16 = 0u64;
        for z in 0..4 {
            c16 |= (rel >> (16 * z)) & 0xFFFF;
        }
        let cols = c16 * 0x0001_0001_0001_0001;
        let pool = (empty & !cols).count_ones() as u8;
        if self.memo.is_empty() {
            // allocated on first use: a solver is built for every df-pn probe,
            // most never call this rule (idea 41: the eager 393 KB memset was
            // 15 % of all instructions)
            self.memo = vec![(0, 0, 0, 0); MEMO];
        }
        self.stamp = self.stamp.wrapping_add(1);
        if self.stamp == 0 {
            self.memo.iter_mut().for_each(|e| e.2 = 0);
            self.stamp = 1;
        }
        self.b = b;
        self.tb = tb;
        self.live = live;
        self.nodes = 0;
        self.budget = budget;
        let me = pos.side();
        let v = self.negamax(occ | !cols, pos.stones[f], pool, me);
        self.calls += 1;
        self.total += self.nodes;
        let v = v?;
        Some(if me == b { v } else { -v })
    }

    /// Nodes of the last `value` call.
    pub fn nodes(&self) -> u64 {
        self.nodes
    }

    /// Value for the player to move `me`; `occ` has all pooled cells set,
    /// `fst` holds the stones of F.
    fn negamax(&mut self, occ: u64, fst: u64, pool: u8, me: usize) -> Option<i8> {
        self.nodes += 1;
        if self.nodes > self.budget {
            return None;
        }
        let opp = me ^ 1;
        let empty = !occ;
        let playable = empty & ((occ << 16) | LAYER0);
        let tf = threat_cells(fst) & empty;
        let tb = self.tb & empty;
        let (tme, topp) = if me == self.b { (tb, tf) } else { (tf, tb) };
        if tme & playable != 0 {
            return Some(1);
        }
        let open = topp & playable;
        if open & (open.wrapping_sub(1)) != 0 {
            return Some(-1);
        }
        if playable == 0 && pool == 0 {
            return Some(0);
        }
        let fl = fst & self.live;
        let tag = self.stamp << 8 | pool as u32;
        let slot = ((occ ^ fl.rotate_left(29) ^ (pool as u64) << 7).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> (64 - MEMO_BITS)) as usize;
        let e = self.memo[slot];
        if e.0 == occ && e.1 == fl && e.2 == tag {
            return Some(e.3);
        }
        let fme = me != self.b;
        let mine = |c: u64| if fme { fst | c } else { fst };
        let mut best: i8 = -1;
        if open != 0 {
            // forced block
            best = -self.negamax(occ | open, mine(open), pool, opp)?;
        } else {
            let mut cand = playable & !(topp >> 16);
            while cand != 0 {
                let c = cand & cand.wrapping_neg();
                cand &= cand - 1;
                let v = -self.negamax(occ | c, mine(c), pool, opp)?;
                if v > best {
                    best = v;
                    if best == 1 {
                        break;
                    }
                }
            }
            if best < 1 && pool > 0 {
                let v = -self.negamax(occ, fst, pool - 1, opp)?;
                best = best.max(v);
            }
            // without a safe move every move hands the opponent a win
        }
        self.memo[slot] = (occ, fl, tag, best);
        Some(best)
    }
}

impl Default for Static {
    fn default() -> Self {
        Self::new()
    }
}

/// The rule for attacker `a`: Some(result of the real search) if it decides
/// `pos`, else None. `pos` must not have a playable threat of the player to
/// move. With `strict`, only when a side is frozen (the static game).
pub fn rule(st: &mut Static, pos: &Pos, a: usize, budget: u64, strict: bool) -> Option<bool> {
    let (fd, fa) = if strict { (frozen(pos, a ^ 1), frozen(pos, a)) } else { (true, true) };
    if fd && st.value(pos, a, budget) == Some(1) {
        return Some(true);
    }
    if fa && matches!(st.value(pos, a ^ 1, budget), Some(v) if v >= 0) {
        return Some(false);
    }
    None
}
