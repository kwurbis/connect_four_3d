//! Idea 40: positional games on a hypergraph H and on its dual H*.
//!
//! H* swaps points and lines: every winning line of H becomes a point (a
//! move), and every cell of H becomes the winning set of all lines through
//! it ("own every line through one cell"). This example solves, for small
//! hypergraphs and their duals:
//!   strong game  (both players try to complete a set first; value for the
//!                 first player: win / draw / loss)
//!   Maker-Breaker with Maker first and with Breaker first
//! by plain negamax with a transposition table and the forced-move rules
//! (win at once, block a single open threat, lose against two).
//! No gravity: gravity lives on the cells and has no meaning in the dual.
//!
//! Usage: dual [NODE_LIMIT]
use std::collections::HashMap;

type Set = u128;

struct Hyper {
    name: String,
    n: usize,
    sets: Vec<Set>,
}

impl Hyper {
    fn dual(&self, name: &str) -> Hyper {
        let mut sets = Vec::new();
        for p in 0..self.n {
            let mut s: Set = 0;
            for (i, &l) in self.sets.iter().enumerate() {
                if l >> p & 1 == 1 {
                    s |= 1 << i;
                }
            }
            if s != 0 {
                sets.push(s);
            }
        }
        sets.sort();
        sets.dedup();
        Hyper { name: name.into(), n: self.sets.len(), sets }
    }
    fn sizes(&self) -> String {
        let mut c: HashMap<u32, usize> = HashMap::new();
        for s in &self.sets {
            *c.entry(s.count_ones()).or_default() += 1;
        }
        let mut v: Vec<_> = c.into_iter().collect();
        v.sort();
        v.iter().map(|(k, m)| format!("{m}x{k}")).collect::<Vec<_>>().join(" ")
    }
}

/// Lines of the n^d tic-tac-toe cube (every line of length n).
fn cube(n: usize, d: usize) -> Hyper {
    let cells = n.pow(d as u32);
    let mut sets = Vec::new();
    // direction vector in {-1,0,1}^d, first nonzero = +1
    let dirs = 3usize.pow(d as u32);
    for dv in 0..dirs {
        let dir: Vec<i32> = (0..d).map(|k| (dv / 3usize.pow(k as u32) % 3) as i32 - 1).collect();
        match dir.iter().find(|&&x| x != 0) {
            Some(&1) => {}
            _ => continue,
        }
        for c in 0..cells {
            let start: Vec<i32> = (0..d).map(|k| (c / n.pow(k as u32) % n) as i32).collect();
            let mut s: Set = 0;
            let mut ok = true;
            for t in 0..n as i32 {
                let mut idx = 0usize;
                for k in 0..d {
                    let x = start[k] + t * dir[k];
                    if x < 0 || x >= n as i32 {
                        ok = false;
                        break;
                    }
                    idx += x as usize * n.pow(k as u32);
                }
                if !ok {
                    break;
                }
                s |= 1 << idx;
            }
            if ok {
                // count each line once: start must be the line's first cell
                let prev_ok = (0..d).all(|k| {
                    let x = start[k] - dir[k];
                    x >= 0 && x < n as i32
                });
                if !prev_ok {
                    sets.push(s);
                }
            }
        }
    }
    Hyper { name: format!("{n}^{d}"), n: cells, sets }
}

/// Affine plane AG(2,q) for prime q: q^2 points, q^2+q lines.
fn affine(q: usize) -> Hyper {
    let mut sets = Vec::new();
    for x0 in 0..q {
        // vertical lines x = x0
        let mut s: Set = 0;
        for y in 0..q {
            s |= 1 << (x0 + q * y);
        }
        sets.push(s);
    }
    for m in 0..q {
        for b in 0..q {
            let mut s: Set = 0;
            for x in 0..q {
                s |= 1 << (x + q * ((m * x + b) % q));
            }
            sets.push(s);
        }
    }
    Hyper { name: format!("AG(2,{q})"), n: q * q, sets }
}

/// Fano plane PG(2,2).
fn fano() -> Hyper {
    let l = [[0, 1, 2], [0, 3, 4], [0, 5, 6], [1, 3, 5], [1, 4, 6], [2, 3, 6], [2, 4, 5]];
    let sets = l.iter().map(|t| t.iter().fold(0u128, |s, &p| s | 1 << p)).collect();
    Hyper { name: "Fano".into(), n: 7, sets }
}

struct Solver<'a> {
    h: &'a Hyper,
    through: Vec<Vec<Set>>,
    tt: HashMap<(Set, Set), i8>,
    nodes: u64,
    limit: u64,
    maker_breaker: bool,
}

const UNKNOWN: i8 = 99;

