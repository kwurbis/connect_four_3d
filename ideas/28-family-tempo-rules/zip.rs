//! Idea 28, open point C: a more flexible pairing strategy for O ("zip-O").
//!
//! X to move. O fixes a pairing of all empty cells and answers every X move
//! in the partner cell. Allowed structure, per column: a bottom segment of
//! t "zipped" cells, then vertical pairs (X gets the lower, O the upper
//! cell). Two columns A, B are zipped with the same t: the i-th empty cell
//! of A is paired with the i-th empty cell of B (i < t). The parity of t
//! equals the parity of the empty cells of the column; a column with an
//! even number of empty cells may stay unzipped (t = 0).
//!
//! Valid under gravity: if X plays A_i, all cells of A below it are filled;
//! they are A_0..A_(i-1), whose partners B_0..B_(i-1) were filled at the
//! same time, so B_i is playable. A vertical pair is entered only from
//! below by X. Every X move therefore has a playable answer.
//!
//! So X gets exactly one cell of every pair. "X cannot win" if every X line
//! (no O stone) contains both cells of a pair. "O wins" if moreover, for
//! every choice of X, O gets a complete line (exact check, a small
//! hitting-set search). The board fills up, O's line with it.
//!
//! The column-pair rule (step 3) is the special case: only columns of odd
//! height are zipped, with t = 1. New: columns of even height may be zipped
//! too, so O can take cells on layers 1 and 3 and break X's rows there.
//!
//! Also "allis-O" (`allis::controller_wins`): Allis' rules refute every X
//! group with a compatible set that contains an Aftereven of O. Needs the
//! two-coloured filler (L, T, plus), argument `allis`.
//!
//! Run: grep '^pos' out/cov_L.txt | zip <columns> [allis]

#[path = "../27-game-family/family.rs"]
#[allow(dead_code)]
mod family;

use c43d::board::{geo, Pos};
use c43d::rng::Rng;
use family::Game;
use std::collections::BTreeMap;
use std::io::BufRead;

struct Z<'a> {
    g: &'a Game,
    s: [u64; 2],
    cols: Vec<usize>,
    h: [usize; 16],
    /// X lines (no O stone) not yet known to be blocked
    xl: Vec<u64>,
    found_nox: bool,
}

impl Z<'_> {
    fn cell(&self, c: usize, i: usize) -> u64 {
        1 << (c + 16 * (self.h[c] + i))
    }

    /// vertical pairs of column c above a zipped segment of length t: (lower, upper)
    fn vpairs(&self, c: usize, t: usize, out: &mut Vec<(u64, u64)>) {
        let e = 4 - self.h[c];
        let mut i = t;
        while i + 1 < e + 1 && i < e {
            out.push((self.cell(c, i), self.cell(c, i + 1)));
            i += 2;
        }
    }

    /// try all strategies for the columns cols[k..] not yet assigned
    fn rec(&mut self, k: usize, used: u16, cross: &mut Vec<(u64, u64)>, zl: &mut Vec<(usize, usize)>) -> bool {
        if k == self.cols.len() {
            return self.eval(cross, zl);
        }
        let c = self.cols[k];
        if used >> c & 1 == 1 {
            return self.rec(k + 1, used, cross, zl);
        }
        let ec = 4 - self.h[c];
        // unzipped
        if ec % 2 == 0 {
            zl.push((c, 0));
            if self.rec(k + 1, used | 1 << c, cross, zl) {
                return true;
            }
            zl.pop();
        }
        // zipped with a later column d
        for j in k + 1..self.cols.len() {
            let d = self.cols[j];
            let ed = 4 - self.h[d];
            if used >> d & 1 == 1 || ec % 2 != ed % 2 {
                continue;
            }
            let mut t = if ec % 2 == 1 { 1 } else { 2 };
            while t <= ec.min(ed) {
                let n0 = cross.len();
                for i in 0..t {
                    cross.push((self.cell(c, i), self.cell(d, i)));
                }
                zl.push((c, t));
                zl.push((d, t));
                if self.rec(k + 1, used | 1 << c | 1 << d, cross, zl) {
                    return true;
                }
                zl.truncate(zl.len() - 2);
                cross.truncate(n0);
                t += 2;
            }
        }
        false
    }

    fn eval(&mut self, cross: &[(u64, u64)], zl: &[(usize, usize)]) -> bool {
        let mut v = Vec::new();
        for &(c, t) in zl {
            self.vpairs(c, t, &mut v);
        }
        let both = |l: u64, (a, b): (u64, u64)| l & a != 0 && l & b != 0;
        // every X line contains both cells of a pair
        if !self.xl.iter().all(|&l| v.iter().chain(cross).any(|&p| both(l, p))) {
            return false;
        }
        self.found_nox = true;
        // O's sure cells: own stones and the upper cells of vertical pairs
        let sure = self.s[1] | v.iter().fold(0, |a, p| a | p.1);
        let cr: u64 = cross.iter().fold(0, |a, p| a | p.0 | p.1);
        // O lines that survive: only sure and cross cells, no complete pair
        // (X gets one cell of every pair inside)
        let mut need: Vec<Vec<(usize, bool)>> = Vec::new();
        for &l in &self.g.lines {
            if l & !(sure | cr) != 0 || cross.iter().any(|&p| both(l, p)) {
                continue;
            }
            // for each cross pair touching l: (pair, O needs the first cell)
            let n: Vec<(usize, bool)> = cross.iter().enumerate().filter(|(_, p)| l & (p.0 | p.1) != 0).map(|(i, p)| (i, l & p.0 != 0)).collect();
            if n.is_empty() {
                return true; // a line made of sure cells only
            }
            need.push(n);
        }
        if need.is_empty() {
            return false;
        }
        // X takes one cell of every cross pair; can X hit every O line?
        let mut pick: Vec<Option<bool>> = vec![None; cross.len()];
        !hit_all(&need, &mut pick, 0)
    }
}

