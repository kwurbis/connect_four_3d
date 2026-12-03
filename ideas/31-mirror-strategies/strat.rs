//! Idea 31, part B: pairing strategies for O with tactics. O's reply:
//! 1. win if O has a playable threat; 2. block a playable X threat;
//! 3. the partner cell of X's last stone under the column involution
//!    (s(c) != c: (s(c), z); s(c) == c: (c, z + 1) for even z), if
//!    playable and not directly below an X threat;
//! 4. otherwise the safe playable cell with the best move score.
//! With lookahead k > 0 (local repair), O tries these candidates in order
//! (partner first, then the safe cells by move score) and takes the first
//! one after which X cannot force a win within k X moves against the same
//! strategy with lookahead k - 1.
//! For each strategy: the fewest X moves that force a win against it
//! (iterative deepening over X's moves; O is deterministic), and one
//! winning game.
//!
//! Run: strat [max X moves] [lookahead k] [extra involutions, e.g. "03 12 47"]

use c43d::board::{geo, has_line, lines_within, Pos};
use c43d::solver::move_score;
use std::collections::HashMap;

struct Strat {
    s: [u8; 16],
    /// per lookahead level: positions (X to move) with the X-move depth
    /// that failed
    fail: Vec<HashMap<(u64, u64), u32>>,
    /// per lookahead level: O's reply (O to move, last X cell)
    replies: Vec<HashMap<(u64, u64), usize>>,
    nodes: u64,
}

impl Strat {
    fn reply(&mut self, p: &Pos, last: usize, k: usize) -> Option<usize> {
        let pl = p.playable();
        if pl == 0 {
            return None;
        }
        if p.threats[1] & pl != 0 {
            return Some((p.threats[1] & pl).trailing_zeros() as usize);
        }
        if p.threats[0] & pl != 0 {
            return Some((p.threats[0] & pl).trailing_zeros() as usize);
        }
        if let Some(&r) = self.replies[k].get(&(p.stones[0], p.stones[1])) {
            return Some(r);
        }
        let safe = pl & !(p.threats[0] >> 16);
        let (c, z) = (last & 15, last >> 4);
        let d = self.s[c] as usize;
        let partner = if d != c { Some(d + 16 * z) } else if z % 2 == 0 { Some(c + 16 * (z + 1)) } else { None };
        let mut order = Vec::with_capacity(16);
        if let Some(q) = partner {
            if safe >> q & 1 == 1 {
                order.push(q);
            }
        }
        let mut rest: Vec<(u32, usize)> = Vec::new();
        let mut m = if safe != 0 { safe } else { pl };
        while m != 0 {
            let i = m.trailing_zeros() as usize;
            m &= m - 1;
            if Some(i) != order.first().copied() {
                rest.push((move_score(p, i, pl), i));
            }
        }
        rest.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        order.extend(rest.iter().map(|x| x.1));
        let mut pick = order[0];
        if k > 0 {
            for &r in &order {
                let q = p.play(r);
                let mut pv = Vec::new();
                if !self.xwin(&q, k as u32, k - 1, &mut pv) {
                    pick = r;
                    break;
                }
            }
        }
        self.replies[k].insert((p.stones[0], p.stones[1]), pick);
        Some(pick)
    }

    /// Can X (to move) force a win within `d` X moves? Fills `pv` (X cells).
    fn xwin(&mut self, p: &Pos, d: u32, k: usize, pv: &mut Vec<usize>) -> bool {
        self.nodes += 1;
        let pl = p.playable();
        if p.threats[0] & pl != 0 {
            pv.push((p.threats[0] & pl).trailing_zeros() as usize);
            return true;
        }
        if d <= 1 {
            return false;
        }
        // a line of X needs all its empty cells
        let empty = !p.occ();
        let mut m = lines_within(p.stones[0] | empty);
        let mut need = 99;
        let lines = &geo().lines;
        while m != 0 {
            let i = m.trailing_zeros() as usize;
            m &= m - 1;
            need = need.min((lines[i] & empty).count_ones());
        }
        if need > d {
            return false;
        }
        if self.fail[k].get(&(p.stones[0], p.stones[1])).is_some_and(|&f| f >= d) {
            return false;
        }
        let mut c = pl & !(p.threats[1] >> 16);
        while c != 0 {
            let cell = c.trailing_zeros() as usize;
            c &= c - 1;
            let q = p.play(cell);
            let Some(r) = self.reply(&q, cell, k) else { continue };
            let q2 = q.play(r);
            if has_line(q2.stones[1]) {
                continue;
            }
            pv.push(cell);
            pv.push(r);
            if self.xwin(&q2, d - 1, k, pv) {
                return true;
            }
            pv.truncate(pv.len() - 2);
        }
        self.fail[k].insert((p.stones[0], p.stones[1]), d);
        false
    }
}

fn parse(spec: &str) -> [u8; 16] {
    let mut s: [u8; 16] = std::array::from_fn(|i| i as u8);
    for w in spec.split_whitespace() {
        let v: Vec<u8> = w.chars().map(|ch| ch.to_digit(16).unwrap() as u8).collect();
        s[v[0] as usize] = v[1];
        s[v[1] as usize] = v[0];
    }
    s
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let dmax: u32 = a.get(1).and_then(|x| x.parse().ok()).unwrap_or(12);
    let named: Vec<(&str, &str)> = vec![
        ("claimeven", ""),
        ("point mirror", "0f 1e 2d 3c 4b 5a 69 78"),
        ("mirror x", "03 12 47 56 8b 9a cf de"),
        ("diagonal", "14 28 3c 69 7d be"),
        ("best mixed (ab ef)", "ab ef"),
        ("best pure", "01 26 37 45 8b 9c af de"),
    ];
    let k: usize = a.get(2).and_then(|x| x.parse().ok()).unwrap_or(0);
    let extra: Vec<(String, String)> = a.iter().skip(3).map(|x| (x.clone(), x.clone())).collect();
    println!("lookahead k = {k}\n");
    println!("| strategy | fewest X moves to win | nodes | winning game (columns, X first) |");
    println!("|---|---|---|---|");
    let all: Vec<(String, String)> = named.iter().map(|(n, s)| (n.to_string(), s.to_string())).chain(extra).collect();
    for (name, spec) in all {
        let mut st = Strat { s: parse(&spec), fail: vec![HashMap::new(); k + 1], replies: vec![HashMap::new(); k + 1], nodes: 0 };
        let mut res = None;
        for d in 1..=dmax {
            let mut pv = Vec::new();
            if st.xwin(&Pos::new(), d, k, &mut pv) {
                res = Some((d, pv));
                break;
            }
        }
        match res {
            Some((d, pv)) => {
                let g: String = pv.iter().map(|&c| format!("{:x}", c & 15)).collect();
                println!("| {name} | {d} | {} | {g} |", st.nodes);
            }
            None => println!("| {name} | > {dmax} | {} | – |", st.nodes),
        }
    }
}
