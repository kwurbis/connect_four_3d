//! VICTOR-style knowledge-based evaluation (Allis 1988, "A Knowledge-based
//! Approach of Connect-Four", chapters 5–9), adapted to the 4x4x4 board.
//!
//! The controller of the Zugzwang (here the defender, i.e. the second player
//! of the remaining game: the attacker is to move and the number of empty
//! cells is even) tries to refute every *group* of the attacker (a line
//! without defender stones) with a set of compatible rule instances. If such
//! a set exists, the attacker cannot win.
//!
//! Rows: Allis counts rows from 1 at the bottom; odd rows are z = 0 and z = 2,
//! even rows z = 1 and z = 3.
//!
//! Rules (Allis ch. 6): Claimeven, Baseinverse, Vertical, Aftereven,
//! Lowinverse, Highinverse, Baseclaim, Before. Combination constraints
//! (ch. 7.4): 1 = square sets disjoint, 2 = no Claimeven below an inverse,
//! 3 = column-wise disjoint or equal, 4 = squares disjoint and the column
//! sets of the inverses disjoint or equal. The cover is found by backtracking
//! on the most constrained group (ch. 9.2).

use crate::board::{bit, geo, Pos};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Claimeven,
    Baseinverse,
    Vertical,
    Aftereven,
    Lowinverse,
    Highinverse,
    Baseclaim,
    Before,
}

#[derive(Clone, Debug)]
pub struct Solution {
    pub kind: Kind,
    /// all squares used by the rule
    pub squares: u64,
    /// Claimevens contained in the rule (lower squares), for constraint 2
    pub claimeven_lowers: u64,
    /// for inverses: the two columns
    pub inverse_cols: u32,
    /// groups (line indices) refuted
    pub solves: u128,
}

#[inline]
fn col_mask(c: usize) -> u64 {
    0x0001_0001_0001_0001u64 << c
}

/// Lines containing all cells of `cells`.
fn lines_containing_all(cells: u64) -> u128 {
    if cells.count_ones() == 2 {
        let a = cells.trailing_zeros() as usize;
        let b = 63 - cells.leading_zeros() as usize;
        let li = geo().pair_line[a * 64 + b];
        return if li == 255 { 0 } else { 1u128 << li };
    }
    let g = geo();
    let mut m = 0u128;
    for (i, &l) in g.lines.iter().enumerate() {
        if l & cells == cells {
            m |= 1u128 << i;
        }
    }
    m
}

/// Lines containing at least one cell of `cells`.
fn lines_meeting(cells: u64) -> u128 {
    let g = geo();
    let mut m = 0u128;
    let mut c = cells;
    while c != 0 {
        let i = c.trailing_zeros() as usize;
        c &= c - 1;
        m |= g.cell_line_mask[i];
    }
    m
}

/// Constraint 3: in every column the square sets are disjoint or equal.
fn columnwise_disjoint_or_equal(a: u64, b: u64) -> bool {
    let cols = |x: u64| (x | x >> 16 | x >> 32 | x >> 48) & 0xFFFF;
    let both = cols(a) & cols(b);
    (a ^ b) & crate::board::rep(both) == 0
}

/// Constraint 2: no Claimeven (of `a`) lies below the inverse squares of `inv`
/// in one of the inverse columns.
fn no_claimeven_below(claimeven_lowers: u64, inv: &Solution) -> bool {
    let mut c = claimeven_lowers;
    while c != 0 {
        let i = c.trailing_zeros() as usize;
        c &= c - 1;
        let col = i & 15;
        if inv.inverse_cols >> col & 1 == 1 {
            let inv_low = (inv.squares & col_mask(col)).trailing_zeros() as usize;
            if i < inv_low {
                return false;
            }
        }
    }
    true
}

fn compatible(a: &Solution, b: &Solution) -> bool {
    use Kind::*;
    let disjoint = a.squares & b.squares == 0;
    let (x, y) = if (a.kind as u8) >= (b.kind as u8) { (a, b) } else { (b, a) };
    let c2 = |inv: &Solution, other: &Solution| no_claimeven_below(other.claimeven_lowers, inv);
    let c3 = columnwise_disjoint_or_equal(a.squares, b.squares);
    let c4 = disjoint && (a.inverse_cols & b.inverse_cols == 0 || a.inverse_cols == b.inverse_cols);
    match (x.kind, y.kind) {
        (Aftereven, Aftereven) | (Before, Aftereven) | (Before, Before) => c3,
        (Lowinverse, Claimeven) | (Highinverse, Claimeven) => c2(x, y) && disjoint,
        (Lowinverse, Aftereven) | (Highinverse, Aftereven) => disjoint && c2(x, y),
        (Lowinverse, Lowinverse) | (Highinverse, Lowinverse) | (Highinverse, Highinverse) => c4,
        (Baseclaim, Lowinverse) | (Baseclaim, Highinverse) => disjoint && c2(y, x),
        (Before, Lowinverse) => c2(y, x) && c3,
        (Before, Highinverse) => disjoint && c2(y, x),
        _ => disjoint,
    }
}

