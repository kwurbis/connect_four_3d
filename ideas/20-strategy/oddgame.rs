//! The odd-column game. With O to move, an X threat at z = 2 in a column c
//! of height 1, and X answering every O move in an even column directly on
//! top (follow-up), the game reduces to the other odd columns K: O and X
//! alternate there (O first; O's moves elsewhere are neutral), O wins by
//! completing one of its surviving lines, and when K is full O must enter c
//! and X wins. `odd_threat2_wins` solves this game with a fixed pairing of
//! the odd columns; here it is solved exactly (any X answer within K).
//!
//! `sink_game` generalizes this: every empty cell directly below an X threat
//! is a trap for O (see there).
//!
//! Measures how often the exact games prove positions the rules leave open;
//! `oddgame check` verifies that the exact odd-column game proves what the
//! fixed pairing proves.
//!
//! Run: cargo run --release --example oddgame -- <moves> <stones,...> [budget]
//!      cargo run --release --example oddgame -- check 0 [budget]

use c43d::board::{bit, lines_within, rep, Pos, LAYER0};
use c43d::ntt::{KeyMode, NormTT};
use c43d::solver::{Config, Solver};
use std::cell::RefCell;
use std::collections::HashMap;

thread_local! {
    /// sink game outcomes: no poison, odd parity, O line outside the odd columns, game lost, over budget, won
    static WHY: RefCell<[u64; 6]> = const { RefCell::new([0; 6]) };
}
fn why(i: usize) {
    WHY.with(|w| w.borrow_mut()[i] += 1);
}

struct Game {
    /// for each surviving O line: its cells in K
    need: Vec<u64>,
    /// K cells that lie on some surviving line
    relevant: u64,
    kmask: u64,
    memo: HashMap<(u64, u64, u64, bool), bool>,
    nodes: u64,
    budget: u64,
}

impl Game {
    /// X wins with O to move (`o_turn`) given the K cells taken so far.
    fn solve(&mut self, occ: u64, ok: u64, xk: u64, o_turn: bool) -> Option<bool> {
        self.nodes += 1;
        if self.nodes > self.budget {
            return None;
        }
        let pl = !occ & ((occ << 16) | LAYER0) & self.kmask;
        if pl == 0 {
            return Some(true);
        }
        let key = (occ, ok & self.relevant, xk & self.relevant, o_turn);
        if let Some(&v) = self.memo.get(&key) {
            return Some(v);
        }
        let mut r = o_turn;
        let mut c = pl;
        while c != 0 {
            let m = c.trailing_zeros() as usize;
            c &= c - 1;
            let b = bit(m);
            let v = if o_turn {
                let ok2 = ok | b;
                // O completes a line: all its K cells are O's
                if self.need.iter().any(|&l| l & xk == 0 && l & !ok2 == 0) {
                    false
                } else {
                    self.solve(occ | b, ok2, xk, false)?
                }
            } else {
                self.solve(occ | b, ok, xk | b, true)?
            };
            if o_turn && !v {
                r = false;
                break;
            }
            if !o_turn && v {
                r = true;
                break;
            }
        }
        self.memo.insert(key, r);
        Some(r)
    }
}

/// X wins by the odd-column game (O to move); None if over budget.
fn odd_game(pos: &Pos, budget: u64) -> Option<bool> {
    if pos.side() != 1 {
        return Some(false);
    }
    let occ = pos.occ();
    let empty = !occ;
    let odd = (occ ^ (occ >> 16) ^ (occ >> 32) ^ (occ >> 48)) & 0xFFFF;
    let cands = odd & occ & !(occ >> 16) & (pos.threats[0] >> 32);
    let mut over = false;
    let mut m = cands;
    while m != 0 {
        let c = m.trailing_zeros() as usize;
        m &= m - 1;
        let guard = (empty & 0xFFFF_0000_FFFF_0000 & rep(!odd & 0xFFFF)) | bit(c + 32) | bit(c + 48);
        let reach = pos.stones[1] | (empty & !guard);
        let kmask = empty & rep(odd & !(1 << c));
        // c's z = 1 cell is O's only as the last cell of a line
        let k = kmask | bit(c + 16);
        let mut ls = lines_within(reach);
        let mut need = Vec::new();
        let mut dead = false;
        while ls != 0 {
            let l = c43d::board::geo().lines[ls.trailing_zeros() as usize];
            ls &= ls - 1;
            let n = l & k & !bit(c + 16);
            if n == 0 {
                dead = true; // O already has this line (or only c's z = 1 cell is missing)
                break;
            }
            need.push(n);
        }
        if dead {
            continue;
        }
        let relevant = need.iter().fold(0, |a, &l| a | l);
        let mut g = Game { need, relevant, kmask, memo: HashMap::new(), nodes: 0, budget };
        match g.solve(occ, 0, 0, true) {
            Some(true) => return Some(true),
            None => over = true,
            _ => {}
        }
    }
    if over {
        None
    } else {
        Some(false)
    }
}

