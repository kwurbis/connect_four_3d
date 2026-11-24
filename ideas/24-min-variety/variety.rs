//! Which X strategy forces the fewest distinct positions?
//!
//! Level k holds the distinct positions (orbits under the 8 symmetries) with
//! 2k stones and X to move that X's strategy cannot avoid, whatever O plays.
//! From each, X makes one move (the strategy), and every O reply gives a
//! position of level k+1. Positions in which X can win at once end the line
//! (not counted); X never makes a move that lets O win at once if it has
//! another one.
//!
//! Strategies:
//! * `all`: X plays every move (no strategy): all positions, for scale.
//! * `score`: X plays the best move by the solver's move ordering.
//! * `follow`: X answers on top of O's last move (follow-up), else the best
//!   move by move ordering. Wins and forced blocks always come first.
//! * `greedy`: X's moves of a whole level are chosen together so that the
//!   union of the next level is as small as possible (local search).
//! * `greedy-follow`, `greedy-score`: as `greedy`, starting from `follow`
//!   or `score` instead of the move with the fewest positions.
//!
//! Run: cargo run --release --example variety -- <strategy> <levels> [start moves] [cap]

use c43d::board::{bit, Pos};
use c43d::ntt::{key_sym, KeyMode};
use c43d::solver::move_score;
use std::collections::HashMap;

fn canon(p: &Pos) -> u128 {
    key_sym(p, KeyMode::Plain, true)
}

/// X's candidate moves in `p` (X to move, no immediate X win): a forced
/// block if O has an opening, else the moves not directly below an O threat.
/// None: X cannot avoid losing.
fn candidates(p: &Pos) -> Option<Vec<usize>> {
    let pl = p.playable();
    let oo = p.threats[1] & pl;
    if oo != 0 {
        if oo & (oo - 1) != 0 || (oo << 16) & p.threats[1] != 0 {
            return None;
        }
        return Some(vec![oo.trailing_zeros() as usize]);
    }
    let mut c = pl & !(p.threats[1] >> 16);
    if c == 0 {
        return None;
    }
    let mut v = Vec::new();
    while c != 0 {
        v.push(c.trailing_zeros() as usize);
        c &= c - 1;
    }
    v.sort_by_key(|&m| std::cmp::Reverse(move_score(p, m, pl)));
    Some(v)
}

