//! Idea 32: independent check of an O win claimed by the main solver with
//! only some line classes counting. The solver only proposes O's moves;
//! the checker walks every X move and decides wins itself, from the list
//! of active lines (no tables, no rules, no normalization).
//!
//! Run: verify <classes, e.g. d> [moves as hex columns]

use c43d::board::{geo, set_active_lines, Pos, LAYER0};
use c43d::ntt::{KeyMode, NormTT};
use c43d::solver::{Config, Solver};
use std::collections::{HashMap, HashSet};

struct V {
    lines: Vec<u64>,
    /// cells of the active lines; other cells matter only as occupancy
    rel: u64,
    /// cells without a cell of an active line at or above them
    tempo: u64,
    tt: NormTT,
    rec: HashMap<(u64, u64, u8), u8>,
    done: HashSet<(u64, u64, u8)>,
    asked: u64,
}

impl V {
    /// Positions with the same key are the same game. A cell with no cell
    /// of an active line at or above it in its column is a pure tempo move:
    /// only the number of such empty, reachable cells counts. Other cells count by
    /// occupancy, cells of active lines also by colour. (The side to move
    /// follows from the key.)
    fn key(&self, x: u64, o: u64) -> (u64, u64, u8) {
        let occ = x | o;
        // empty tempo cells that are reachable: in columns whose other cells
        // are all filled (above an unfilled cell they are all empty anyway)
        let mut n = 0;
        for c in 0..16 {
            let col = 0x0001_0001_0001_0001u64 << c;
            let nt = col & !self.tempo;
            if occ & nt == nt {
                n += (!occ & col & self.tempo).count_ones();
            }
        }
        (occ & !self.tempo, x & self.rel, n as u8)
    }
    fn wins(&self, s: u64) -> bool {
        self.lines.iter().any(|&l| l & s == l)
    }
    /// empty playable cells that complete a line of `s`
    fn openings(&self, s: u64, occ: u64) -> u64 {
        let pl = !occ & ((occ << 16) | LAYER0);
        let mut t = 0;
        for &l in &self.lines {
            let rest = l & !s;
            if rest.count_ones() == 1 && rest & pl != 0 {
                t |= rest;
            }
        }
        t
    }
    /// O's move in (x, o), O to move: win, forced block, else the solver's choice
    fn o_move(&mut self, x: u64, o: u64) -> u64 {
        let occ = x | o;
        let w = self.openings(o, occ);
        if w != 0 {
            return w & w.wrapping_neg();
        }
        let b = self.openings(x, occ);
        if b != 0 {
            return b & b.wrapping_neg();
        }
        let k = self.key(x, o);
        if !self.rec.contains_key(&k) {
            self.asked += 1;
            let p = Pos::from_stones(x, o);
            let mut s = Solver::new(&self.tt, Config { attacker: 1, ..Default::default() });
            s.record = Some(HashMap::new());
            assert_eq!(s.solve(&p), Some(true), "solver: O does not win\n{}", p.to_string_board());
            for ((a, b), c) in s.record.take().unwrap() {
                let kk = self.key(a, b);
                self.rec.entry(kk).or_insert(c);
            }
            if !self.rec.contains_key(&k) {
                // settled without a recorded move (e.g. a table hit): try the moves
                let pl = !occ & ((occ << 16) | LAYER0);
                let c = (0..64).filter(|&i| pl >> i & 1 == 1).find(|&i| {
                    let mut s = Solver::new(&self.tt, Config { attacker: 1, ..Default::default() });
                    s.solve(&p.play(i)) == Some(true)
                });
                self.rec.insert(k, c.expect("no winning O move") as u8);
            }
        }
        let c = 1u64 << self.rec[&k];
        if c & self.tempo != 0 {
            // a tempo move of an equivalent position: any tempo move here
            let pl = !occ & ((occ << 16) | LAYER0) & self.tempo;
            return pl & pl.wrapping_neg();
        }
        c
    }
    /// O wins against every X play from (x, o), X to move
    fn check(&mut self, x: u64, o: u64) -> bool {
        if !self.done.insert(self.key(x, o)) {
            return true;
        }
        let occ = x | o;
        let mut m = !occ & ((occ << 16) | LAYER0);
        if m == 0 {
            return false;
        }
        while m != 0 {
            let b = m & m.wrapping_neg();
            m &= m - 1;
            let x2 = x | b;
            if self.wins(x2) {
                return false;
            }
            let occ2 = occ | b;
            if occ2 == !0 {
                return false;
            }
            let c = self.o_move(x2, o);
            assert!(c & !occ2 & ((occ2 << 16) | LAYER0) != 0, "illegal O move");
            let o2 = o | c;
            if self.wins(o2) {
                continue;
            }
            if !self.check(x2, o2) {
                return false;
            }
        }
        true
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    set_active_lines(&a[1]);
    let act = c43d::board::active_mask();
    let lines: Vec<u64> = geo().lines.iter().enumerate().filter(|&(i, _)| act >> i & 1 == 1).map(|(_, &l)| l).collect();
    let rel = lines.iter().fold(0, |a, &l| a | l);
    let mut tempo = 0u64;
    for i in 0..64 {
        let above = (i..64).step_by(16).fold(0u64, |a, j| a | 1 << j);
        if above & rel == 0 {
            tempo |= 1 << i;
        }
    }
    let p = Pos::from_moves(a.get(2).map(|s| s.as_str()).unwrap_or("")).unwrap();
    let mut v = V { lines, rel, tempo, tt: NormTT::new(1 << 28, KeyMode::Tempo), rec: HashMap::new(), done: HashSet::new(), asked: 0 };
    let t = std::time::Instant::now();
    let ok = v.check(p.stones[0], p.stones[1]);
    println!("{}: O wins against every X play: {ok} ({} positions checked, {} solver calls, {:.0} s)", a[1], v.done.len(), v.asked, t.elapsed().as_secs_f64());
}