/// All rule instances for the defender `d` (attacker `a = d ^ 1` to move).
pub fn solutions(pos: &Pos, d: usize) -> (Vec<Solution>, u128) {
    let g = geo();
    let a = d ^ 1;
    let occ = pos.occ();
    let empty = !occ;
    let playable = pos.playable();
    // problems: attacker groups
    let mut problems = 0u128;
    for (i, &l) in g.lines.iter().enumerate() {
        if l & pos.stones[d] == 0 {
            problems |= 1u128 << i;
        }
    }
    let mut sols: Vec<Solution> = Vec::new();
    let push = |s: Solution, sols: &mut Vec<Solution>| {
        if s.solves & problems != 0 {
            let mut s = s;
            s.solves &= problems;
            sols.push(s);
        }
    };
    // Claimeven: lower on an odd row (z = 0, 2), both empty
    let mut claimevens: Vec<(usize, usize)> = Vec::new(); // (lower, upper)
    for c in 0..16 {
        for z in [0usize, 2] {
            let (lo, up) = (c + 16 * z, c + 16 * (z + 1));
            if empty & bit(lo) != 0 && empty & bit(up) != 0 {
                claimevens.push((lo, up));
                push(
                    Solution {
                        kind: Kind::Claimeven,
                        squares: bit(lo) | bit(up),
                        claimeven_lowers: bit(lo),
                        inverse_cols: 0,
                        solves: g.cell_line_mask[up],
                    },
                    &mut sols,
                );
            }
        }
    }
    // Baseinverse: two directly playable squares
    let pl: Vec<usize> = (0..64).filter(|&i| playable & bit(i) != 0).collect();
    for i in 0..pl.len() {
        for j in i + 1..pl.len() {
            let sq = bit(pl[i]) | bit(pl[j]);
            push(
                Solution { kind: Kind::Baseinverse, squares: sq, claimeven_lowers: 0, inverse_cols: 0, solves: lines_containing_all(sq) },
                &mut sols,
            );
        }
    }
    // Vertical: two empty squares above each other, upper on an odd row (z = 2)
    let mut verticals: Vec<(usize, usize)> = Vec::new();
    for c in 0..16 {
        let (lo, up) = (c + 16, c + 32);
        if empty & bit(lo) != 0 && empty & bit(up) != 0 {
            verticals.push((lo, up));
            let sq = bit(lo) | bit(up);
            push(Solution { kind: Kind::Vertical, squares: sq, claimeven_lowers: 0, inverse_cols: 0, solves: lines_containing_all(sq) }, &mut sols);
        }
    }
    // Aftereven: defender group whose empty squares are all Claimeven uppers
    let claim_uppers: u64 = claimevens.iter().fold(0, |m, &(_, u)| m | bit(u));
    for &l in &g.lines {
        if l & pos.stones[a] != 0 {
            continue;
        }
        let e = l & empty;
        if e == 0 || e & !claim_uppers != 0 {
            continue;
        }
        let mut squares = 0u64;
        let mut lowers = 0u64;
        let mut solves = !0u128;
        let mut ce_solves = 0u128;
        let mut c = e;
        while c != 0 {
            let up = c.trailing_zeros() as usize;
            c &= c - 1;
            let lo = up - 16;
            squares |= bit(lo) | bit(up);
            lowers |= bit(lo);
            ce_solves |= g.cell_line_mask[up];
            // groups with a square above `up` in this column
            let above = col_mask(up & 15) & !((2u64 << up) - 1);
            solves &= lines_meeting(above);
        }
        push(Solution { kind: Kind::Aftereven, squares, claimeven_lowers: lowers, inverse_cols: 0, solves: solves | ce_solves }, &mut sols);
    }
    // Lowinverse: two columns with empty (z1, z2)
    for i in 0..verticals.len() {
        for j in i + 1..verticals.len() {
            let (l1, u1) = verticals[i];
            let (l2, u2) = verticals[j];
            let sq = bit(l1) | bit(u1) | bit(l2) | bit(u2);
            let solves = lines_containing_all(bit(u1) | bit(u2)) | lines_containing_all(bit(l1) | bit(u1)) | lines_containing_all(bit(l2) | bit(u2));
            push(
                Solution { kind: Kind::Lowinverse, squares: sq, claimeven_lowers: 0, inverse_cols: (1 << (l1 & 15)) | (1 << (l2 & 15)), solves },
                &mut sols,
            );
        }
    }
    // Highinverse: two columns with empty (z1, z2, z3)
    let hcols: Vec<usize> = (0..16).filter(|&c| empty & bit(c + 16) != 0 && empty & bit(c + 32) != 0 && empty & bit(c + 48) != 0).collect();
    for i in 0..hcols.len() {
        for j in i + 1..hcols.len() {
            let (c, d2) = (hcols[i], hcols[j]);
            let sq = (col_mask(c) | col_mask(d2)) & !0xFFFF;
            let mut solves = lines_containing_all(bit(c + 48) | bit(d2 + 48))
                | lines_containing_all(bit(c + 32) | bit(d2 + 32))
                | lines_containing_all(bit(c + 32) | bit(c + 48))
                | lines_containing_all(bit(d2 + 32) | bit(d2 + 48));
            if playable & bit(c + 16) != 0 {
                solves |= lines_containing_all(bit(c + 16) | bit(d2 + 48));
            }
            if playable & bit(d2 + 16) != 0 {
                solves |= lines_containing_all(bit(d2 + 16) | bit(c + 48));
            }
            push(Solution { kind: Kind::Highinverse, squares: sq, claimeven_lowers: 0, inverse_cols: (1 << c) | (1 << d2), solves }, &mut sols);
        }
    }
    // Baseclaim: three playable squares p1, p2, p3, the square above p2 even (p2 on z = 0 or 2)
    for &p2 in &pl {
        let s = p2 + 16;
        if p2 >= 48 || (p2 >> 4) % 2 != 0 || empty & bit(s) == 0 {
            continue;
        }
        for &p1 in &pl {
            if p1 == p2 {
                continue;
            }
            for &p3 in &pl {
                if p3 == p2 || p3 == p1 {
                    continue;
                }
                let solves = lines_containing_all(bit(p1) | bit(s)) | lines_containing_all(bit(p2) | bit(p3));
                push(
                    Solution {
                        kind: Kind::Baseclaim,
                        squares: bit(p1) | bit(p2) | bit(p3) | bit(s),
                        claimeven_lowers: bit(p2),
                        inverse_cols: 0,
                        solves,
                    },
                    &mut sols,
                );
            }
        }
    }
    // Before: defender group (no attacker stones), empty squares not on the top
    // row; each empty square e is covered by a Claimeven (if e is on an even
    // row and the square below is empty) or by the Vertical (e, e+16).
    for &l in &g.lines {
        if l & pos.stones[a] != 0 {
            continue;
        }
        let e = l & empty;
        if e == 0 || e & 0xFFFF_0000_0000_0000 != 0 {
            continue;
        }
        let cells: Vec<usize> = (0..64).filter(|&i| e & bit(i) != 0).collect();
        // successors of the empty squares
        let succ = cells.iter().fold(0u64, |m, &i| m | bit(i + 16));
        if succ & occ != 0 {
            continue;
        }
        let main = lines_containing_all(succ);
        // enumerate Claimeven/Vertical choices (at most 2^4)
        let n = cells.len();
        for mask in 0..(1u32 << n) {
            let mut ok = true;
            let mut squares = 0u64;
            let mut lowers = 0u64;
            let mut solves = main;
            for (k, &i) in cells.iter().enumerate() {
                let z = i >> 4;
                if mask >> k & 1 == 1 {
                    // Claimeven (i - 16, i): i on an even row (z odd), below empty
                    if z % 2 == 0 || empty & bit(i - 16) == 0 {
                        ok = false;
                        break;
                    }
                    squares |= bit(i - 16) | bit(i);
                    lowers |= bit(i - 16);
                    solves |= g.cell_line_mask[i];
                } else {
                    squares |= bit(i) | bit(i + 16);
                    solves |= lines_containing_all(bit(i) | bit(i + 16));
                }
            }
            if !ok || squares.count_ones() as usize != 2 * n {
                continue;
            }
            push(Solution { kind: Kind::Before, squares, claimeven_lowers: lowers, inverse_cols: 0, solves }, &mut sols);
        }
    }
    (sols, problems)
}

