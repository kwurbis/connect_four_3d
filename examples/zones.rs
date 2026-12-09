//! Idea 36: proof-relative zones ("Zwangszonen") between sibling O replies.
//!
//! At an O node Q, call a reply `a` an *O-dead tempo reply* if cell `a` and
//! every cell above it in its column lie only on lines that already hold an
//! X stone (O can never win through them). Relaxation G': X gives up every
//! line through such a region. In G' those regions are dead for both sides,
//! so by tempo pooling (idea 1, Theorem 2) all O-dead tempo replies lead to
//! positions of equal value. X has fewer lines in G' and O the same, so an
//! X win in G' is an X win in the real game: one relaxed proof settles all
//! of these siblings at once.
//!
//! The example measures (A) how often such sibling groups exist, by stone
//! count, on random no-blunder games from a start line, and (B) how often
//! the relaxed proof succeeds, against the real values (plain search, no
//! rules; both are re-checked: relaxed win must imply real win).
//!
//! (C) replays the cheapest sibling's whole proof (Kawano's simulation) on
//! every other proven sibling, for stone counts MIN_C..MIN_B.
//!
//! Usage: zones START GAMES SEED BUDGET MIN_B MIN_C
//!   START  move string (default 0fc3484b7), GAMES random games,
//!   BUDGET node limit per solve, MIN_B smallest stone count for part B.
use c43d::board::{bit, geo};
use c43d::rng::Rng;
use std::collections::HashMap;

const FULL: u64 = !0;

struct Lines {
    /// per side: the lines through each cell
    cell: [Vec<Vec<u64>>; 2],
    all: [Vec<u64>; 2],
}

impl Lines {
    fn new(xl: &[u64], ol: &[u64]) -> Lines {
        let mk = |ls: &[u64]| (0..64).map(|c| ls.iter().copied().filter(|l| l & bit(c) != 0).collect()).collect();
        Lines { cell: [mk(xl), mk(ol)], all: [xl.to_vec(), ol.to_vec()] }
    }
    fn threats(&self, s: usize, own: u64, opp: u64) -> u64 {
        let mut t = 0;
        for &l in &self.all[s] {
            if l & opp == 0 && (l & own).count_ones() == 3 {
                t |= l & !own;
            }
        }
        t
    }
}

fn playable(occ: u64) -> u64 {
    !occ & ((occ << 16) | 0xFFFF)
}

struct Solver<'a> {
    l: &'a Lines,
    tt: HashMap<(u64, u64), bool>,
    nodes: u64,
    budget: u64,
    out: bool,
    /// winning X move per X node (for simulation)
    best: HashMap<(u64, u64), u8>,
}

impl<'a> Solver<'a> {
    fn new(l: &'a Lines, budget: u64) -> Self {
        Solver { l, tt: HashMap::new(), nodes: 0, budget, out: false, best: HashMap::new() }
    }
    /// Does X win? st = [x, o], side to move from the stone count parity.
    fn solve(&mut self, st: [u64; 2]) -> Option<bool> {
        self.out = false;
        let r = self.search(st);
        if self.out { None } else { Some(r) }
    }
    fn search(&mut self, st: [u64; 2]) -> bool {
        self.nodes += 1;
        if self.nodes > self.budget {
            self.out = true;
            return false;
        }
        let occ = st[0] | st[1];
        let me = (occ.count_ones() & 1) as usize;
        let pl = playable(occ);
        if pl == 0 {
            return false;
        }
        if let Some(&v) = self.tt.get(&(st[0], st[1])) {
            return v;
        }
        let tm = self.l.threats(me, st[me], st[me ^ 1]) & !occ;
        if tm & pl != 0 {
            return me == 0;
        }
        let to = self.l.threats(me ^ 1, st[me ^ 1], st[me]) & !occ;
        let top = to & pl;
        let lose = me == 1; // value if the mover loses: X wins iff O loses
        let mut moves = if top != 0 {
            if top.count_ones() >= 2 {
                return lose;
            }
            top
        } else {
            pl
        };
        // moves directly below an opponent threat lose at once
        moves &= !(to >> 16);
        // order: moves making own threats first, then central cells
        let mut list: Vec<(i32, usize)> = Vec::new();
        let mut m = moves;
        while m != 0 {
            let c = m.trailing_zeros() as usize;
            m &= m - 1;
            let own = st[me] | bit(c);
            let mut sc = 0;
            for &l in &self.l.cell[me][c] {
                if l & st[me ^ 1] == 0 {
                    sc += [0, 1, 3, 20, 100][(l & own).count_ones() as usize];
                }
            }
            let (x, y) = ((c & 3) as i32, ((c >> 2) & 3) as i32);
            sc += 3 - ((2 * x - 3).abs() + (2 * y - 3).abs()) / 2;
            list.push((-sc, c));
        }
        list.sort();
        let want = me == 0;
        let mut res = !want;
        for &(_, c) in &list {
            let mut ns = st;
            ns[me] |= bit(c);
            if self.search(ns) == want {
                res = want;
                if want {
                    self.best.insert((st[0], st[1]), c as u8);
                }
                break;
            }
            if self.out {
                return false;
            }
        }
        if !self.out {
            self.tt.insert((st[0], st[1]), res);
        }
        res
    }
}

