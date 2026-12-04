//! Funnel, solve, repair. From a root (X to move, X wins):
//!
//! 1. Build an X strategy level by level down to `depth` stones that
//!    minimizes the distinct positions (orbits) per level, guided by a
//!    heuristic: every candidate X move gets a short probe of the solver
//!    (`HEUR` nodes at 30+ stones, doubling per stone below, at most 10⁷;
//!    0: no probes). A move the probe refutes is dropped; a move it proves
//!    leaves no positions behind (its subtree is done). Among the rest, the
//!    moves of a level are chosen together to keep the next level small.
//! 2. Solve every position of the last level exactly.
//! 3. Repair bottom-up: a position wins if all positions below its chosen
//!    move win; else its other moves are solved directly, in move order,
//!    until one wins; if none does, the position is not a win and the
//!    failure moves up a level.
//!
//! Reports positions per level, failures and repairs, and the nodes of
//! every step (probes, leaf solves, repair solves), to compare with a direct
//! df-pn proof of the root.
//!
//! Run: cargo run --release --example funnel_repair -- <root moves> <depth in stones>
//! Environment: HEUR (probe budget), LIMIT (exact solves, default 2·10⁹), THREADS (4)

use c43d::board::Pos;
use c43d::ntt::{key_sym, KeyMode, NormTT};
use c43d::solver::{move_score, Config, Solver};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

fn canon(p: &Pos) -> u128 {
    key_sym(p, KeyMode::Plain, true)
}

/// X's moves that do not lose at once (forced block first), in move order.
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

/// Positions (X to move) after X's move `m` and each O reply that does not
/// lose at once.
fn children(p: &Pos, m: usize) -> Vec<Pos> {
    let q = p.play(m);
    let pl = q.playable();
    let xo = q.threats[0] & pl;
    let mut out = Vec::new();
    if xo != 0 && (xo & (xo - 1) != 0 || (xo << 16) & q.threats[0] != 0) {
        return out;
    }
    let mut c = if xo != 0 { xo } else { pl };
    while c != 0 {
        let r = c.trailing_zeros() as usize;
        c &= c - 1;
        let s = q.play(r);
        if s.threats[0] & s.playable() != 0 || s.moves >= 64 {
            continue;
        }
        out.push(s);
    }
    out
}

struct Ctx {
    tt: NormTT,
    nodes: [AtomicU64; 3], // probes, leaf solves, repair solves
}

impl Ctx {
    /// X wins `q` (any side to move)? None if over the budget.
    fn solve(&self, q: &Pos, limit: u64, kind: usize) -> Option<bool> {
        let cfg = Config { attacker: 0, pairing: true, oddthreat: true, oddthreat2: true, xae: true, aftereven: true, twothreats: true, vcf_or: 4, vcf_sib: true, node_limit: limit, ..Default::default() };
        let mut s = Solver::new(&self.tt, cfg);
        let r = s.solve(q);
        self.nodes[kind].fetch_add(s.stats.nodes, Relaxed);
        r
    }
}

fn par<T: Send, F: Fn(usize) -> T + Sync>(n: usize, threads: usize, f: F) -> Vec<T> {
    let next = AtomicUsize::new(0);
    let out: Vec<std::sync::Mutex<Option<T>>> = (0..n).map(|_| std::sync::Mutex::new(None)).collect();
    std::thread::scope(|sc| {
        for _ in 0..threads {
            sc.spawn(|| loop {
                let i = next.fetch_add(1, Relaxed);
                if i >= n {
                    break;
                }
                *out[i].lock().unwrap() = Some(f(i));
            });
        }
    });
    out.into_iter().map(|m| m.into_inner().unwrap().unwrap()).collect()
}

