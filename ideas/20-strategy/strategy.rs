//! Does X win the middle game with a fixed strategy? Samples the positions a
//! proof has to search at given stone counts (O to move, X wins), then
//! re-proves each one with X restricted to a strategy and O free:
//!
//! * `follow`: X answers on top of O's move (follow-up); wins, blocks and
//!   moves that would give O an opening override it; when follow-up is
//!   impossible (O filled a column), X may choose any move (search).
//! * `pure`: as `follow`, but the free move is the best by move ordering:
//!   X never searches.
//! * `full`: X unrestricted (the same search without the strategy), as
//!   reference for the cost.
//!
//! Restricting X is sound: a win of the restricted X is a win. All three use
//! the parity rules at the leaves.
//!
//! Run: cargo run --release --example strategy -- <moves> <stones,...> [budget]

use c43d::board::{bit, Pos};
use c43d::ntt::{KeyMode, NormTT};
use c43d::solver::{move_score, odd_threat2_wins, pairing_ae_refutes, two_odd_threats_wins, Config, Solver};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Follow,
    Pure,
    Full,
}

struct R {
    mode: Mode,
    memo: HashMap<(u64, u64, u8), bool>,
    nodes: u64,
    budget: u64,
    free: u64,
}

impl R {
    /// X wins (with the strategy) from `p`; `last` is O's last move (255: none).
    fn x(&mut self, p: &Pos, last: u8) -> Option<bool> {
        self.nodes += 1;
        if self.nodes > self.budget {
            return None;
        }
        let pl = p.playable();
        if p.threats[0] & pl != 0 {
            return Some(true);
        }
        if p.moves >= 63 {
            return Some(false);
        }
        let oo = p.threats[1] & pl;
        if oo != 0 {
            if oo & (oo - 1) != 0 || (oo << 16) & p.threats[1] != 0 {
                return Some(false);
            }
            return self.o(&p.play(oo.trailing_zeros() as usize));
        }
        let key = (p.stones[0], p.stones[1], if self.mode == Mode::Full { 255 } else { last });
        if let Some(&v) = self.memo.get(&key) {
            return Some(v);
        }
        if pairing_ae_refutes(p, 0) {
            return Some(false);
        }
        let safe = pl & !(p.threats[1] >> 16);
        let mut moves: Vec<usize> = Vec::new();
        if self.mode != Mode::Full && last < 48 && safe & bit(last as usize + 16) != 0 {
            moves.push(last as usize + 16);
        } else {
            let mut c = safe;
            while c != 0 {
                let m = c.trailing_zeros() as usize;
                c &= c - 1;
                moves.push(m);
            }
            moves.sort_by_key(|&m| std::cmp::Reverse(move_score(p, m, pl)));
            if self.mode == Mode::Pure {
                moves.truncate(1);
            }
            if self.mode != Mode::Full {
                self.free += 1;
            }
        }
        let mut r = false;
        for m in moves {
            if self.o(&p.play(m))? {
                r = true;
                break;
            }
        }
        self.memo.insert(key, r);
        Some(r)
    }

    fn o(&mut self, p: &Pos) -> Option<bool> {
        self.nodes += 1;
        if self.nodes > self.budget {
            return None;
        }
        let pl = p.playable();
        if p.threats[1] & pl != 0 {
            return Some(false);
        }
        if p.moves >= 63 {
            return Some(false);
        }
        let xo = p.threats[0] & pl;
        if xo != 0 {
            if xo & (xo - 1) != 0 || (xo << 16) & p.threats[0] != 0 {
                return Some(true);
            }
            let m = xo.trailing_zeros() as usize;
            return self.x(&p.play(m), m as u8);
        }
        if odd_threat2_wins(p, true) || two_odd_threats_wins(p) {
            return Some(true);
        }
        if pairing_ae_refutes(p, 0) {
            return Some(false);
        }
        let mut c = pl & !(p.threats[0] >> 16);
        while c != 0 {
            let m = c.trailing_zeros() as usize;
            c &= c - 1;
            if !self.x(&p.play(m), m as u8)? {
                return Some(false);
            }
        }
        Some(true)
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let p = Pos::from_moves(&args[1]).unwrap();
    let stones: Vec<u32> = args[2].split(',').map(|s| s.parse().unwrap()).collect();
    let budget: u64 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(1_000_000);
    println!("{}: budget {budget} nodes per position and mode", args[1]);
    println!("stones  positions  | strategy wins: follow  pure | nodes (median): proof subtree  full  follow  pure | free moves per follow win");
    for &at in &stones {
        let tt = NormTT::new(1 << 28, KeyMode::Tempo);
        let cfg = Config { attacker: 0, pairing: true, oddthreat: true, oddthreat2: true, xae: true, aftereven: true, twothreats: true, ..Default::default() };
        let mut s = Solver::new(&tt, cfg);
        s.sample_moves = at;
        s.solve(&p).unwrap();
        // X-win positions with O to move, at most 300 (evenly spread)
        let all: Vec<(Pos, u64)> = s.samples.iter().filter(|x| x.1 && x.0.side() == 1).map(|x| (x.0, x.2)).collect();
        let step = (all.len() / 300).max(1);
        let sample: Vec<(Pos, u64)> = all.iter().step_by(step).take(300).copied().collect();
        let mut wins = [0usize; 3];
        let mut costs: [Vec<u64>; 4] = Default::default();
        let mut free = 0u64;
        for (q, n) in &sample {
            costs[0].push(*n);
            for (i, mode) in [Mode::Full, Mode::Follow, Mode::Pure].into_iter().enumerate() {
                let mut r = R { mode, memo: HashMap::new(), nodes: 0, budget, free: 0 };
                let v = r.o(q);
                costs[i + 1].push(r.nodes);
                if v == Some(true) {
                    wins[i] += 1;
                    if mode == Mode::Follow {
                        free += r.free;
                    }
                }
            }
        }
        let med = |v: &mut Vec<u64>| {
            v.sort();
            v.get(v.len() / 2).copied().unwrap_or(0)
        };
        let k = sample.len().max(1) as f64;
        println!(
            "{at:6}  {:9}  | full {:5.1}%  follow {:5.1}%  pure {:5.1}% | {:8} {:8} {:8} {:8} | {:.1}",
            sample.len(),
            100.0 * wins[0] as f64 / k,
            100.0 * wins[1] as f64 / k,
            100.0 * wins[2] as f64 / k,
            med(&mut costs[0]),
            med(&mut costs[1]),
            med(&mut costs[2]),
            med(&mut costs[3]),
            free as f64 / wins[1].max(1) as f64
        );
    }
}
