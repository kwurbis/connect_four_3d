//! Idea 28, open point, measurement B: how far are early O wins from a
//! static rule? For every O win with X to move (`pos` lines of coverage.rs on
//! stdin), the smallest d such that O forces, within d O moves and against
//! every X reply, either a win or a position where a static O-win rule holds
//! (column pairs, or pairing/claimeven for X plus an O line on O's
//! follow-up cells). Small d: the rules suffice and O needs better move
//! ordering; large d: a new rule is needed.
//!
//! Run: grep '^pos' out/cov_L.txt | depth <columns> <max d>

#[path = "../27-game-family/family.rs"]
#[allow(dead_code)]
mod family;

use c43d::board::{rep, Pos};
use c43d::solver::{claimeven_refutes, pairing_refutes};
use family::Game;
use std::collections::{BTreeMap, HashMap};
use std::io::BufRead;

const ODD_LAYERS: u64 = 0xFFFF_0000_FFFF_0000;

struct D<'a> {
    g: &'a Game,
    memo: HashMap<(u64, u64, u8), bool>,
    nodes: u64,
}

impl D<'_> {
    /// a static rule says "O wins" (X to move, quiet)
    fn rule(&self, s: [u64; 2]) -> bool {
        let g = self.g;
        if g.pairs_o(s) {
            return true;
        }
        let occ = s[0] | s[1];
        let out = !g.mask;
        let pox = Pos { stones: [s[0], s[1] | out], threats: [0, 0], moves: occ.count_ones() + out.count_ones() };
        let fam_line = |b: u64| g.lines.iter().any(|&l| l & b == l);
        if claimeven_refutes(&pox, 0) && fam_line(s[1] | (!occ & g.mask & ODD_LAYERS)) {
            return true;
        }
        if pairing_refutes(&pox, 0) {
            let odd = (occ ^ (occ >> 16) ^ (occ >> 32) ^ (occ >> 48)) & 0xFFFF;
            let guard = !occ & ODD_LAYERS & rep(!odd & 0xFFFF) & g.mask;
            return fam_line(s[1] | guard);
        }
        false
    }

    /// X to move: does O reach a win or a rule position within d O moves?
    fn x(&mut self, s: [u64; 2], d: u8) -> bool {
        self.nodes += 1;
        let g = self.g;
        let occ = s[0] | s[1];
        let pl = g.playable(occ);
        if pl == 0 || g.threats(s[0], s[1]) & pl != 0 {
            return false;
        }
        let t_o = g.threats(s[1], s[0]) & !occ;
        let open = t_o & pl;
        if open & open.wrapping_sub(1) != 0 {
            return true; // two open O threats
        }
        if open == 0 && self.rule(s) {
            return true;
        }
        if d == 0 {
            return false;
        }
        if let Some(&r) = self.memo.get(&(s[0], s[1], d)) {
            return r;
        }
        let mut c = if open != 0 { open } else { pl };
        let mut r = true;
        while c != 0 {
            let m = c & c.wrapping_neg();
            c &= c - 1;
            // a move directly below an O threat loses at once
            if (m << 16) & t_o != 0 {
                continue;
            }
            if !self.o([s[0] | m, s[1]], d) {
                r = false;
                break;
            }
        }
        self.memo.insert((s[0], s[1], d), r);
        r
    }

    /// O to move, d O moves left (d >= 1)
    fn o(&mut self, s: [u64; 2], d: u8) -> bool {
        self.nodes += 1;
        let g = self.g;
        let occ = s[0] | s[1];
        let pl = g.playable(occ);
        if pl == 0 {
            return false;
        }
        if g.threats(s[1], s[0]) & pl != 0 {
            return true;
        }
        let t_x = g.threats(s[0], s[1]) & !occ;
        let open = t_x & pl;
        if open & open.wrapping_sub(1) != 0 {
            return false;
        }
        let mut c = if open != 0 { open } else { pl & !(t_x >> 16) };
        while c != 0 {
            let m = c & c.wrapping_neg();
            c &= c - 1;
            if self.x([s[0], s[1] | m], d - 1) {
                return true;
            }
        }
        false
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let cols: Vec<usize> = a[1].chars().map(|c| c.to_digit(16).unwrap() as usize).collect();
    let dmax: u8 = a[2].parse().unwrap();
    let g = Game::new(&cols);
    let mut dd = D { g: &g, memo: HashMap::new(), nodes: 0 };
    // stone band -> histogram over d = 0..=dmax, last slot: more than dmax
    let mut tab: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.len() < 6 || f[0] != "pos" || f[4] != "O" {
            continue;
        }
        let k: u32 = f[1].parse().unwrap();
        if k % 2 == 1 {
            continue;
        }
        let s = [u64::from_str_radix(f[2], 16).unwrap(), u64::from_str_radix(f[3], 16).unwrap()];
        let d = (0..=dmax).find(|&d| dd.x(s, d)).unwrap_or(dmax + 1);
        println!("depth {k} {} {} {d}", f[2], f[3]);
        tab.entry(k / 4 * 4).or_insert_with(|| vec![0; dmax as usize + 2])[d as usize] += 1;
        if dd.memo.len() > 50_000_000 {
            dd.memo.clear();
        }
    }
    let hdr: Vec<String> = (0..=dmax).map(|d| format!("d={d}")).collect();
    println!("# | stones | O wins | {} | d>{dmax} |", hdr.join(" | "));
    for (b, h) in &tab {
        let n: u32 = h.iter().sum();
        let cells: Vec<String> = h.iter().map(|&c| format!("{:.0} %", 100.0 * c as f64 / n as f64)).collect();
        println!("# | {b}–{} | {n} | {} |", b + 3, cells.join(" | "));
    }
    eprintln!("nodes {}", dd.nodes);
}