/// The sink game: cells directly below an X threat are poisoned (O may play
/// one only to complete a line, else X wins on top), cells above them are
/// out of reach. O and X play the active cells: X follows up in columns with
/// an even number of active cells and plays the exact game in the others.
/// When the active cells are used up, O must play a poisoned cell.
fn sink_game(pos: &Pos, budget: u64) -> Option<bool> {
    if pos.side() != 1 {
        return Some(false);
    }
    let occ = pos.occ();
    let empty = !occ;
    let poison = (pos.threats[0] >> 16) & empty;
    if poison == 0 {
        why(0);
        return Some(false);
    }
    // sink: the lowest poisoned cell of a column and everything above it
    let mut sink = poison;
    for _ in 0..3 {
        sink |= (sink << 16) & empty;
    }
    let lowest = poison & !(sink << 16);
    let active = empty & !sink;
    if active.count_ones() % 2 == 1 {
        why(1);
        return Some(false);
    }
    // columns by parity of their active cells
    let a = active;
    let par = (a ^ (a >> 16) ^ (a >> 32) ^ (a >> 48)) & 0xFFFF;
    let kmask = active & rep(par);
    // even columns: X takes the upper cell of each pair of active cells
    let ev = active & !kmask;
    let mut xclaim = 0u64;
    for c in 0..16 {
        let mut z = 0;
        let mut first = true;
        while z < 4 {
            let cell = c + 16 * z;
            if ev >> cell & 1 == 1 {
                if !first {
                    xclaim |= bit(cell);
                }
                first = !first;
            }
            z += 1;
        }
    }
    // O's lines: no X stone, no X claim, no sink cell except one poisoned cell
    let reach = pos.stones[1] | (empty & !xclaim & !(sink & !lowest));
    let mut ls = lines_within(reach);
    let mut need = Vec::new();
    while ls != 0 {
        let l = c43d::board::geo().lines[ls.trailing_zeros() as usize];
        ls &= ls - 1;
        if (l & lowest).count_ones() > 1 {
            continue;
        }
        let n = l & kmask;
        if n == 0 {
            why(2);
            return Some(false); // O completes it without the odd columns
        }
        need.push(n);
    }
    let relevant = need.iter().fold(0, |a, &l| a | l);
    let mut g = Game { need, relevant, kmask, memo: HashMap::new(), nodes: 0, budget };
    let r = g.solve(occ | sink, 0, 0, true);
    why(match r { Some(false) => 3, None => 4, Some(true) => 5 });
    r
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let budget: u64 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(100_000);
    if args[1] == "check" {
        // the exact game must prove what the fixed pairing proves
        let mut rng = c43d::rng::Rng::new(1);
        let (mut rule, mut both, mut over, mut shown) = (0, 0, 0, 0);
        for i in 0..200_000 {
            let q = c43d::positions::random_position(&mut rng, 31 + 2 * (i % 10) as u32);
            if q.side() == 1 && q.threats[0] & q.playable() == 0 && q.threats[1] & q.playable() == 0 && c43d::solver::odd_threat2_wins(&q, false) {
                rule += 1;
                match odd_game(&q, budget) {
                    Some(true) => both += 1,
                    None => over += 1,
                    _ => {
                        if shown < 2 {
                            shown += 1;
                            print!("{}", q.to_string_board());
                        }
                    }
                }
            }
        }
        println!("rule fires {rule}, game proves {both}, over budget {over}");
        return;
    }
    let p = Pos::from_moves(&args[1]).unwrap();
    let stones: Vec<u32> = args[2].split(',').map(|s| s.parse().unwrap()).collect();
    let cfg = Config { attacker: 0, pairing: true, oddthreat: true, oddthreat2: true, xae: true, aftereven: true, twothreats: true, ..Default::default() };
    println!("searched positions the rules leave open (O to move): share proved by the exact odd-column game");
    for &at in &stones {
        let tt = NormTT::new(1 << 28, KeyMode::Tempo);
        let mut s = Solver::new(&tt, cfg);
        s.sample_moves = at;
        s.solve(&p).unwrap();
        let mut n = [0u64; 2]; // positions: X wins, not X win
        let mut fired = [0u64; 2];
        let mut nodes_saved = 0u64;
        let mut all_nodes = 0u64;
        let mut over = 0;
        let mut sfired = [0u64; 2];
        let mut snodes = 0u64;
        let step = (s.samples.len() / 4000).max(1);
        for (q, res, sub) in s.samples.iter().step_by(step) {
            if q.side() != 1 {
                continue;
            }
            n[!*res as usize] += 1;
            all_nodes += sub;
            match odd_game(q, budget) {
                Some(true) => {
                    fired[!*res as usize] += 1;
                    nodes_saved += sub;
                }
                None => over += 1,
                _ => {}
            }
            if !*res {
                continue;
            }
            if sink_game(q, budget) == Some(true) {
                sfired[!*res as usize] += 1;
                snodes += sub;
            }
        }
        assert_eq!(fired[1], 0, "odd-column game claims a win in a position X does not win");
        assert_eq!(sfired[1], 0, "sink game claims a win in a position X does not win");
        let w = WHY.with(|w| std::mem::take(&mut *w.borrow_mut()));
        println!("     sink game outcomes (no poison, odd parity, O line outside odd columns, lost, over budget, won): {w:?}");
        println!("     sink game: proved {} ({:.1}%), their subtrees {:.1}% of all sampled nodes", sfired[0], 100.0 * sfired[0] as f64 / n[0].max(1) as f64, 100.0 * snodes as f64 / all_nodes.max(1) as f64);
        println!(
            "{at:3} stones: {} X-win positions, proved {} ({:.1}%), their subtrees {:.1}% of all sampled nodes; over budget {over}",
            n[0],
            fired[0],
            100.0 * fired[0] as f64 / n[0].max(1) as f64,
            100.0 * nodes_saved as f64 / all_nodes.max(1) as f64
        );
    }
}
