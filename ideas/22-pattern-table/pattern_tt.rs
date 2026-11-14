//! Generalized transposition entries (partition search). A proof that X wins
//! uses only some X stones: those of its winning lines and those that keep O
//! from winning at once. Every position with the same occupied cells whose X
//! stones include that set R is an X win too (X's strategy carries over: an
//! O stone never helps X's proof). Likewise a proof that X does not win uses
//! a set S of O stones.
//!
//! This standalone solver (no parity rules) returns such a set with every
//! result and compares an exact table (same position only) with a pattern
//! table (same occupancy, R ⊆ X stones or S ⊆ O stones).
//!
//! Run: cargo run --release --example pattern_tt -- <moves> <stones,...> [positions] [node budget]
//!      cargo run --release --example pattern_tt -- random <stones,...> [positions] [node budget]

use c43d::board::{bit, geo, Pos};
use c43d::ntt::{KeyMode, NormTT};
use c43d::solver::{move_score, odd_threat2_wins, pairing_ae_refutes, two_odd_threats_wins, Config, Solver};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Exact,
    Pattern,
}

struct S {
    mode: Mode,
    exact: HashMap<(u64, u64), (bool, u64)>,
    pat: HashMap<u64, Vec<(bool, u64)>>,
    nodes: u64,
    budget: u64,
    /// patterns kept per occupancy (the oldest is replaced)
    cap: usize,
    /// 0: no parity rules; 1: rules, a rule result uses all stones;
    /// 2: rules with a reduced stone set (see `tight`); 3: greedy minimal set (see `minimal`)
    rules: u32,
    /// stones kept / stones of the colour at rule leaves
    tight_stats: [u64; 2],
    rule_hits: u64,
    hits: u64,
    /// per stone count: stored results, stones of the relevant colour, stones in the set
    slack: [[u64; 3]; 65],
}

/// The three stones of a line of `pl` through its threat cell `t`.
fn line_stones(p: &Pos, pl: usize, t: usize) -> u64 {
    let g = geo();
    for &l in &g.cell_lines[t][..g.cell_nlines[t] as usize] {
        let s = l & p.stones[pl];
        if s.count_ones() == 3 {
            return s;
        }
    }
    unreachable!()
}

/// Stones of `by` that keep the other player from completing a line with one
/// move: one per line that is full except for a playable cell. Stones already
/// in `have` are preferred.
fn witnesses(p: &Pos, by: usize, mut have: u64) -> u64 {
    let g = geo();
    let occ = p.occ();
    let mut c = p.playable();
    while c != 0 {
        let cell = c.trailing_zeros() as usize;
        c &= c - 1;
        for &l in &g.cell_lines[cell][..g.cell_nlines[cell] as usize] {
            let rest = l & !bit(cell);
            if rest & !occ == 0 {
                let w = rest & p.stones[by];
                if w & have == 0 {
                    have |= w & w.wrapping_neg();
                }
            }
        }
    }
    have
}

/// The same occupancy with the stones `keep` for the winner of the claim
/// (X if `win`) and every other stone for the opponent: the hardest position
/// that a pattern with these stones covers.
fn weakened(p: &Pos, win: bool, keep: u64) -> Pos {
    let rest = p.occ() & !keep;
    if win {
        Pos::from_stones(keep, rest)
    } else {
        Pos::from_stones(rest, keep)
    }
}

fn rule_fires(p: &Pos, win: bool) -> bool {
    if win {
        p.side() == 1 && (odd_threat2_wins(p, true) || two_odd_threats_wins(p))
    } else {
        pairing_ae_refutes(p, 0)
    }
}

/// Greedy minimal stone set for a rule result: drops every stone without
/// which the rule still fires on the weakened position (one rule call per
/// stone: a measurement of what is possible, too slow for real use).
fn minimal(p: &Pos, win: bool) -> u64 {
    let mut keep = p.stones[!win as usize];
    let mut m = keep;
    while m != 0 {
        let s = m & m.wrapping_neg();
        m &= m - 1;
        if rule_fires(&weakened(p, win, keep & !s), win) {
            keep &= !s;
        }
    }
    keep
}