#[derive(Clone, Copy, PartialEq)]
enum St {
    /// expanded: chosen move, children in the next level
    Open,
    /// X's chosen move was proven by the probe
    Proven,
    /// no move that avoids an immediate loss
    Lost,
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let root = Pos::from_moves(&args[1]).unwrap();
    let depth: u32 = args[2].parse().unwrap();
    let heur: u64 = std::env::var("HEUR").ok().and_then(|v| v.parse().ok()).unwrap_or(2000);
    let limit: u64 = std::env::var("LIMIT").ok().and_then(|v| v.parse().ok()).unwrap_or(2_000_000_000);
    let threads: usize = std::env::var("THREADS").ok().and_then(|v| v.parse().ok()).unwrap_or(4);
    let ctx = Ctx { tt: NormTT::new(2048 << 20, KeyMode::Tempo), nodes: Default::default() };
    let t0 = std::time::Instant::now();
    println!("root {} ({} stones), funnel to {depth} stones, probe budget {heur}", args[1], root.moves);

    // levels[k]: positions; choice[k][i]: chosen move; kids[k][i]: indices into level k+1
    let mut levels: Vec<Vec<Pos>> = vec![vec![root]];
    let mut choice: Vec<Vec<u8>> = Vec::new();
    let mut status: Vec<Vec<St>> = Vec::new();
    let mut kids: Vec<Vec<Vec<u32>>> = Vec::new();
    println!("{:>6} {:>10} {:>8} {:>8} {:>13}", "stones", "positions", "proven", "lost", "probe nodes");
    while levels.last().unwrap()[0].moves < depth {
        let cur = levels.last().unwrap().clone();
        // options per position: (move, proven, children)
        let opts: Vec<Option<Vec<(usize, bool, Vec<Pos>)>>> = par(cur.len(), threads, |i| {
            let p = &cur[i];
            let c = candidates(p)?;
            let mut v = Vec::new();
            for m in c {
                let q = p.play(m);
                let r = if heur > 0 {
                    let b = (heur << 30u32.saturating_sub(q.moves).min(20)).min(10_000_000);
                    ctx.solve(&q, b, 0)
                } else {
                    None
                };
                match r {
                    Some(false) => continue, // refuted
                    Some(true) => {
                        v.clear();
                        v.push((m, true, Vec::new()));
                        break; // a proven move is the best choice
                    }
                    None => v.push((m, false, children(p, m))),
                }
            }
            if v.is_empty() {
                // every move refuted by the probes: keep the first, the
                // exact solves below decide
                let m = candidates(p).unwrap()[0];
                v.push((m, false, children(p, m)));
            }
            Some(v)
        });
        // index the children
        let mut ids: HashMap<u128, u32> = HashMap::new();
        let mut nextpos: Vec<Pos> = Vec::new();
        let mut opt_ids: Vec<Vec<Vec<u32>>> = Vec::with_capacity(cur.len());
        for o in &opts {
            let mut per = Vec::new();
            if let Some(v) = o {
                for (_, _, ch) in v {
                    let mut ix: Vec<u32> = ch
                        .iter()
                        .map(|s| {
                            let n = nextpos.len() as u32;
                            *ids.entry(canon(s)).or_insert_with(|| {
                                nextpos.push(*s);
                                n
                            })
                        })
                        .collect();
                    ix.sort();
                    ix.dedup();
                    per.push(ix);
                }
            }
            opt_ids.push(per);
        }
        // joint minimization: start with the first option (move order, or
        // the proven move), then local search
        let mut ch: Vec<usize> = opt_ids.iter().map(|_| 0).collect();
        let mut count = vec![0u32; nextpos.len()];
        for (i, per) in opt_ids.iter().enumerate() {
            if let Some(v) = per.first() {
                let _ = i;
                for &k in v {
                    count[k as usize] += 1;
                }
            }
        }
        for _ in 0..6 {
            let mut changed = 0;
            for i in 0..opt_ids.len() {
                let per = &opt_ids[i];
                if per.len() < 2 {
                    continue;
                }
                for &k in &per[ch[i]] {
                    count[k as usize] -= 1;
                }
                let mut best = (usize::MAX, ch[i]);
                for (j, v) in per.iter().enumerate() {
                    let add = v.iter().filter(|&&k| count[k as usize] == 0).count();
                    if add < best.0 || (add == best.0 && j == ch[i]) {
                        best = (add, j);
                    }
                }
                if best.1 != ch[i] {
                    changed += 1;
                }
                ch[i] = best.1;
                for &k in &per[ch[i]] {
                    count[k as usize] += 1;
                }
            }
            if changed == 0 {
                break;
            }
        }
        // keep only used children, renumbered
        let mut renum = vec![u32::MAX; nextpos.len()];
        let mut nl: Vec<Pos> = Vec::new();
        for (k, &c) in count.iter().enumerate() {
            if c > 0 {
                renum[k] = nl.len() as u32;
                nl.push(nextpos[k]);
            }
        }
        let mut lc = Vec::new();
        let mut ls = Vec::new();
        let mut lk = Vec::new();
        let (mut proven, mut lost) = (0, 0);
        for (i, o) in opts.iter().enumerate() {
            match o {
                None => {
                    lost += 1;
                    lc.push(255);
                    ls.push(St::Lost);
                    lk.push(Vec::new());
                }
                Some(v) => {
                    let (m, pr, _) = &v[ch[i]];
                    if *pr {
                        proven += 1;
                    }
                    lc.push(*m as u8);
                    ls.push(if *pr { St::Proven } else { St::Open });
                    lk.push(opt_ids[i][ch[i]].iter().map(|&k| renum[k as usize]).collect());
                }
            }
        }
        choice.push(lc);
        status.push(ls);
        kids.push(lk);
        let stones = nl.first().map(|p| p.moves).unwrap_or(depth);
        println!("{stones:6} {:10} {proven:8} {lost:8} {:13}", nl.len(), ctx.nodes[0].load(Relaxed));
        levels.push(nl);
        if levels.last().unwrap().is_empty() {
            break;
        }
    }
    let built = t0.elapsed().as_secs_f64();