/// Replays the X strategy of sibling proof `best` (O stone at `a` there)
/// on a position with the O stone at `b` instead; every O move is searched.
/// Returns Some(true) if the replay proves an X win, Some(false) if it fails.
fn simulate(l: &Lines, best: &HashMap<(u64, u64), u8>, st: [u64; 2], a: u64, b: u64, nodes: &mut u64, limit: u64) -> bool {
    *nodes += 1;
    if *nodes > limit {
        return false;
    }
    let occ = st[0] | st[1];
    let me = (occ.count_ones() & 1) as usize;
    let pl = playable(occ);
    if pl == 0 {
        return false;
    }
    let tm = l.threats(me, st[me], st[me ^ 1]) & !occ;
    if tm & pl != 0 {
        return me == 0;
    }
    let to = l.threats(me ^ 1, st[me ^ 1], st[me]) & !occ;
    let top = to & pl;
    if me == 0 {
        // X: the sibling's move in the corresponding position
        let o = if st[1] & a != 0 { st[1] } else { (st[1] & !b) | a };
        let Some(&m) = best.get(&(st[0], o)) else { return false };
        if pl & bit(m as usize) == 0 {
            return false;
        }
        let mut ns = st;
        ns[0] |= bit(m as usize);
        return simulate(l, best, ns, a, b, nodes, limit);
    }
    // O: every move (forced blocks and moves under X threats as in the search)
    if top.count_ones() >= 2 {
        return true;
    }
    let mut moves = if top != 0 { top } else { pl };
    moves &= !(to >> 16);
    while moves != 0 {
        let c = moves.trailing_zeros() as usize;
        moves &= moves - 1;
        let mut ns = st;
        ns[1] |= bit(c);
        if !simulate(l, best, ns, a, b, nodes, limit) {
            return false;
        }
    }
    true
}

fn parse(s: &str) -> [u64; 2] {
    let mut st = [0u64; 2];
    for (i, ch) in s.chars().enumerate() {
        let c = ch.to_digit(16).unwrap() as usize;
        let occ = st[0] | st[1];
        let cell = (0..4).map(|z| c + 16 * z).find(|&k| occ & bit(k) == 0).unwrap();
        st[i & 1] |= bit(cell);
    }
    st
}