/// A reduced stone set for a rule result: stones that keep every line of the
/// opponent blocked that is blocked now (greedy cover), then the stones of
/// the own threats, then the stones of all own open lines; the first set for
/// which the rule still fires on the weakened position is taken.
fn tight(p: &Pos, win: bool) -> u64 {
    let g = geo();
    let c = !win as usize;
    let own = p.stones[c];
    let other = p.stones[c ^ 1];
    // Lines through an empty cell that the claimeven part of the rule gives
    // to the own side (upper cell of a pair in a column with an even number
    // of empty cells) stay blocked without a stone.
    let occ = p.occ();
    let even = !(occ ^ (occ >> 16) ^ (occ >> 32) ^ (occ >> 48)) & 0xFFFF;
    let guard = !occ & 0xFFFF_0000_FFFF_0000 & c43d::board::rep(even);
    let mut keep = 0u64;
    for skip_guarded in [true, false] {
        // greedy set cover of the lines that contain own stones
        let mut left: Vec<u64> = g.lines.iter().copied().filter(|&l| l & own != 0 && l & keep == 0 && !(skip_guarded && l & guard != 0)).collect();
        while !left.is_empty() {
            let mut best = (0, 0usize);
            let mut m = own & !keep;
            while m != 0 {
                let s = m.trailing_zeros() as usize;
                m &= m - 1;
                let n = left.iter().filter(|&&l| l >> s & 1 == 1).count();
                if n > best.0 {
                    best = (n, s);
                }
            }
            keep |= bit(best.1);
            left.retain(|&l| l >> best.1 & 1 == 0);
        }
        if rule_fires(&weakened(p, win, keep), win) {
            return keep;
        }
    }
    // own lines with three stones, then all own lines without an opponent stone
    for min in [3, 1] {
        for &l in &g.lines {
            if l & other == 0 && (l & own).count_ones() >= min {
                keep |= l & own;
            }
        }
        if rule_fires(&weakened(p, win, keep), win) {
            return keep;
        }
    }
    own
}

impl S {
    fn new(mode: Mode, budget: u64, cap: usize) -> Self {
        S { mode, exact: HashMap::new(), pat: HashMap::new(), nodes: 0, budget, cap, rules: 0, tight_stats: [0; 2], rule_hits: 0, hits: 0, slack: [[0; 3]; 65] }
    }

    fn store(&mut self, p: &Pos, win: bool, e: u64) -> (bool, u64) {
        let s = &mut self.slack[p.moves as usize];
        s[0] += 1;
        s[1] += p.stones[!win as usize].count_ones() as u64;
        s[2] += e.count_ones() as u64;
        match self.mode {
            Mode::Exact => {
                self.exact.insert((p.stones[0], p.stones[1]), (win, e));
            }
            Mode::Pattern => {
                let cap = self.cap;
                let v = self.pat.entry(p.occ()).or_default();
                if v.len() >= cap {
                    v.remove(0);
                }
                v.push((win, e));
            }
        }
        (win, e)
    }