    // 2. solve the last level exactly (X to move)
    let last = levels.len() - 1;
    let leaf: Vec<Option<bool>> = par(levels[last].len(), threads, |i| ctx.solve(&levels[last][i], limit, 1));
    let lw = leaf.iter().filter(|r| **r == Some(true)).count();
    let lu = leaf.iter().filter(|r| r.is_none()).count();
    println!(
        "leaves at {} stones: {}, X wins {lw}, not {}, unresolved {lu}; {} nodes",
        levels[last].first().map(|p| p.moves).unwrap_or(0),
        leaf.len(),
        leaf.len() - lw - lu,
        ctx.nodes[1].load(Relaxed)
    );

    // 3. repair bottom-up
    let mut win: Vec<bool> = leaf.iter().map(|r| *r == Some(true)).collect();
    println!("{:>6} {:>10} {:>10} {:>10} {:>10} {:>14}", "stones", "positions", "ok", "repaired", "failed", "repair nodes");
    for k in (0..last).rev() {
        let below = win;
        let res: Vec<(bool, bool)> = par(levels[k].len(), threads, |i| {
            let p = &levels[k][i];
            match status[k][i] {
                St::Lost => return (false, false),
                St::Proven => return (true, false),
                St::Open => {}
            }
            if kids[k][i].iter().all(|&c| below[c as usize]) {
                return (true, false);
            }
            // the chosen move fails: solve the others directly
            for m in candidates(p).unwrap_or_default() {
                if m == choice[k][i] as usize {
                    continue;
                }
                if ctx.solve(&p.play(m), limit, 2) == Some(true) {
                    return (true, true);
                }
            }
            (false, false)
        });
        let ok = res.iter().filter(|r| r.0 && !r.1).count();
        let rep = res.iter().filter(|r| r.1).count();
        let fail = res.iter().filter(|r| !r.0).count();
        println!("{:6} {:10} {ok:10} {rep:10} {fail:10} {:14}", levels[k][0].moves, levels[k].len(), ctx.nodes[2].load(Relaxed));
        win = res.iter().map(|r| r.0).collect();
    }
    let n: Vec<u64> = ctx.nodes.iter().map(|a| a.load(Relaxed)).collect();
    println!(
        "root: X wins {}; nodes: probes {} + leaves {} + repairs {} = {}; build {:.0} s, total {:.0} s",
        win[0],
        n[0],
        n[1],
        n[2],
        n[0] + n[1] + n[2],
        built,
        t0.elapsed().as_secs_f64()
    );
}