/// cells of column region from `a` upward
fn above(a: usize) -> u64 {
    let mut r = 0;
    let mut k = a;
    while k < 64 {
        r |= bit(k);
        k += 16;
    }
    r
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let start = args.get(1).cloned().unwrap_or("0fc3484b7".into());
    let games: usize = args.get(2).map_or(200, |s| s.parse().unwrap());
    let seed: u64 = args.get(3).map_or(1, |s| s.parse().unwrap());
    let budget: u64 = args.get(4).map_or(2_000_000, |s| s.parse().unwrap());
    let min_b: u32 = args.get(5).map_or(37, |s| s.parse().unwrap());
    let g = geo();
    let full = Lines::new(&g.lines, &g.lines);
    let mut rng = Rng::new(seed);
    // A: per stone count: O nodes, replies, O-dead tempo replies, nodes with >= 2
    let mut a_stats: HashMap<u32, [u64; 4]> = HashMap::new();
    // B: per stone count: groups, all real wins, relaxed win, unknown, unsound, nodes real, nodes relaxed
    let mut b_stats: HashMap<u32, [u64; 7]> = HashMap::new();
    // C: per stone count: O nodes sampled, unknown, sibling pairs, simulated ok, nodes sim, nodes real (ok ones)
    let mut c_stats: HashMap<u32, [u64; 9]> = HashMap::new();
    let min_c: u32 = args.get(6).map_or(99, |s| s.parse().unwrap());
    for _ in 0..games {
        let mut st = parse(&start);
        loop {
            let occ = st[0] | st[1];
            let n = occ.count_ones();
            let me = (n & 1) as usize;
            let pl = playable(occ);
            if pl == 0 {
                break;
            }
            let tm = full.threats(me, st[me], st[me ^ 1]) & !occ;
            if tm & pl != 0 {
                break;
            }
            let to = full.threats(me ^ 1, st[me ^ 1], st[me]) & !occ;
            if me == 1 {
                // O node: classify replies
                let mut dead = 0u64; // O-dead cells (every line through them holds an X stone)
                for c in 0..64 {
                    if g.lines.iter().all(|&l| l & bit(c) == 0 || l & st[0] != 0) {
                        dead |= bit(c);
                    }
                }
                let mut r = Vec::new();
                let mut p = pl;
                while p != 0 {
                    let c = p.trailing_zeros() as usize;
                    p &= p - 1;
                    if above(c) & !dead == 0 {
                        r.push(c);
                    }
                }
                let e = a_stats.entry(n).or_default();
                e[0] += 1;
                e[1] += pl.count_ones() as u64;
                e[2] += r.len() as u64;
                if r.len() >= 2 {
                    e[3] += 1;
                }
                if r.len() >= 2 && n >= min_b && to & pl == 0 {
                    let region: u64 = r.iter().map(|&c| above(c)).fold(0, |a, b| a | b);
                    let xl: Vec<u64> = g.lines.iter().copied().filter(|l| l & region == 0).collect();
                    let relaxed = Lines::new(&xl, &g.lines);
                    let b = b_stats.entry(n).or_default();
                    b[0] += 1;
                    let mut all_real = Some(true);
                    let mut nreal = 0;
                    for &c in &r {
                        let mut s = Solver::new(&full, budget);
                        let mut ns = st;
                        ns[1] |= bit(c);
                        let v = s.solve(ns);
                        nreal += s.nodes;
                        all_real = match (all_real, v) {
                            (Some(true), Some(v)) => Some(v),
                            (Some(false), _) => Some(false),
                            _ => None,
                        };
                    }
                    let mut s = Solver::new(&relaxed, budget);
                    let mut ns = st;
                    ns[1] |= bit(r[0]);
                    let rv = s.solve(ns);
                    let nrel = s.nodes;
                    // the theory says all group members have the same relaxed value: check one more
                    let mut s2 = Solver::new(&relaxed, budget);
                    let mut ns2 = st;
                    ns2[1] |= bit(r[1]);
                    let rv2 = s2.solve(ns2);
                    if rv.is_some() && rv2.is_some() && rv != rv2 {
                        b[4] += 1;
                    }
                    match (all_real, rv) {
                        (Some(ar), Some(rv)) => {
                            if ar {
                                b[1] += 1;
                            }
                            if rv {
                                b[2] += 1;
                            }
                            if rv && !ar {
                                b[4] += 1;
                            }
                            b[5] += nreal;
                            b[6] += nrel;
                        }
                        _ => b[3] += 1,
                    }
                }
            }
            if me == 1 && n >= min_c && n < min_b && to & pl == 0 && rng.next() % 4 == 0 {
                // C: solve every O reply, then replay the first proof on the proven siblings
                let mut proofs: Vec<(usize, Solver)> = Vec::new();
                let mut wins = Vec::new();
                let mut unknown = false;
                let mut p = pl;
                while p != 0 {
                    let c = p.trailing_zeros() as usize;
                    p &= p - 1;
                    let mut s = Solver::new(&full, budget);
                    let mut ns = st;
                    ns[1] |= bit(c);
                    match s.solve(ns) {
                        Some(true) => {
                            wins.push((c, s.nodes));
                            proofs.push((c, s));
                        }
                        Some(false) => {}
                        None => unknown = true,
                    }
                }
                let e = c_stats.entry(n).or_default();
                e[0] += 1;
                if unknown {
                    e[1] += 1;
                } else if wins.len() >= 2 {
                    // donor: the cheapest proof; also: any other proven sibling as donor
                    let di = (0..proofs.len()).min_by_key(|&i| proofs[i].1.nodes).unwrap();
                    let (da, ds) = (proofs[di].0, &proofs[di].1);
                    for &(c, nreal) in &wins {
                        if c == da {
                            continue;
                        }
                        let mut ns = st;
                        ns[1] |= bit(c);
                        let mut nodes = 0;
                        let ok = simulate(&full, &ds.best, ns, bit(da), bit(c), &mut nodes, budget);
                        e[2] += 1;
                        e[6] += nreal;
                        if ok {
                            e[3] += 1;
                            e[4] += nodes;
                            e[5] += nreal;
                        }
                        let any = proofs.iter().any(|(a2, s2)| {
                            let mut nn = 0;
                            *a2 != c && simulate(&full, &s2.best, ns, bit(*a2), bit(c), &mut nn, budget)
                        });
                        if any {
                            e[7] += 1;
                            e[8] += nreal;
                        }
                    }
                }
            }
            // next move: forced block, else random move not below an opponent threat
            let top = to & pl;
            let mut cand = if top != 0 { top } else { pl & !(to >> 16) };
            if cand == 0 {
                cand = pl;
            }
            let k = (rng.next() % cand.count_ones() as u64) as usize;
            let mut c = cand;
            for _ in 0..k {
                c &= c - 1;
            }
            st[me] |= bit(c.trailing_zeros() as usize);
            let _ = FULL;
        }
    }
    println!("A: O nodes by stone count (random no-blunder games from {start}, {games} games)");
    println!("stones  nodes  replies/node  O-dead-tempo/node  share with >=2");
    let mut ks: Vec<_> = a_stats.keys().copied().collect();
    ks.sort();
    for k in ks {
        let e = a_stats[&k];
        println!("{k:6} {:6} {:12.2} {:18.2} {:13.1}%", e[0], e[1] as f64 / e[0] as f64, e[2] as f64 / e[0] as f64, 100.0 * e[3] as f64 / e[0] as f64);
    }
    println!("B: groups of >= 2 O-dead tempo replies, no X threat open");
    println!("stones groups all-real-win relaxed-win unknown UNSOUND nodes-real nodes-relaxed");
    println!("C: full simulation of the cheapest sibling proof (O nodes with no X threat open, 1 in 4 sampled)");
    println!("stones sampled unknown sib-wins cheapest-donor-ok  (share of real nodes)  any-donor-ok  (share of real nodes)");
    let mut kc: Vec<_> = c_stats.keys().copied().collect();
    kc.sort();
    for k in kc {
        let e = c_stats[&k];
        let pc = |a: u64, b: u64| 100.0 * a as f64 / b.max(1) as f64;
        println!("{k:6} {:7} {:7} {:8} {:8} {:5.1}%  ({:5.1}% of {:9})  {:8} {:5.1}%  ({:5.1}%)", e[0], e[1], e[2], e[3], pc(e[3], e[2]), pc(e[5], e[6]), e[6], e[7], pc(e[7], e[2]), pc(e[8], e[6]));
    }
    let mut ks: Vec<_> = b_stats.keys().copied().collect();
    ks.sort();
    for k in ks {
        let b = b_stats[&k];
        println!("{k:6} {:6} {:12} {:11} {:7} {:7} {:10} {:13}", b[0], b[1], b[2], b[3], b[4], b[5], b[6]);
    }
}