impl<'a> Solver<'a> {
    fn new(h: &'a Hyper, maker_breaker: bool, limit: u64) -> Self {
        let through = (0..h.n).map(|p| h.sets.iter().copied().filter(|s| s >> p & 1 == 1).collect()).collect();
        Solver { h, through, tt: HashMap::new(), nodes: 0, limit, maker_breaker }
    }

    /// Strong game: value for the side to move (`me` owns `a`, other owns `b`):
    /// 1 win, 0 draw, -1 loss.
    fn strong(&mut self, a: Set, b: Set) -> i8 {
        self.nodes += 1;
        if self.nodes > self.limit {
            return UNKNOWN;
        }
        let all: Set = if self.h.n == 128 { !0 } else { (1u128 << self.h.n) - 1 };
        let free = all & !a & !b;
        if free == 0 {
            return 0;
        }
        if let Some(&v) = self.tt.get(&(a, b)) {
            return v;
        }
        // immediate win / threats
        let mut opp_threat: Set = 0;
        for &s in &self.h.sets {
            if s & b == 0 && (s & !a).count_ones() == 1 {
                return 1;
            }
            if s & a == 0 && (s & !b).count_ones() == 1 {
                opp_threat |= s & !b;
            }
        }
        let moves = if opp_threat != 0 {
            if opp_threat.count_ones() >= 2 {
                self.tt.insert((a, b), -1);
                return -1;
            }
            opp_threat
        } else {
            free
        };
        let mut best = -1i8;
        let mut m = moves;
        // order: points on many live sets first
        let mut order: Vec<(usize, usize)> = Vec::new();
        while m != 0 {
            let p = m.trailing_zeros() as usize;
            m &= m - 1;
            let live = self.through[p].iter().filter(|&&s| s & b == 0 || s & a == 0).count();
            order.push((live, p));
        }
        order.sort_by(|x, y| y.cmp(x));
        for (_, p) in order {
            let v = self.strong(b, a | 1 << p);
            if v == UNKNOWN {
                return UNKNOWN;
            }
            let v = -v;
            if v > best {
                best = v;
                if best == 1 {
                    break;
                }
            }
        }
        self.tt.insert((a, b), best);
        best
    }

    /// Maker-Breaker: does Maker win? `mk` Maker's points, `br` Breaker's,
    /// `maker_to_move`.
    fn mb(&mut self, mk: Set, br: Set, maker_to_move: bool) -> Option<bool> {
        self.nodes += 1;
        if self.nodes > self.limit {
            return None;
        }
        let key = if maker_to_move { (mk, br) } else { (mk | 1u128 << 127, br) };
        if let Some(&v) = self.tt.get(&key) {
            return Some(v == 1);
        }
        let all: Set = if self.h.n == 128 { !0 } else { (1u128 << self.h.n) - 1 };
        let free = all & !mk & !br;
        // live sets (not hit by Breaker)
        let mut live_any = false;
        let mut threat: Set = 0; // Maker needs one more point
        let mut weight = vec![0f64; self.h.n];
        for &s in &self.h.sets {
            if s & br != 0 {
                continue;
            }
            live_any = true;
            let need = (s & !mk).count_ones();
            if need == 0 {
                return Some(true);
            }
            if need == 1 {
                threat |= s & !mk;
            }
            let w = 0.5f64.powi(need as i32);
            let mut r = s & !mk;
            while r != 0 {
                let p = r.trailing_zeros() as usize;
                r &= r - 1;
                weight[p] += w;
            }
        }
        if !live_any || free == 0 {
            return Some(false);
        }
        let res = if maker_to_move {
            if threat != 0 {
                true
            } else {
                let mut order: Vec<(f64, usize)> = Vec::new();
                let mut m = free;
                while m != 0 {
                    let p = m.trailing_zeros() as usize;
                    m &= m - 1;
                    if weight[p] > 0.0 {
                        order.push((weight[p], p));
                    }
                }
                order.sort_by(|x, y| y.partial_cmp(x).unwrap());
                let mut r = false;
                for (_, p) in order {
                    match self.mb(mk | 1 << p, br, false) {
                        None => return None,
                        Some(true) => {
                            r = true;
                            break;
                        }
                        _ => {}
                    }
                }
                r
            }
        } else {
            let moves = if threat != 0 {
                if threat.count_ones() >= 2 {
                    self.tt.insert(key, 1);
                    return Some(true);
                }
                threat
            } else {
                free
            };
            let mut order: Vec<(f64, usize)> = Vec::new();
            let mut m = moves;
            while m != 0 {
                let p = m.trailing_zeros() as usize;
                m &= m - 1;
                order.push((weight[p], p));
            }
            order.sort_by(|x, y| y.partial_cmp(x).unwrap());
            let mut r = true;
            for (_, p) in order {
                match self.mb(mk, br | 1 << p, true) {
                    None => return None,
                    Some(false) => {
                        r = false;
                        break;
                    }
                    _ => {}
                }
            }
            r
        };
        self.tt.insert(key, res as i8);
        Some(res)
    }
}