/// Does the defender (the player not to move) have a compatible set of rule
/// instances refuting all attacker groups? Only meaningful with an even
/// number of empty cells (the defender is the second player of the rest).
pub fn defender_holds(pos: &Pos) -> bool {
    if pos.moves % 2 != 0 {
        return false;
    }
    let d = pos.side() ^ 1;
    let (sols, problems) = solutions(pos, d);
    if problems == 0 {
        return true;
    }
    // every problem needs at least one solution
    let covered = sols.iter().fold(0u128, |m, s| m | s.solves);
    if problems & !covered != 0 {
        return false;
    }
    let n = sols.len();
    let words = n.div_ceil(64);
    // per problem: bitset of the solutions refuting it
    let mut prob_sols = vec![0u64; 76 * words];
    for (k, sol) in sols.iter().enumerate() {
        let mut m = sol.solves;
        while m != 0 {
            let li = m.trailing_zeros() as usize;
            m &= m - 1;
            prob_sols[li * words + k / 64] |= 1 << (k % 64);
        }
    }
    let mut allowed = vec![!0u64; words];
    if n % 64 != 0 {
        allowed[words - 1] = (1u64 << (n % 64)) - 1;
    }
    let mut ctx = Cover { sols: &sols, words, prob_sols, rows: vec![None; n], budget: 100_000 };
    ctx.cover(problems, &allowed)
}