/// The positions after X's move `m` and every O reply that does not lose at
/// once: (canonical key, position). Empty if X wins at once after any reply.
fn children(p: &Pos, m: usize) -> Vec<(u128, Pos)> {
    let q = p.play(m);
    let pl = q.playable();
    let xo = q.threats[0] & pl;
    let mut out = Vec::new();
    if xo != 0 && (xo & (xo - 1) != 0 || (xo << 16) & q.threats[0] != 0) {
        return out; // X wins whatever O does
    }
    let mut c = if xo != 0 { xo } else { pl };
    while c != 0 {
        let r = c.trailing_zeros() as usize;
        c &= c - 1;
        let s = q.play(r);
        if s.threats[0] & s.playable() != 0 {
            continue; // X wins at once
        }
        if s.moves >= 64 {
            continue;
        }
        out.push((canon(&s), s));
    }
    out
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let strat = args[1].as_str();
    let levels: usize = args[2].parse().unwrap();
    let start = args.get(3).map(|s| s.as_str()).unwrap_or("");
    let cap: usize = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(5_000_000);
    let root = Pos::from_moves(start).unwrap();
    assert!(root.side() == 0, "the start position must have X to move");
    // level: canonical key -> (position, O's last move or 255)
    let mut level: HashMap<u128, (Pos, u8)> = HashMap::new();
    level.insert(canon(&root), (root, 255));
    println!("strategy {strat}, start '{start}'");
    println!("{:>6} {:>12} {:>12} {:>10}", "stones", "positions", "X loses", "time s");
    let t0 = std::time::Instant::now();
    println!("{:6} {:12} {:>12} {:10.1}", root.moves, 1, 0, 0.0);
    for _ in 0..levels {
        let mut lost = 0u64;
        // per position: candidate moves (all moves for `all`)
        let entries: Vec<(Pos, u8)> = level.values().copied().collect();
        let mut opts: Vec<Vec<usize>> = Vec::with_capacity(entries.len());
        for (p, last) in &entries {
            let Some(c) = candidates(p) else {
                lost += 1;
                opts.push(Vec::new());
                continue;
            };
            let follow = (*last as usize) < 48 && c.contains(&(*last as usize + 16));
            let pick = match strat {
                "all" | "greedy" | "greedy-follow" | "greedy-score" => c,
                "follow" => vec![if c.len() == 1 { c[0] } else if follow { *last as usize + 16 } else { c[0] }],
                _ => vec![c[0]],
            };
            opts.push(pick);
        }
        let mut next: HashMap<u128, (Pos, u8)> = HashMap::new();
        if strat.starts_with("greedy") {
            // children of every option, as indices into a key list
            let mut ids: HashMap<u128, u32> = HashMap::new();
            let mut keys: Vec<(Pos, u8)> = Vec::new();
            let mut ch: Vec<Vec<Vec<u32>>> = Vec::with_capacity(entries.len());
            for (i, o) in opts.iter().enumerate() {
                let mut per = Vec::with_capacity(o.len());
                for &m in o {
                    let mut v: Vec<u32> = children(&entries[i].0, m)
                        .into_iter()
                        .map(|(k, s)| {
                            let n = keys.len() as u32;
                            let last = (s.occ() ^ entries[i].0.occ() ^ bit(m)).trailing_zeros() as u8;
                            *ids.entry(k).or_insert_with(|| {
                                keys.push((s, last));
                                n
                            })
                        })
                        .collect();
                    v.sort();
                    v.dedup();
                    per.push(v);
                }
                ch.push(per);
            }
            // start: the option with the fewest children (or follow-up)
            let mut choice: Vec<usize> = ch
                .iter()
                .enumerate()
                .map(|(i, per)| {
                    if per.is_empty() {
                        return usize::MAX;
                    }
                    if strat == "greedy-follow" {
                        let (p, last) = entries[i];
                        let f = last as usize + 16;
                        if (last as usize) < 48 {
                            if let Some(j) = opts[i].iter().position(|&m| m == f) {
                                let _ = p;
                                return j;
                            }
                        }
                    }
                    if strat == "greedy-score" {
                        return 0; // candidates are sorted by move ordering
                    }
                    (0..per.len()).min_by_key(|&j| per[j].len()).unwrap()
                })
                .collect();
            let mut count = vec![0u32; keys.len()];
            for (i, &c) in choice.iter().enumerate() {
                if c != usize::MAX {
                    for &k in &ch[i][c] {
                        count[k as usize] += 1;
                    }
                }
            }
            // local search: re-choose each position's move given the others
            for _pass in 0..6 {
                let mut changed = 0;
                for i in 0..entries.len() {
                    let c = choice[i];
                    if c == usize::MAX || ch[i].len() < 2 {
                        continue;
                    }
                    for &k in &ch[i][c] {
                        count[k as usize] -= 1;
                    }
                    // new positions each option adds
                    let mut best = (usize::MAX, c);
                    for (j, v) in ch[i].iter().enumerate() {
                        let add = v.iter().filter(|&&k| count[k as usize] == 0).count();
                        if add < best.0 || (add == best.0 && j == c) {
                            best = (add, j);
                        }
                    }
                    choice[i] = best.1;
                    if best.1 != c {
                        changed += 1;
                    }
                    for &k in &ch[i][best.1] {
                        count[k as usize] += 1;
                    }
                }
                if changed == 0 {
                    break;
                }
            }
            for (k, &c) in count.iter().enumerate() {
                if c > 0 {
                    let (s, last) = keys[k];
                    next.insert(canon(&s), (s, last));
                }
            }
        } else {
            for (i, o) in opts.iter().enumerate() {
                for &m in o {
                    for (k, s) in children(&entries[i].0, m) {
                        let last = (s.occ() ^ entries[i].0.occ() ^ bit(m)).trailing_zeros() as u8;
                        next.entry(k).or_insert((s, last));
                    }
                }
            }
        }
        level = next;
        let stones = level.values().next().map(|x| x.0.moves).unwrap_or(0);
        println!("{:6} {:12} {:12} {:10.1}", stones, level.len(), lost, t0.elapsed().as_secs_f64());
        if level.is_empty() || level.len() > cap {
            break;
        }
    }
    // SOLVE=n: solve n positions of the last level (spread evenly), X to move
    if let Some(n) = std::env::var("SOLVE").ok().and_then(|v| v.parse::<usize>().ok()) {
        use c43d::ntt::NormTT;
        use c43d::solver::{Config, Solver};
        let limit: u64 = std::env::var("LIMIT").ok().and_then(|v| v.parse().ok()).unwrap_or(100_000_000);
        let mut v: Vec<Pos> = level.values().map(|x| x.0).collect();
        v.sort_by_key(|p| (p.stones[0], p.stones[1]));
        let step = (v.len() / n).max(1);
        let cfg = Config { attacker: 0, pairing: true, oddthreat: true, oddthreat2: true, xae: true, aftereven: true, twothreats: true, vcf_or: 4, vcf_sib: true, node_limit: limit, ..Default::default() };
        let (mut win, mut no, mut open, mut nodes) = (0, 0, 0, 0u64);
        for p in v.iter().step_by(step).take(n) {
            let tt = NormTT::new(512 << 20, KeyMode::Tempo);
            let mut s = Solver::new(&tt, cfg);
            match s.solve(p) {
                Some(true) => win += 1,
                Some(false) => no += 1,
                None => open += 1,
            }
            nodes += s.stats.nodes;
        }
        println!("sample of {} positions at {} stones: X wins {win}, X does not win {no}, unresolved {open} (limit {limit}), {nodes} nodes", win + no + open, v[0].moves);
    }
}