fn show(h: &Hyper, limit: u64) {
    let strong = {
        let mut s = Solver::new(h, false, limit);
        let v = s.strong(0, 0);
        match v {
            1 => "1st wins".to_string(),
            0 => "draw".to_string(),
            -1 => "2nd wins".to_string(),
            _ => format!("? (>{limit} nodes)"),
        }
    };
    let mb = |first: bool| {
        let mut s = Solver::new(h, true, limit);
        match s.mb(0, 0, first) {
            Some(true) => "Maker".to_string(),
            Some(false) => "Breaker".to_string(),
            None => "?".to_string(),
        }
    };
    let _ = mb;
    println!(
        "{:<14} pts {:>3} sets {:>3} [{}]  strong: {:<16} MB maker-first: {:<8} MB breaker-first: {}",
        h.name,
        h.n,
        h.sets.len(),
        h.sizes(),
        strong,
        mb(true),
        mb(false)
    );
}

fn strong_value(h: &Hyper, limit: u64) -> i8 {
    Solver::new(h, false, limit).strong(0, 0)
}

/// Random k-uniform hypergraphs: joint table of strong values on H and H*.
fn random_study(count: usize, seed: u64, limit: u64) {
    let mut x = seed;
    let mut rnd = |m: u64| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x % m
    };
    let mut table = HashMap::new();
    let mut done = 0;
    let mut tries = 0;
    while done < count && tries < count * 20 {
        tries += 1;
        let n = 8 + rnd(5) as usize;
        let m = 6 + rnd(8) as usize;
        let k = 3 + rnd(2) as u32;
        let mut sets = Vec::new();
        for _ in 0..m {
            let mut s: Set = 0;
            while s.count_ones() < k {
                s |= 1 << rnd(n as u64);
            }
            sets.push(s);
        }
        sets.sort();
        sets.dedup();
        let cover = sets.iter().fold(0u128, |a, &s| a | s);
        if cover.count_ones() as usize != n {
            continue;
        }
        let h = Hyper { name: "rand".into(), n, sets };
        let d = h.dual("rand*");
        if d.sets.len() != n {
            continue; // two cells on exactly the same lines
        }
        let a = strong_value(&h, limit);
        let b = strong_value(&d, limit);
        if a == UNKNOWN || b == UNKNOWN {
            continue;
        }
        *table.entry((a, b)).or_insert(0) += 1;
        done += 1;
    }
    let name = |v: i8| match v { 1 => "1st wins", 0 => "draw", _ => "2nd wins" };
    println!("random hypergraphs: {done} (8-12 points, 6-13 sets of size 3-4)");
    println!("{:<10} | {:>10} {:>10} {:>10}   (columns: value on H*)", "H \\ H*", "1st wins", "draw", "2nd wins");
    for a in [1i8, 0, -1] {
        println!("{:<10} | {:>10} {:>10} {:>10}", name(a), table.get(&(a, 1)).unwrap_or(&0), table.get(&(a, 0)).unwrap_or(&0), table.get(&(a, -1)).unwrap_or(&0));
    }
}

fn main() {
    let limit: u64 = std::env::args().nth(1).map_or(50_000_000, |s| s.parse().unwrap());
    if std::env::args().nth(2).as_deref() == Some("qubic") {
        let d = cube(4, 3).dual("4^3*");
        let first = std::env::args().nth(3).as_deref() != Some("breaker");
        let mut s = Solver::new(&d, true, limit);
        let t = std::time::Instant::now();
        let r = s.mb(0, 0, first);
        println!("4^3* MB {}: {:?} nodes {} tt {} {:.1}s", if first {"maker-first"} else {"breaker-first"}, r, s.nodes, s.tt.len(), t.elapsed().as_secs_f64());
        return;
    }
    if std::env::args().nth(2).as_deref() == Some("random") {
        let count = std::env::args().nth(3).map_or(500, |s| s.parse().unwrap());
        random_study(count, 12345, limit);
        return;
    }
    let mut list = vec![cube(3, 2), cube(4, 2), cube(5, 2), cube(3, 3), affine(3), fano(), affine(5)];
    let c4 = cube(4, 3);
    list.push(c4);
    for h in &list {
        let d = h.dual(&format!("{}*", h.name));
        if h.n <= 64 && h.name != "4^3" {
            show(h, limit);
        } else {
            println!("{:<14} pts {:>3} sets {:>3} [{}]  (primal: known from literature)", h.name, h.n, h.sets.len(), h.sizes());
        }
        show(&d, limit);
    }
}
