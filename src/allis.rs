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
    solutions_excluding(pos, d, 0)
}

/// Rule instances for the controller `d`, using no squares of `excluded`
/// (they are treated as unavailable). Problems: groups of the opponent.
pub fn solutions_excluding(pos: &Pos, d: usize, excluded: u64) -> (Vec<Solution>, u128) {
    solutions_impl(pos, d, excluded, false)
}

/// `keep_ae`: keep every Aftereven, even one that refutes no attacker group
/// (for `controller_wins`).
fn solutions_impl(pos: &Pos, d: usize, excluded: u64, keep_ae: bool) -> (Vec<Solution>, u128) {
    let g = geo();
    let a = d ^ 1;
    let occ = pos.occ() | excluded;
    let empty = !occ;
    let playable = pos.playable() & !excluded;
    // problems: attacker groups
    let mut problems = 0u128;
    for (i, &l) in g.lines.iter().enumerate() {
        if l & pos.stones[d] == 0 {
            problems |= 1u128 << i;
        }
    }
    let mut sols: Vec<Solution> = Vec::new();
    let push = |s: Solution, sols: &mut Vec<Solution>| {
        if s.solves & problems != 0 || (keep_ae && s.kind == Kind::Aftereven) {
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
        // excluded squares stay empty but the defender never gets them
        if l & pos.stones[a] != 0 || l & excluded != 0 {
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
        // excluded squares stay empty but the defender never gets them
        if l & pos.stones[a] != 0 || l & excluded != 0 {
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
    solve_cover(sols, problems, pos, 0)
}

/// Does the controller (the player not to move, even number of empty cells)
/// win? Idea 28: a compatible set of rule instances refutes every attacker
/// group and contains an Aftereven. Under the controller's strategy the
/// attacker completes no group, the board fills up, and the controller gets
/// the Claimeven upper squares of the Aftereven, i.e. its whole group.
pub fn controller_wins(pos: &Pos) -> bool {
    if pos.moves % 2 != 0 {
        return false;
    }
    let d = pos.side() ^ 1;
    let (mut sols, problems) = solutions_impl(pos, d, 0, true);
    // pseudo problem 76: "some Aftereven is chosen"
    const AE: u128 = 1 << 76;
    let mut any = false;
    for x in sols.iter_mut() {
        if x.kind == Kind::Aftereven {
            x.solves |= AE;
            any = true;
        }
    }
    any && solve_cover(sols, problems | AE, pos, 0)
}

/// Allis §8.2 adapted: O to move, X has an odd threat at (c, 2) in a column
/// holding exactly one stone. X controls the Zugzwang on the rest of the
/// board (the column keeps three squares in reserve). O never gets (c, 2) or
/// (c, 3): when O plays (c, 1), X completes the threat. If X refutes every
/// remaining O group with rules on squares outside column c, X wins.
pub fn odd_threat_holds(pos: &Pos) -> bool {
    if pos.side() != 1 {
        return false;
    }
    let occ = pos.occ();
    let cands = occ & !(occ >> 16) & (pos.threats[0] >> 32) & 0xFFFF;
    let mut m = cands;
    while m != 0 {
        let c = m.trailing_zeros() as usize;
        m &= m - 1;
        let column = col_mask(c) & !occ;
        let (sols, problems) = solutions_excluding(pos, 0, column);
        // O groups through (c, 2) or (c, 3) can never be completed
        let dead = lines_meeting(bit(c + 32) | bit(c + 48));
        if solve_cover(sols, problems & !dead, pos, column) {
            return true;
        }
    }
    false
}

fn solve_cover(sols: Vec<Solution>, problems: u128, pos: &Pos, excluded: u64) -> bool {
    let occ = pos.occ() | excluded;
    let empty = !occ;
    let mut odd_cols = 0u32;
    let mut odd_lowest = 0u64;
    for c in 0..16 {
        let e = empty & col_mask(c);
        if e.count_ones() % 2 == 1 {
            odd_cols |= 1 << c;
            odd_lowest |= e & e.wrapping_neg();
        }
    }
    let covered = sols.iter().fold(0u128, |m, s| m | s.solves);
    if problems & !covered != 0 {
        return false;
    }
    let n = sols.len();
    let words = n.div_ceil(64);
    // per problem: bitset of the solutions refuting it
    // 76 lines plus the pseudo problem of `controller_wins`
    let mut prob_sols = vec![0u64; 77 * words];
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
    let sols: Vec<Solution> = sols.into_iter().map(|mut x| { x.solves &= problems; x }).collect();
    let mut ctx = Cover { sols: &sols, odd_cols, odd_lowest, words, prob_sols, rows: vec![None; n], budget: 100_000, chosen: Vec::new() };
    let r = ctx.cover(problems, &allowed);
    if r && std::env::var("ALLIS_DEBUG").is_ok() {
        for &k in &ctx.chosen {
            let x = &sols[k];
            let cells: Vec<String> = (0..64).filter(|&i| x.squares >> i & 1 == 1).map(|i| format!("({:x},{})", i & 15, i >> 4)).collect();
            eprintln!("  {:?} {}", x.kind, cells.join(" "));
        }
    }
    r
}

struct Cover<'s> {
    sols: &'s [Solution],
    /// columns with an odd number of available empty squares, and their
    /// lowest (playable) squares: they must be paired (Allis §4.4) or be
    /// covered by an inverse.
    odd_cols: u32,
    odd_lowest: u64,
    words: usize,
    prob_sols: Vec<u64>,
    /// lazily computed conflict rows
    rows: Vec<Option<Vec<u64>>>,
    budget: u32,
    pub chosen: Vec<usize>,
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

    /// Allis §4.4: every odd column not covered by a chosen inverse keeps its
    /// lowest square free of other rules, so the controller can pair the
    /// playable squares of the odd columns.
    fn parity_ok(&self) -> bool {
        let mut cols = self.odd_cols;
        let mut used = 0u64;
        for &k in &self.chosen {
            let x = &self.sols[k];
            if matches!(x.kind, Kind::Lowinverse | Kind::Highinverse) {
                cols &= !x.inverse_cols;
            }
            used |= x.squares;
        }
        let lowest = self.odd_lowest & crate::board::rep(cols as u64);
        lowest & used == 0
    }

    fn cover(&mut self, problems: u128, allowed: &[u64]) -> bool {
        if problems == 0 {
            return self.parity_ok();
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
                self.chosen.push(k);
                if self.cover(problems & !solves, &next) {
                    return true;
                }
                self.chosen.pop();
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

#[cfg(test)]
mod odd_threat_tests {
    use super::*;
    use crate::solver::{odd_threat2_wins, Config, Solver};
    use crate::tt::{PaperTT, Replace};

    #[test]
    fn allis_odd_threat_sound() {
        let tt = PaperTT::new(1 << 29, Replace::TwoBig);
        let mut rng = crate::rng::Rng::new(41);
        let (mut claims, mut beyond) = (0, 0);
        for i in 0..200_000 {
            let d = 2 * (12 + (i % 13) as u32) + 1; // O to move
            let p = crate::positions::random_position(&mut rng, d);
            if p.threats[1] & p.playable() != 0 || !odd_threat_holds(&p) {
                continue;
            }
            claims += 1;
            if !odd_threat2_wins(&p, true) {
                beyond += 1;
            }
            let x_wins = Solver::new(&tt, Config { attacker: 0, ..Default::default() }).solve(&p).unwrap();
            assert!(x_wins, "unsound odd-threat claim:\n{}", p.to_string_board());
        }
        eprintln!("Allis odd-threat claims {claims}, beyond rule 5 + aftereven: {beyond}");
        assert!(claims > 0);
    }
}

#[cfg(test)]
mod counterexample {
    use crate::board::{bit, Pos};

    fn parse(rows: [&str; 4]) -> Pos {
        // rows[z] = 4 groups "y0 y1 y2 y3" of 4 chars (x = 0..3)
        let (mut x, mut o) = (0u64, 0u64);
        for (z, r) in rows.iter().enumerate() {
            for (y, grp) in r.split_whitespace().enumerate() {
                for (xx, ch) in grp.chars().enumerate() {
                    let i = xx + 4 * y + 16 * z;
                    match ch {
                        'X' => x |= bit(i),
                        'O' => o |= bit(i),
                        _ => {}
                    }
                }
            }
        }
        let mut p = Pos { stones: [x, o], threats: [0, 0], moves: (x | o).count_ones() };
        p.threats = p.recompute_threats();
        p
    }

    #[test]
    #[ignore]
    fn inspect2() {
        use crate::solver::{Config, Solver};
        use crate::tt::{PaperTT, Replace};
        let p = parse(["XXOX XOXO O.XO OOOX", "OXOO XOXO ..XX XXOO", ".O.X ..X. ...X XOO.", ".... ..O. .... X.X."]);
        eprintln!("{}side {} moves {}", p.to_string_board(), p.side(), p.moves);
        eprintln!("X threats: {:?}", (0..64).filter(|&i| p.threats[0] >> i & 1 == 1).map(|i| (i & 15, i >> 4)).collect::<Vec<_>>());
        eprintln!("O threats: {:?}", (0..64).filter(|&i| p.threats[1] >> i & 1 == 1).map(|i| (i & 15, i >> 4)).collect::<Vec<_>>());
        eprintln!("odd_threat_holds = {}", super::odd_threat_holds(&p));
        let tt = PaperTT::new(1 << 29, Replace::TwoBig);
        let q = p.play(2 + 32); // O plays (2, 2)
        eprintln!("after O (2,2): X threats {:?}  O threats {:?}",
            (0..64).filter(|&i| q.threats[0] >> i & 1 == 1).map(|i| (i & 15, i >> 4)).collect::<Vec<_>>(),
            (0..64).filter(|&i| q.threats[1] >> i & 1 == 1).map(|i| (i & 15, i >> 4)).collect::<Vec<_>>());
        let pl = q.playable();
        for c in 0..64 {
            if pl >> c & 1 == 1 {
                let r = q.play(c);
                let xw = Solver::new(&tt, Config { attacker: 0, ..Default::default() }).solve(&r).unwrap();
                eprintln!("  X replies {:x} (z={}): X wins = {xw}", c & 15, c >> 4);
                if c == 2 + 48 {
                    // after the claimeven reply, show O's refutations
                    let pl2 = r.playable();
                    for c2 in 0..64 {
                        if pl2 >> c2 & 1 == 1 {
                            let t = r.play(c2);
                            let xw2 = Solver::new(&tt, Config { attacker: 0, ..Default::default() }).solve(&t).unwrap();
                            eprintln!("      O then {:x} (z={}): X wins = {xw2}", c2 & 15, c2 >> 4);
                        }
                    }
                }
            }
        }
    }


    #[test]
    #[ignore]
    fn inspect3() {
        let p = parse(["XXOX XOXO O.XO OOOX", "OXOO XOXO ..XX XXOO", ".O.X ..X. ...X XOO.", ".... ..O. .... X.X."]);
        let show = |q: &Pos, s: &str| eprintln!("{s}: X threats {:?}  O threats {:?}  playable {:?}",
            (0..64).filter(|&i| q.threats[0] >> i & 1 == 1).map(|i| (i & 15, i >> 4)).collect::<Vec<_>>(),
            (0..64).filter(|&i| q.threats[1] >> i & 1 == 1).map(|i| (i & 15, i >> 4)).collect::<Vec<_>>(),
            (0..64).filter(|&i| q.playable() >> i & 1 == 1).map(|i| (i & 15, i >> 4)).collect::<Vec<_>>());
        let q = p.play(2 + 32).play(2 + 48);
        show(&q, "O(2,2) X(2,3)");
        for m in [5 + 32, 7 + 32] {
            let r = q.play(m);
            show(&r, &format!("  then O ({:x},2)", m & 15));
            let pl = r.playable();
            for c in 0..64 {
                if pl >> c & 1 == 1 {
                    eprintln!("    X ({:x},{}) -> brute {}", c & 15, c >> 4, crate::solver::brute_force(&r.play(c)));
                }
            }
        }
    }

    #[test]
    #[ignore]
    fn inspect() {
        let p = parse(["OXXX XOOO OXXO OXXO", "OOXX O.OX X.XO OXXX", "XOX. X... ..XO .XOX", "OXO. .... ..OX .OOO"]);
        eprintln!("{}side {} moves {}", p.to_string_board(), p.side(), p.moves);
        eprintln!("odd_threat_holds = {}", super::odd_threat_holds(&p));
        eprintln!("brute force value (+1 X wins) = {}", crate::solver::brute_force(&p));
        eprintln!("X threats: {:?}", (0..64).filter(|&i| p.threats[0] >> i & 1 == 1).map(|i| (i & 15, i >> 4)).collect::<Vec<_>>());
        eprintln!("O threats: {:?}", (0..64).filter(|&i| p.threats[1] >> i & 1 == 1).map(|i| (i & 15, i >> 4)).collect::<Vec<_>>());
        let pl = p.playable();
        for c in 0..64 {
            if pl >> c & 1 == 1 {
                let q = p.play(c);
                eprintln!("O plays column {} (z={}): value {}", c & 15, c >> 4, crate::solver::brute_force(&q));
            }
        }
    }
}