    /// (X wins, stones the proof uses): X stones for a win, O stones otherwise.
    fn go(&mut self, p: &Pos) -> Option<(bool, u64)> {
        self.nodes += 1;
        if self.nodes > self.budget {
            return None;
        }
        let me = p.side();
        let opp = me ^ 1;
        let pl = p.playable();
        let (x, o) = (p.stones[0], p.stones[1]);
        if p.threats[me] & pl != 0 {
            let t = (p.threats[me] & pl).trailing_zeros() as usize;
            return Some((me == 0, line_stones(p, me, t)));
        }
        if p.moves >= 63 {
            // the last stone does not win: a draw
            return Some((false, if me == 0 { witnesses(p, 1, 0) } else { 0 }));
        }
        match self.mode {
            Mode::Exact => {
                if let Some(&r) = self.exact.get(&(x, o)) {
                    self.hits += 1;
                    return Some(r);
                }
            }
            Mode::Pattern => {
                if let Some(v) = self.pat.get(&p.occ()) {
                    for &(w, e) in v {
                        if e & !p.stones[!w as usize] == 0 {
                            self.hits += 1;
                            return Some((w, e));
                        }
                    }
                }
            }
        }
        let opp_open = p.threats[opp] & pl;
        if opp_open != 0 {
            let t = opp_open.trailing_zeros() as usize;
            let two = opp_open & (opp_open - 1);
            if two != 0 || (opp_open << 16) & p.threats[opp] != 0 {
                // the opponent wins: two openings, or one above the other
                let t2 = if two != 0 { two.trailing_zeros() as usize } else { t + 16 };
                let e = line_stones(p, opp, t) | line_stones(p, opp, t2);
                // ... unless the mover could win at once
                return Some((opp == 0, witnesses(p, opp, e)));
            }
            let (w, e) = self.go(&p.play(t))?;
            let r = if w == (me == 0) {
                // the mover blocks and gets its result
                (w, e & p.stones[me])
            } else {
                // the block was forced, and it does not help
                (w, witnesses(p, opp, (e & p.stones[opp]) | line_stones(p, opp, t)))
            };
            return Some(self.store(p, r.0, r.1));
        }
        if self.rules > 0 {
            let fired = if pairing_ae_refutes(p, 0) {
                Some(false)
            } else if me == 1 && (odd_threat2_wins(p, true) || two_odd_threats_wins(p)) {
                Some(true)
            } else {
                None
            };
            if let Some(win) = fired {
                self.rule_hits += 1;
                let all = if win { x } else { o };
                let e = match self.rules {
                    1 => all,
                    2 => tight(p, win),
                    _ => minimal(p, win),
                };
                self.tight_stats[0] += e.count_ones() as u64;
                self.tight_stats[1] += all.count_ones() as u64;
                return Some(self.store(p, win, e));
            }
        }
        // moves directly below an opponent threat lose at once
        let mut acc = 0u64;
        let mut ex = pl & (p.threats[opp] >> 16);
        while ex != 0 {
            let c = ex.trailing_zeros() as usize;
            ex &= ex - 1;
            acc |= line_stones(p, opp, c + 16);
        }
        let mut moves: Vec<usize> = Vec::new();
        let mut c = pl & !(p.threats[opp] >> 16);
        while c != 0 {
            moves.push(c.trailing_zeros() as usize);
            c &= c - 1;
        }
        moves.sort_by_key(|&m| std::cmp::Reverse(move_score(p, m, pl)));
        let want = me == 0; // X looks for a win, O for a non-win
        for m in moves {
            let (w, e) = self.go(&p.play(m))?;
            if w == want {
                return Some(self.store(p, w, e & p.stones[me]));
            }
            acc |= e;
        }
        // every move of the mover fails: the opponent's stones explain it
        let e = witnesses(p, opp, acc & p.stones[opp]);
        Some(self.store(p, !want, e))
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let stones: Vec<u32> = args[2].split(',').map(|s| s.parse().unwrap()).collect();
    let npos: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(40);
    let budget: u64 = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(20_000_000);
    if args[1] == "random" {
        // random positions: exact table against pattern tables of several sizes
        let caps = [1usize, 2, 4, 8, 64];
        for &at in &stones {
            let mut rng = c43d::rng::Rng::new(at as u64);
            let mut tot = vec![0u64; caps.len() + 1];
            let (mut n, mut wins) = (0, 0);
            let mut tstat = [0u64; 2];
            let mut checked = 0u64;
            let check_from: u32 = std::env::var("CHECK").ok().and_then(|v| v.parse().ok()).unwrap_or(44);
            for _ in 0..npos {
                let q = c43d::positions::random_position(&mut rng, at);
                let rules: u32 = std::env::var("RULES").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
                let mut e = S::new(Mode::Exact, budget, 0);
                e.rules = rules;
                let Some((res, _)) = e.go(&q) else { continue };
                let mut nodes = vec![e.nodes];
                for &cap in &caps {
                    let mut r = S::new(Mode::Pattern, budget, cap);
                    r.rules = rules;
                    assert_eq!(r.go(&q).map(|x| x.0), Some(res), "pattern table, cap {cap}\n{}", q.to_string_board());
                    nodes.push(r.nodes);
                    tstat[0] += r.tight_stats[0];
                    tstat[1] += r.tight_stats[1];
                    // self-check: every stored pattern must hold on its weakened position (exact solver, no rules)
                    if cap == 64 && std::env::var_os("CHECK").is_some() {
                        for (&occ, v) in r.pat.iter().filter(|(occ, _)| occ.count_ones() >= check_from).take(2000) {
                            for &(w, e) in v {
                                let wp = if w { Pos::from_stones(e, occ & !e) } else { Pos::from_stones(occ & !e, e) };
                                let mut ex = S::new(Mode::Exact, u64::MAX, 0);
                                assert_eq!(ex.go(&wp).unwrap().0, w, "unsound pattern\n{}", wp.to_string_board());
                                checked += 1;
                            }
                        }
                    }
                }
                n += 1;
                wins += res as u32;
                for i in 0..nodes.len() {
                    tot[i] += nodes[i];
                }
            }
            print!("{at} stones, {n} random positions ({wins} X wins): exact {}", tot[0]);
            for (i, &cap) in caps.iter().enumerate() {
                print!("   {cap} patterns/occupancy: {} ({:.2}x)", tot[i + 1], tot[0] as f64 / tot[i + 1] as f64);
            }
            println!();
            if tstat[1] > 0 {
                println!("   rule leaves keep {:.1}% of the stones; patterns self-checked: {checked}", 100.0 * tstat[0] as f64 / tstat[1] as f64);
            }
        }
        return;
    }
    let p = Pos::from_moves(&args[1]).unwrap();
    let full = Config { attacker: 0, pairing: true, oddthreat: true, oddthreat2: true, xae: true, aftereven: true, twothreats: true, ..Default::default() };
    for &at in &stones {
        let tt = NormTT::new(1 << 28, KeyMode::Tempo);
        let mut s = Solver::new(&tt, full);
        s.sample_moves = at;
        s.solve(&p).unwrap();
        let all: Vec<(Pos, bool)> = s.samples.iter().map(|x| (x.0, x.1)).collect();
        let step = (all.len() / npos).max(1);
        let mut tot = [0u64; 5];
        let mut n = 0;
        let mut slack = [[[0u64; 3]; 65]; 2];
        let mut hits = [0u64; 2];
        for (q, res) in all.iter().step_by(step).take(npos) {
            let mut nodes = [0u64; 5];
            let mut ok = true;
            let mut runs = Vec::new();
            for (i, mode) in [Mode::Exact, Mode::Pattern].into_iter().enumerate() {
                let mut r = S::new(mode, budget, 64);
                match r.go(q) {
                    Some((w, _)) => assert_eq!(w, *res, "{:?} result differs\n{}", i, q.to_string_board()),
                    None => ok = false,
                }
                nodes[i] = r.nodes;
                runs.push(r);
            }
            // library solver without rules: plain, normalized and tempo keys
            for (i, mode) in [KeyMode::Plain, KeyMode::Normalized, KeyMode::Tempo].into_iter().enumerate() {
                let t = NormTT::new(1 << 27, mode);
                let mut l = Solver::new(&t, Config { attacker: 0, node_limit: budget, ..Default::default() });
                if l.solve(q).is_none() {
                    ok = false;
                }
                nodes[2 + i] = l.stats.nodes;
            }
            if !ok {
                continue;
            }
            n += 1;
            for i in 0..5 {
                tot[i] += nodes[i];
            }
            for (i, r) in runs.iter().enumerate() {
                hits[i] += r.hits;
                for m in 0..65 {
                    for j in 0..3 {
                        slack[i][m][j] += r.slack[m][j];
                    }
                }
            }
        }
        println!("\n{at} stones: {n} positions solved by all (budget {budget})");
        println!("  nodes: exact table {}  pattern table {} ({:.2}x fewer)   library solver without rules: plain key {}  normalized {}  tempo {}",
            tot[0], tot[1], tot[0] as f64 / tot[1].max(1) as f64, tot[2], tot[3], tot[4]);
        println!("  table hits: exact {}  pattern {}", hits[0], hits[1]);
        print!("  stones used by the proof / stones of that colour (exact run), by stone count:");
        for m in (at as usize..64).step_by(4) {
            let s = slack[0][m];
            if s[0] > 0 {
                print!("  {m}: {:.1}/{:.1}", s[2] as f64 / s[0] as f64, s[1] as f64 / s[0] as f64);
            }
        }
        println!();
    }
}
