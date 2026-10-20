//! Funnel search: the minimum, over X strategies, of the number of O move
//! sequences that reach a given depth (X nodes: minimum over X's moves; O
//! nodes: sum over O's replies). Forced replies count once, an immediate X
//! win counts 0, a line in which O wins excludes the X move (infinite).
//! Positions are merged by the tempo-normalized symmetric key.
//! `cargo run --release --example funnel -- <depth> [start moves]`
use c43d::board::{has_line, Pos};
use c43d::ntt::{key_sym, KeyMode};
use std::collections::HashMap;

const INF: u64 = u64::MAX / 4;

struct F {
    depth: u32,
    memo: HashMap<u128, u64>,
}

/// Moves of the side to move after the static checks, or a decided value
/// (Some(true): X wins, Some(false): O wins).
fn moves(p: &Pos) -> Result<Vec<usize>, bool> {
    let me = p.side();
    let opp = me ^ 1;
    if has_line(p.stones[opp]) {
        return Err(opp == 0);
    }
    let playable = p.playable();
    let thr = p.threats;
    if thr[me] & playable != 0 {
        return Err(me == 0);
    }
    let opp_open = thr[opp] & playable;
    if opp_open != 0 {
        if opp_open & (opp_open - 1) != 0 || (opp_open << 16) & thr[opp] != 0 {
            return Err(opp == 0);
        }
        return Ok(vec![opp_open.trailing_zeros() as usize]);
    }
    let cand = playable & !(thr[opp] >> 16);
    if cand == 0 {
        return Err(opp == 0);
    }
    Ok((0..64).filter(|&c| cand >> c & 1 != 0).collect())
}

impl F {
    fn f(&mut self, p: &Pos) -> u64 {
        let ms = match moves(p) {
            Err(true) => return 0,
            Err(false) => return INF,
            Ok(m) => m,
        };
        if p.moves >= self.depth {
            return 1;
        }
        let k = key_sym(p, KeyMode::Tempo, true);
        if let Some(&v) = self.memo.get(&k) {
            return v;
        }
        let v = if p.side() == 0 {
            ms.iter().map(|&c| self.f(&p.play(c))).min().unwrap()
        } else {
            ms.iter().map(|&c| self.f(&p.play(c))).fold(0u64, |a, b| a.saturating_add(b)).min(INF)
        };
        self.memo.insert(k, v);
        v
    }

    /// One principal line: X's funnel-optimal move and, for O, the reply with
    /// the largest count (the widest branch).
    fn line(&mut self, p: &Pos) -> String {
        let mut p = *p;
        let mut s = String::new();
        while p.moves < self.depth {
            let Ok(ms) = moves(&p) else { break };
            let pick = |f: &mut F, better: fn(u64, u64) -> bool| {
                let mut best = (ms[0], f.f(&p.play(ms[0])));
                for &c in &ms[1..] {
                    let v = f.f(&p.play(c));
                    if better(v, best.1) {
                        best = (c, v);
                    }
                }
                best.0
            };
            let c = if p.side() == 0 { pick(self, |a, b| a < b) } else { pick(self, |a, b| a > b && a < INF) };
            s.push_str(&format!("{:x}", c % 16));
            if ms.len() == 1 {
                s.push('!');
            }
            p = p.play(c);
        }
        s
    }
}

impl F {
    /// Leaf positions (move strings) at `depth` reached by the funnel
    /// strategy: X plays its count-minimizing move, O every reply.
    fn leaves(&mut self, p: &Pos, line: &mut String, out: &mut std::collections::BTreeSet<String>) {
        let ms = match moves(p) {
            Err(_) => return,
            Ok(m) => m,
        };
        if p.moves >= self.depth {
            out.insert(line.clone());
            return;
        }
        let chosen: Vec<usize> = if p.side() == 0 {
            let mut best = (ms[0], self.f(&p.play(ms[0])));
            for &c in &ms[1..] {
                let v = self.f(&p.play(c));
                if v < best.1 {
                    best = (c, v);
                }
            }
            vec![best.0]
        } else {
            ms
        };
        for c in chosen {
            line.push_str(&format!("{:x}", c % 16));
            self.leaves(&p.play(c), line, out);
            line.pop();
        }
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let depth: u32 = a[1].parse().unwrap();
    let start = Pos::from_moves(a.get(2).map(|s| s.as_str()).unwrap_or("")).unwrap();
    let mut f = F { depth, memo: HashMap::new() };
    let t = std::time::Instant::now();
    let v = f.f(&start);
    let free_o = (start.moves..depth).filter(|m| m % 2 == 1).count() as u32;
    println!(
        "depth {depth}: funnel count {v} (no forcing: 16^{free_o} = {}), {} positions, {:.1}s",
        16u64.pow(free_o),
        f.memo.len(),
        t.elapsed().as_secs_f64()
    );
    println!("  line (X funnel moves, O widest replies, ! = forced): {}", f.line(&start));
    if let Some(path) = a.get(3) {
        let mut out = std::collections::BTreeSet::new();
        let mut line = a.get(2).cloned().unwrap_or_default();
        f.leaves(&start, &mut line, &mut out);
        std::fs::write(path, out.iter().map(|l| format!("{l}\n")).collect::<String>()).unwrap();
        println!("  {} leaf positions written to {path}", out.len());
    }
}