struct Cover<'s> {
    sols: &'s [Solution],
    words: usize,
    prob_sols: Vec<u64>,
    /// lazily computed conflict rows
    rows: Vec<Option<Vec<u64>>>,
    budget: u32,
}

impl Cover<'_> {
    fn conflicts(&mut self, k: usize) -> &Vec<u64> {
        if self.rows[k].is_none() {
            let mut row = vec![0u64; self.words];
            for (j, other) in self.sols.iter().enumerate() {
                if j != k && !compatible(&self.sols[k], other) {
                    row[j / 64] |= 1 << (j % 64);
                }
            }
            self.rows[k] = Some(row);
        }
        self.rows[k].as_ref().unwrap()
    }

    fn cover(&mut self, problems: u128, allowed: &[u64]) -> bool {
        if problems == 0 {
            return true;
        }
        if self.budget == 0 {
            return false;
        }
        self.budget -= 1;
        let w = self.words;
        // most constrained problem
        let mut best = (usize::MAX, u32::MAX);
        let mut p = problems;
        while p != 0 {
            let li = p.trailing_zeros() as usize;
            p &= p - 1;
            let cnt: u32 = (0..w).map(|v| (allowed[v] & self.prob_sols[li * w + v]).count_ones()).sum();
            if cnt == 0 {
                return false;
            }
            if cnt < best.1 {
                best = (li, cnt);
            }
        }
        let li = best.0;
        let cands: Vec<u64> = (0..w).map(|v| allowed[v] & self.prob_sols[li * w + v]).collect();
        for (v, &word) in cands.iter().enumerate() {
            let mut m = word;
            while m != 0 {
                let k = v * 64 + m.trailing_zeros() as usize;
                m &= m - 1;
                let solves = self.sols[k].solves;
                let row = self.conflicts(k).clone();
                let next: Vec<u64> = (0..w).map(|x| allowed[x] & !row[x]).collect();
                if self.cover(problems & !solves, &next) {
                    return true;
                }
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::solver::{brute_force, pairing_refutes, Config, Solver};
    use crate::tt::{PaperTT, Replace};

    /// Every claim "X cannot win" must be confirmed by the plain solver.
    #[test]
    fn allis_refutations_are_sound() {
        let tt = PaperTT::new(1 << 29, Replace::TwoBig);
        let mut rng = crate::rng::Rng::new(31);
        let (mut claims, mut beyond_pairing, mut tested) = (0, 0, 0);
        for i in 0..20000 {
            let d = 2 * (14 + (i % 12) as u32); // X to move, even number of stones
            let p = crate::positions::random_position(&mut rng, d);
            if p.threats[0] & p.playable() != 0 {
                continue; // X wins at once
            }
            tested += 1;
            if !defender_holds(&p) {
                continue;
            }
            claims += 1;
            if !pairing_refutes(&p, 0) {
                beyond_pairing += 1;
            }
            let x_wins = if d >= 50 {
                brute_force(&p) == 1
            } else {
                Solver::new(&tt, Config { attacker: 0, ..Default::default() }).solve(&p).unwrap()
            };
            assert!(!x_wins, "unsound Allis refutation:\n{}", p.to_string_board());
        }
        eprintln!("tested {tested}, Allis claims {claims}, not found by the pairing rule: {beyond_pairing}");
        assert!(claims > 0);
    }
}