/// can X choose (true = X takes the first cell) so that every line has a
/// pair where X takes the cell O needs?
fn hit_all(need: &[Vec<(usize, bool)>], pick: &mut Vec<Option<bool>>, from: usize) -> bool {
    // first line not yet hit
    let mut li = from;
    while li < need.len() && need[li].iter().any(|&(p, f)| pick[p] == Some(f)) {
        li += 1;
    }
    if li == need.len() {
        return true;
    }
    for &(p, f) in &need[li] {
        if pick[p].is_none() {
            pick[p] = Some(f);
            if hit_all(need, pick, li + 1) {
                pick[p] = None;
                return true;
            }
            pick[p] = None;
        }
    }
    false
}

/// (X cannot win, O wins) under some zip strategy
fn zip_rule(g: &Game, s: [u64; 2]) -> (bool, bool) {
    let occ = s[0] | s[1];
    let mut h = [0usize; 16];
    let cols: Vec<usize> = (0..16).filter(|&c| g.mask >> c & 1 == 1 && occ >> (c + 48) & 1 == 0).collect();
    for c in 0..16 {
        h[c] = (0..4).filter(|&z| occ >> (c + 16 * z) & 1 == 1).count();
    }
    let xl: Vec<u64> = g.lines.iter().copied().filter(|&l| l & s[1] == 0).collect();
    let mut z = Z { g, s, cols, h, xl, found_nox: false };
    let ow = z.rec(0, 0, &mut Vec::new(), &mut Vec::new());
    (z.found_nox || ow, ow)
}

/// two-coloured filler of the cells outside `mask` (as in coverage.rs)
fn filler(mask: u64, rng: &mut Rng) -> Option<(u64, u64)> {
    let outside = !mask;
    let edges: Vec<u64> = geo().lines.iter().map(|&l| l & outside).filter(|&f| f != 0).collect();
    for _ in 0..20 {
        let mut x = rng.next() & outside;
        for _ in 0..100_000 {
            let bad: Vec<u64> = edges.iter().copied().filter(|&f| f & x == 0 || f & !x == 0).collect();
            if bad.is_empty() {
                return Some((x, outside & !x));
            }
            let f = bad[rng.below(bad.len() as u64) as usize];
            let cells: Vec<usize> = (0..64).filter(|&i| f >> i & 1 == 1).collect();
            x ^= 1 << cells[rng.below(cells.len() as u64) as usize];
        }
    }
    None
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let cols: Vec<usize> = a[1].chars().map(|c| c.to_digit(16).unwrap() as usize).collect();
    let g = Game::new(&cols);
    // Allis' rules look at both sides' lines: only with a two-coloured filler
    let two = if a.get(2).map(|x| x == "allis").unwrap_or(false) { filler(g.mask, &mut Rng::new(1)) } else { None };
    // band -> [non-X-wins, old 'X cannot win', +zip-noX, O wins, old O rules, +pairs-O, +zip-O, wrong]
    let mut tab: BTreeMap<u32, [u32; 9]> = BTreeMap::new();
    let t0 = std::time::Instant::now();
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.len() < 6 || f[0] != "pos" {
            continue;
        }
        let k: u32 = f[1].parse().unwrap();
        if k % 2 == 1 {
            continue;
        }
        let s = [u64::from_str_radix(f[2], 16).unwrap(), u64::from_str_radix(f[3], 16).unwrap()];
        let v = f[4];
        let rules: Vec<&str> = f[5].split(',').collect();
        let old_nox = rules.iter().any(|r| ["claimeven", "pairing", "pairing+ae", "pairing2", "allis-def", "es-flat"].contains(r));
        let old_ow = rules.iter().any(|r| r.ends_with("-O"));
        let pairs_ow = g.pairs_o(s);
        let (nox, ow0) = zip_rule(&g, s);
        let aw = two.is_some_and(|(fx, fo)| c43d::allis::controller_wins(&Pos::from_stones(s[0] | fx, s[1] | fo)));
        let ow = ow0 || aw;
        println!("zip {k} {} {} {v} nox={nox} ow={ow0} pairs_o={pairs_ow} allis_o={aw}", f[2], f[3]);
        let t = tab.entry(k / 4 * 4).or_default();
        if (nox && v == "X") || (ow && v != "O") {
            t[7] += 1;
            println!("WRONG {line}");
        }
        if v != "X" {
            t[0] += 1;
            t[1] += old_nox as u32;
            t[2] += (old_nox || nox) as u32;
        }
        if v == "O" {
            t[3] += 1;
            t[4] += old_ow as u32;
            t[5] += (old_ow || pairs_ow) as u32;
            t[6] += (old_ow || pairs_ow || ow0) as u32;
            t[8] += (old_ow || pairs_ow || ow) as u32;
        }
    }
    println!("# {:.1} s", t0.elapsed().as_secs_f64());
    println!("# | stones | X does not win: old rules | with zip-noX | O wins: old rules | + column pairs | + zip-O | + allis-O | wrong |");
    let pc = |a: u32, b: u32| if b == 0 { "-".to_string() } else { format!("{:.0} %", 100.0 * a as f64 / b as f64) };
    for (b, t) in &tab {
        println!("# | {b}–{} | {} | {} | {} | {} | {} | {} | {} |", b + 3, pc(t[1], t[0]), pc(t[2], t[0]), pc(t[4], t[3]), pc(t[5], t[3]), pc(t[6], t[3]), pc(t[8], t[3]), t[7]);
    }
}
