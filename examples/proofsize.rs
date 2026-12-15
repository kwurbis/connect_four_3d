//! Idea 48: how far is a proof that follows the move ordering from the
//! smallest proof, and does the gap grow with depth?
//!
//! For X-win positions at K stones (X to move) the whole game below is solved
//! exactly. Then the proof tree of several X strategies is counted. All of
//! them play only winning moves; they differ in which winning move X takes:
//!   min    : the winning move with the smallest proof tree below (exact DP)
//!   order  : the first winning move in the solver's move ordering
//!   rand   : a random winning move (fixed per position)
//!   max    : the winning move with the largest proof tree below
//!   vcf    : the first in order that wins within 2 more X moves, else order
//!   narrow : the one that leaves O the fewest replies, ties by order
//!   fast   : the one with the quickest forced win, ties by order
//!   zlaw   : the first that the zugzwang law of idea 26 calls an X win
//! Tactics as in the solver: a side that can win at once is a leaf; a side
//! that must block has only the blocking move; two open threats decide.
//! Tree size counts every node of the proof tree; DAG size counts its
//! distinct positions up to the 8 symmetries.
//! Output: a line per root, then per win depth d (X moves to the win when X
//! hurries and O delays): "#D" policy tree / min tree over all winning X
//! positions, "#G" sampled DAG sizes / those of the min-tree strategy, "#S"
//! plain search cost under X orders that do not know the winning moves.
//! Usage: proofsize K N SEED [NODE_LIMIT] [gap]
//! With "gap" only the exact solve runs, followed by the score-gap study of
//! the move ordering ("#Q", "#B" lines): does the ordering miss more often
//! when the top scores are close, and what would a discrepancy count that
//! ignores near-ties cost?
use c43d::board::{apply_sym, has_line, Pos};
use c43d::rng::Rng;
use c43d::solver::{find_forcing, move_score, Seq};
use std::collections::{HashMap, HashSet};

type Key = (u64, u64);

fn canon(p: &Pos) -> Key {
    let mut best = (p.stones[0], p.stones[1]);
    for s in 1..8 {
        let k = (apply_sym(s, p.stones[0]), apply_sym(s, p.stones[1]));
        if k < best {
            best = k;
        }
    }
    best
}

fn bits(mut m: u64) -> impl Iterator<Item = usize> {
    std::iter::from_fn(move || {
        if m == 0 {
            None
        } else {
            let c = m.trailing_zeros() as usize;
            m &= m - 1;
            Some(c)
        }
    })
}

/// candidate moves of the side to move (no immediate win available):
/// the forced block if any, else every legal move; best move score first
fn cands(p: &Pos) -> Vec<usize> {
    let me = p.side();
    let pl = p.playable();
    let block = p.threats[me ^ 1] & pl;
    let m = if block != 0 { block } else { pl };
    let mut sc: Vec<(u32, usize)> = bits(m).map(|c| (move_score(p, c, pl), c)).collect();
    sc.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    sc.into_iter().map(|x| x.1).collect()
}

/// O's replies that need a proof: 0 if X has two open threats, the forced
/// block if X has one, else every legal move except those directly below
/// an X threat (they lose at once)
fn o_branch(q: &Pos) -> u32 {
    let pl = q.playable();
    let xt = q.threats[0] & pl;
    if xt.count_ones() >= 2 {
        0
    } else if xt != 0 {
        1
    } else {
        (pl & !(q.threats[0] >> 16)).count_ones()
    }
}

#[derive(Clone, Copy)]
struct E {
    win: bool,
    tmin: u64,
    /// X moves to the win when X hurries and O delays (1 = wins now)
    d: u8,
}

struct Ctx {
    memo: HashMap<Key, E>,
    nodes: u64,
    limit: u64,
    aborted: bool,
}

const LOSS: E = E { win: false, tmin: 0, d: 0 };

impl Ctx {
    /// exact value for X and the smallest proof tree below
    fn eval(&mut self, p: &Pos) -> E {
        let key = canon(p);
        if let Some(e) = self.memo.get(&key) {
            return *e;
        }
        self.nodes += 1;
        if self.nodes > self.limit {
            self.aborted = true;
            return LOSS;
        }
        let me = p.side();
        let pl = p.playable();
        let e = if me == 0 {
            if p.threats[0] & pl != 0 {
                E { win: true, tmin: 1, d: 1 }
            } else if (p.threats[1] & pl).count_ones() >= 2 {
                LOSS
            } else {
                let mut best: Option<u64> = None;
                let mut dmin = u8::MAX;
                for c in cands(p) {
                    let ce = self.eval(&p.play(c));
                    if self.aborted {
                        return LOSS;
                    }
                    if ce.win {
                        dmin = dmin.min(ce.d);
                        if best.map_or(true, |b| ce.tmin < b) {
                            best = Some(ce.tmin);
                        }
                    }
                }
                match best {
                    Some(t) => E { win: true, tmin: t.saturating_add(1), d: dmin + 1 },
                    None => LOSS,
                }
            }
        } else if p.threats[1] & pl != 0 || pl == 0 {
            LOSS
        } else if (p.threats[0] & pl).count_ones() >= 2 {
            E { win: true, tmin: 1, d: 1 }
        } else {
            let mut sum = 1u64;
            let mut dmax = 0u8;
            let mut win = true;
            for c in cands(p) {
                let ce = self.eval(&p.play(c));
                if self.aborted {
                    return LOSS;
                }
                if !ce.win {
                    win = false;
                    break;
                }
                sum = sum.saturating_add(ce.tmin);
                dmax = dmax.max(ce.d);
            }
            if win {
                E { win: true, tmin: sum, d: dmax }
            } else {
                LOSS
            }
        };
        self.memo.insert(key, e);
        e
    }

    fn win(&self, p: &Pos) -> bool {
        self.memo.get(&canon(p)).map_or(false, |e| e.win)
    }

    /// X's winning moves at an X node without an immediate win, in move order
    fn winning(&self, p: &Pos) -> Vec<usize> {
        cands(p).into_iter().filter(|&c| self.win(&p.play(c))).collect()
    }

    fn x_leaf(p: &Pos) -> bool {
        p.threats[0] & p.playable() != 0
    }

    fn o_leaf(p: &Pos) -> bool {
        (p.threats[0] & p.playable()).count_ones() >= 2
    }

    /// X's choice under a policy; `t` holds the policy's tree sizes (for max)
    fn choose(&self, p: &Pos, pol: u8, t: &HashMap<Key, u64>) -> usize {
        let w = self.winning(p);
        match pol {
            0 => w[0],
            1 => {
                let k = canon(p);
                let h = (k.0 ^ k.1.rotate_left(29)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
                w[(h >> 33) as usize % w.len()]
            }
            2 => *w.iter().max_by_key(|&&c| (t[&canon(&p.play(c))], std::cmp::Reverse(c))).unwrap(),
            4 => *w.iter().find(|&&c| self.memo[&canon(&p.play(c))].d <= 2).unwrap_or(&w[0]),
            5 => *w.iter().min_by_key(|&&c| (o_branch(&p.play(c)), w.iter().position(|&x| x == c))).unwrap(),
            6 => *w.iter().min_by_key(|&&c| (self.memo[&canon(&p.play(c))].d, w.iter().position(|&x| x == c))).unwrap(),
            7 => *w.iter().find(|&&c| c43d::zlaw::predict_x_wins(&p.play(c)) == Some(true)).unwrap_or(&w[0]),
            _ => *w.iter().min_by_key(|&&c| (self.memo[&canon(&p.play(c))].tmin, c)).unwrap(),
        }
    }

    /// Smallest proof tree in which X follows the move ordering with at most
    /// `dl` discrepancies per line (the move at rank i costs i), deviating
    /// only where `free` allows: mode 0 anywhere, 1 in the first `t` X moves
    /// from the root, 2 from the `t`-th X move on (None: no such proof).
    fn lds(&self, p: &Pos, dl: u32, root: u32, mode: u8, t: u32, lm: &mut HashMap<(Key, u32), Option<u64>>) -> Option<u64> {
        let key = (canon(p), dl);
        if let Some(&v) = lm.get(&key) {
            return v;
        }
        let v = if p.side() == 0 {
            if Self::x_leaf(p) {
                Some(1)
            } else if !self.win(p) {
                None
            } else {
                let xd = (p.moves - root) / 2;
                let free = match mode {
                    0 => true,
                    1 => xd < t,
                    _ => xd >= t,
                };
                let mut best: Option<u64> = None;
                for (i, c) in cands(p).into_iter().enumerate() {
                    let cost = i as u32;
                    if cost > 0 && (!free || cost > dl) {
                        break;
                    }
                    if let Some(x) = self.lds(&p.play(c), dl - cost, root, mode, t, lm) {
                        best = Some(best.map_or(x, |b| b.min(x)));
                    }
                }
                best.map(|b| b.saturating_add(1))
            }
        } else if !self.win(p) {
            // checked first: O may have an immediate win next to X's threats
            None
        } else if Self::o_leaf(p) {
            Some(1)
        } else {
            let mut sum = Some(1u64);
            for c in cands(p) {
                match self.lds(&p.play(c), dl, root, mode, t, lm) {
                    Some(x) => sum = sum.map(|s| s.saturating_add(x)),
                    None => {
                        sum = None;
                        break;
                    }
                }
            }
            sum
        };
        lm.insert(key, v);
        v
    }

    /// proof tree size when X follows the policy
    fn tpol(&self, p: &Pos, pol: u8, t: &mut HashMap<Key, u64>) -> u64 {
        let key = canon(p);
        if let Some(&v) = t.get(&key) {
            return v;
        }
        let v = if p.side() == 0 {
            if Self::x_leaf(p) {
                1
            } else {
                if pol == 2 {
                    for c in self.winning(p) {
                        self.tpol(&p.play(c), pol, t);
                    }
                }
                let c = self.choose(p, pol, t);
                self.tpol(&p.play(c), pol, t).saturating_add(1)
            }
        } else if Self::o_leaf(p) {
            1
        } else {
            let mut s = 1u64;
            for c in cands(p) {
                s = s.saturating_add(self.tpol(&p.play(c), pol, t));
            }
            s
        };
        t.insert(key, v);
        v
    }

    /// distinct positions of the policy's proof, and the deepest X move count
    fn dag(&self, p: &Pos, pol: u8, t: &HashMap<Key, u64>, seen: &mut HashSet<Key>, xd: u32, maxd: &mut u32) {
        if !seen.insert(canon(p)) {
            return;
        }
        if p.side() == 0 {
            *maxd = (*maxd).max(xd + 1);
            if !Self::x_leaf(p) {
                let c = self.choose(p, pol, t);
                self.dag(&p.play(c), pol, t, seen, xd + 1, maxd);
            }
        } else if !Self::o_leaf(p) {
            for c in cands(p) {
                self.dag(&p.play(c), pol, t, seen, xd, maxd);
            }
        }
    }
}

/// X's moves in a search order without knowing which win:
/// 0 move score; 1 fewest O replies first; 2/3 move score minus W x O replies
fn x_order(p: &Pos, ord: u8) -> Vec<usize> {
    let pl = p.playable();
    let block = p.threats[1] & pl;
    let m = if block != 0 { block } else { pl };
    let mut sc: Vec<(i64, i64, usize)> = bits(m)
        .map(|c| {
            let s = move_score(p, c, pl) as i64;
            let b = if ord == 0 { 0 } else { o_branch(&p.play(c)) as i64 };
            match ord {
                0 => (s, 0, c),
                1 => (-b, s, c),
                2 => (s - 50 * b, 0, c),
                _ => (s - 200 * b, 0, c),
            }
        })
        .collect();
    sc.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)).then(a.2.cmp(&b.2)));
    sc.into_iter().map(|x| x.2).collect()
}

/// depth-first proof search with an exact table; returns X wins, counts nodes
fn dfs(p: &Pos, ord: u8, tt: &mut HashMap<Key, bool>, nodes: &mut u64) -> bool {
    let key = canon(p);
    if let Some(&v) = tt.get(&key) {
        return v;
    }
    *nodes += 1;
    let pl = p.playable();
    let v = if p.side() == 0 {
        if p.threats[0] & pl != 0 {
            true
        } else if (p.threats[1] & pl).count_ones() >= 2 {
            false
        } else {
            x_order(p, ord).into_iter().any(|c| dfs(&p.play(c), ord, tt, nodes))
        }
    } else if p.threats[1] & pl != 0 || pl == 0 {
        false
    } else if (p.threats[0] & pl).count_ones() >= 2 {
        true
    } else {
        cands(p).into_iter().all(|c| dfs(&p.play(c), ord, tt, nodes))
    };
    tt.insert(key, v);
    v
}

/// cheap playout move: tactics, else the move score with a little noise
fn pick(p: &Pos, rng: &mut Rng) -> usize {
    let me = p.side();
    let pl = p.playable();
    if p.threats[me] & pl != 0 {
        return (p.threats[me] & pl).trailing_zeros() as usize;
    }
    let block = p.threats[me ^ 1] & pl;
    if block != 0 {
        return block.trailing_zeros() as usize;
    }
    let mut cand = pl & !(p.threats[me ^ 1] >> 16);
    if cand == 0 {
        cand = pl;
    }
    let mut sc: Vec<(u32, usize)> = bits(cand).map(|c| (move_score(p, c, pl), c)).collect();
    sc.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let k = if rng.next() % 2 == 0 { 0 } else { (rng.next() % sc.len().min(4) as u64) as usize };
    sc[k].1
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let k: u32 = a[1].parse().unwrap();
    let n: usize = a[2].parse().unwrap();
    let mut rng = Rng::new(a[3].parse().unwrap());
    let limit: u64 = a.get(4).map_or(30_000_000, |s| s.parse().unwrap());
    let gap_only = a.get(5).map_or(false, |s| s == "gap");
    // score-gap study: per scheme (rank, then P = 0/10/25/50 %) and depth
    // group (d 2-3, d >= 4): positions, winner at cost 0, winner at cost <= 1,
    // sum of moves at cost 0, sum of moves at cost <= 1
    // schemes 5/6: forcing moves (that leave X an immediate threat) and quiet
    // moves are ranked separately, the first of each class is free; 6 also
    // frees ties within a class
    const GAPS: [u32; 7] = [u32::MAX, 0, 10, 25, 50, 1000, 1001];
    let mut qagg = [[[0f64; 5]; 2]; 7];
    // top move forcing / quiet, d group: positions, first wins, the best of
    // the other class wins (when the first loses)
    let mut fagg2 = [[[0f64; 5]; 2]; 2];
    // nodes where a forcing search of depth 4 finds no win (where the real
    // solver's probes fall back to the ordering), per d group: positions,
    // top move forcing, then for the orders rank / quiet-first / interleaved:
    // first wins, a winner among the first two, sum of the first winner's rank
    let mut vagg = [[0f64; 11]; 2];
    // per top-two gap bucket (tie, <= 10 %, <= 30 %, more) and depth group:
    // positions, first move wins, some move tied with the first wins
    let mut bagg = [[[0f64; 3]; 2]; 4];
    // policies: min, order, vcf (order after a short threat search), rand, max
    const POLS: [u8; 8] = [3, 0, 4, 1, 2, 5, 6, 7];
    const NAMES: [&str; 8] = ["min", "order", "vcf", "rand", "max", "narrow", "fast", "zlaw"];
    println!("# K pos | root_wins/moves | d | tree: {} | dag: same | solved_nodes secs", NAMES.join(" "));
    // per win depth d (X moves left with best defence), over every winning
    // X position met in the solves: count and sums of ln(policy tree / min tree)
    let mut agg: Vec<[f64; 8]> = vec![[0.0; 8]; 40];
    // per root win depth: roots, sums of ln(search nodes / score-order nodes) for narrow, W50, W200
    let mut sagg: Vec<[f64; 4]> = vec![[0.0; 4]; 40];
    // per win depth: sampled positions, sums of ln(policy DAG / min-policy DAG) for order, vcf, narrow, fast
    let mut dagg: Vec<[f64; 5]> = vec![[0.0; 5]; 40];
    // per win depth: positions, first winning move at rank 0 / rank <= 1 / rank <= 3,
    // sum of ranks, sum of (winning moves / candidates)
    let mut ragg: Vec<[f64; 6]> = vec![[0.0; 6]; 40];
    // LDS proofs from the root: per (allocation, D) roots, proofs found, sum ln(size / min)
    const LMODES: [(u8, u32, &str); 5] = [(0, 0, "anywhere"), (1, 2, "first 2 X moves"), (1, 4, "first 4 X moves"), (2, 2, "from X move 3 on"), (2, 4, "from X move 5 on")];
    let mut lagg = [[[0f64; 3]; 4]; 5];
    // the same over positions with a real choice (no forced block)
    let mut fagg: Vec<[f64; 6]> = vec![[0.0; 6]; 40];
    let mut found = 0;
    let mut tries = 0;
    while found < n && tries < 2000 * n {
        tries += 1;
        let mut p = Pos::from_moves("").unwrap();
        let mut ok = true;
        let mut s = String::new();
        while p.moves < k {
            let c = pick(&p, &mut rng);
            let me = p.side();
            s.push(std::char::from_digit((c % 16) as u32, 16).unwrap());
            p = p.play(c);
            if has_line(p.stones[me]) {
                ok = false;
                break;
            }
        }
        if !ok || p.side() != 0 || Ctx::x_leaf(&p) || p.threats[1] & p.playable() != 0 {
            continue;
        }
        let t0 = std::time::Instant::now();
        let mut cx = Ctx { memo: HashMap::new(), nodes: 0, limit, aborted: false };
        let e = cx.eval(&p);
        if cx.aborted {
            println!("# {k} {s} aborted after {} nodes", cx.nodes);
            continue;
        }
        if !e.win {
            continue;
        }
        found += 1;
        if gap_only {
            for (key, v) in cx.memo.iter() {
                if !v.win || v.d < 2 {
                    continue;
                }
                let q = Pos::from_stones(key.0, key.1);
                if q.side() != 0 || Ctx::x_leaf(&q) {
                    continue;
                }
                let cs = cands(&q);
                if cs.len() < 2 {
                    continue;
                }
                let pl = q.playable();
                let sc: Vec<u64> = cs.iter().map(|&c| move_score(&q, c, pl) as u64).collect();
                let wins: Vec<bool> = cs.iter().map(|&c| cx.win(&q.play(c))).collect();
                let dg = (v.d >= 4) as usize;
                let forcing: Vec<bool> = cs
                    .iter()
                    .map(|&c| {
                        let r = q.play(c);
                        r.threats[0] & r.playable() != 0
                    })
                    .collect();
                for (gi, &g) in GAPS.iter().enumerate() {
                    let cost: Vec<usize> = (0..cs.len())
                        .map(|j| match g {
                            u32::MAX => j,
                            1000 => (0..j).filter(|&i| forcing[i] == forcing[j]).count(),
                            1001 => (0..j).filter(|&i| forcing[i] == forcing[j] && sc[i] > sc[j]).count(),
                            _ => (0..j).filter(|&i| sc[i] * 100 > sc[j] * (100 + g as u64)).count(),
                        })
                        .collect();
                    let best = (0..cs.len()).filter(|&j| wins[j]).map(|j| cost[j]).min().unwrap();
                    let r = &mut qagg[gi][dg];
                    r[0] += 1.0;
                    r[1] += (best == 0) as u8 as f64;
                    r[2] += (best <= 1) as u8 as f64;
                    r[3] += cost.iter().filter(|&&c| c == 0).count() as f64;
                    r[4] += cost.iter().filter(|&&c| c <= 1).count() as f64;
                }
                {
                    let r = &mut fagg2[forcing[0] as usize][dg];
                    r[0] += 1.0;
                    r[1] += wins[0] as u8 as f64;
                    let other = (1..cs.len()).find(|&j| forcing[j] != forcing[0]);
                    if !wins[0] {
                        if let Some(j) = other {
                            r[2] += wins[j] as u8 as f64;
                        }
                    }
                    // the best move of the other class exists / wins
                    if let Some(j) = other {
                        r[3] += 1.0;
                        r[4] += wins[j] as u8 as f64;
                    }
                }
                let mut seq = Seq::default();
                if !find_forcing(&q, 0, 4, &mut seq) {
                    let r = &mut vagg[dg];
                    r[0] += 1.0;
                    r[1] += forcing[0] as u8 as f64;
                    let quiet: Vec<usize> = (0..cs.len()).filter(|&j| !forcing[j]).collect();
                    let forc: Vec<usize> = (0..cs.len()).filter(|&j| forcing[j]).collect();
                    let qf: Vec<usize> = quiet.iter().chain(forc.iter()).copied().collect();
                    let mut il = Vec::new();
                    for t in 0..cs.len() {
                        if t < quiet.len() {
                            il.push(quiet[t]);
                        }
                        if t < forc.len() {
                            il.push(forc[t]);
                        }
                    }
                    let rank: Vec<usize> = (0..cs.len()).collect();
                    for (oi, ord) in [&rank, &qf, &il].iter().enumerate() {
                        let fw = ord.iter().position(|&j| wins[j]).unwrap();
                        r[2 + 3 * oi] += (fw == 0) as u8 as f64;
                        r[3 + 3 * oi] += (fw <= 1) as u8 as f64;
                        r[4 + 3 * oi] += fw as f64;
                    }
                }
                let gap = (sc[0] - sc[1]) as f64 / sc[0].max(1) as f64;
                let b = if sc[0] == sc[1] { 0 } else if gap <= 0.10 { 1 } else if gap <= 0.30 { 2 } else { 3 };
                let r = &mut bagg[b][dg];
                r[0] += 1.0;
                r[1] += wins[0] as u8 as f64;
                r[2] += (0..cs.len()).any(|j| sc[j] == sc[0] && wins[j]) as u8 as f64;
            }
            println!("{k} {s} | d {} | solved_nodes {} {:.1}", e.d, cx.nodes, t0.elapsed().as_secs_f64());
            continue;
        }
        let nw = cx.winning(&p).len();
        let nm = cands(&p).len();
        let mut tree = [0u64; 8];
        let mut dag = [0usize; 8];
        let mut maps: Vec<HashMap<Key, u64>> = Vec::new();
        for (i, pol) in POLS.iter().enumerate() {
            let mut t = HashMap::new();
            tree[i] = cx.tpol(&p, *pol, &mut t);
            let mut seen = HashSet::new();
            let mut md = 0;
            cx.dag(&p, *pol, &t, &mut seen, 0, &mut md);
            dag[i] = seen.len();
            if *pol == 3 {
                assert_eq!(tree[0], e.tmin, "min policy must reproduce the DP");
            }
            maps.push(t);
        }
        // every winning X position of this solve (not an immediate win)
        let keys: Vec<Key> = cx.memo.iter().filter(|(_, v)| v.win && v.d >= 2).map(|(k, _)| *k).collect();
        // DAG sizes for a random sample of at most 30 positions per win depth
        let mut byd: Vec<Vec<(u64, Key)>> = vec![Vec::new(); 40];
        for key in &keys {
            let q = Pos::from_stones(key.0, key.1);
            if q.side() != 0 || Ctx::x_leaf(&q) {
                continue;
            }
            let h = (key.0 ^ key.1.rotate_left(17)).wrapping_mul(0xD6E8_FEB8_6659_FD93);
            byd[cx.memo[key].d as usize].push((h, *key));
        }
        for (d, v) in byd.iter_mut().enumerate() {
            v.sort();
            for &(_, key) in v.iter().take(30) {
                let q = Pos::from_stones(key.0, key.1);
                let mut sz = [0f64; 5];
                for (j, pol) in [3u8, 0, 4, 5, 6].iter().enumerate() {
                    let mut seen = HashSet::new();
                    let mut md = 0;
                    cx.dag(&q, *pol, &maps[0], &mut seen, 0, &mut md);
                    sz[j] = seen.len() as f64;
                }
                let r = &mut dagg[d];
                r[0] += 1.0;
                for j in 1..5 {
                    r[j] += (sz[j] / sz[0]).ln();
                }
            }
        }
        for key in keys {
            let q = Pos::from_stones(key.0, key.1);
            if q.side() != 0 || Ctx::x_leaf(&q) {
                continue;
            }
            let m = cx.memo[&key];
            let cs = cands(&q);
            let wins: Vec<bool> = cs.iter().map(|&c| cx.win(&q.play(c))).collect();
            let rank = wins.iter().position(|&w| w).unwrap();
            for (agg2, on) in [(&mut ragg, true), (&mut fagg, cs.len() > 1)] {
                if !on {
                    continue;
                }
                let rr = &mut agg2[m.d as usize];
                rr[0] += 1.0;
                rr[1] += (rank == 0) as u8 as f64;
                rr[2] += (rank <= 1) as u8 as f64;
                rr[3] += (rank <= 3) as u8 as f64;
                rr[4] += rank as f64;
                rr[5] += wins.iter().filter(|&&w| w).count() as f64 / cs.len() as f64;
            }
            let row = &mut agg[m.d as usize];
            row[0] += 1.0;
            for pi in [1usize, 2, 3, 5, 6, 7] {
                let tv = cx.tpol(&q, POLS[pi], &mut maps[pi]);
                row[pi] += (tv as f64 / m.tmin as f64).ln();
            }
        }
        // idea 47: which allocation of free and rule-bound X moves still proves the root?
        for (mi, &(mode, t, _)) in LMODES.iter().enumerate() {
            for dmax in 0..4u32 {
                let mut lm = HashMap::new();
                let r = cx.lds(&p, dmax, p.moves, mode, t, &mut lm);
                let a = &mut lagg[mi][dmax as usize];
                a[0] += 1.0;
                if let Some(v) = r {
                    a[1] += 1.0;
                    a[2] += (v as f64 / e.tmin as f64).ln();
                    if v < e.tmin {
                        println!("# check failed: LDS proof {v} smaller than the smallest proof {} at {s}", e.tmin);
                    }
                }
            }
        }
        // search cost of a plain depth-first search under four X orders
        let mut sn = [0u64; 4];
        for o in 0..4u8 {
            let mut tt = HashMap::new();
            let v = dfs(&p, o, &mut tt, &mut sn[o as usize]);
            assert!(v);
        }
        if e.d as usize >= 2 {
            let r = &mut sagg[e.d as usize];
            r[0] += 1.0;
            for o in 1..4 {
                r[o] += (sn[o] as f64 / sn[0] as f64).ln();
            }
        }
        let ts: Vec<String> = tree.iter().map(|v| v.to_string()).collect();
        let ds: Vec<String> = dag.iter().map(|v| v.to_string()).collect();
        println!("{k} {s} | {nw}/{nm} | {} | {} | {} | {} {:.1} | search {} {} {} {}", e.d, ts.join(" "), ds.join(" "), cx.nodes, t0.elapsed().as_secs_f64(), sn[0], sn[1], sn[2], sn[3]);
    }
    println!("# per win depth d: winning X positions, geometric mean of policy tree / min tree");
    println!("# d count order vcf rand narrow fast zlaw");
    for (d, r) in agg.iter().enumerate() {
        if r[0] > 0.0 {
            let v: Vec<String> = [1usize, 2, 3, 5, 6, 7].iter().map(|&i| format!("{:.2}", (r[i] / r[0]).exp())).collect();
            println!("#D {d} {} {}", r[0], v.join(" "));
        }
    }
    println!("# DAG (distinct positions) per win depth, sampled, geometric mean vs the min-tree strategy: n order vcf narrow fast");
    for (d, r) in dagg.iter().enumerate() {
        if r[0] > 0.0 {
            println!("#G {d} {} {:.2} {:.2} {:.2} {:.2}", r[0], (r[1] / r[0]).exp(), (r[2] / r[0]).exp(), (r[3] / r[0]).exp(), (r[4] / r[0]).exp());
        }
    }
    println!("# move ordering per win depth: positions, first winning move at rank 0, <= 1, <= 3, mean rank, share of winning moves");
    for (d, r) in ragg.iter().enumerate() {
        if r[0] > 0.0 {
            println!("#P {d} {} {:.3} {:.3} {:.3} {:.2} {:.3}", r[0], r[1] / r[0], r[2] / r[0], r[3] / r[0], r[4] / r[0], r[5] / r[0]);
        }
    }
    println!("# the same without forced blocks (at least two candidate moves)");
    for (d, r) in fagg.iter().enumerate() {
        if r[0] > 0.0 {
            println!("#F {d} {} {:.3} {:.3} {:.3} {:.2} {:.3}", r[0], r[1] / r[0], r[2] / r[0], r[3] / r[0], r[4] / r[0], r[5] / r[0]);
        }
    }
    println!("# LDS proofs from the root: allocation, D, roots, share with a proof, geometric mean size / smallest proof");
    for (mi, m) in LMODES.iter().enumerate() {
        for d in 0..4 {
            let a = lagg[mi][d];
            if a[0] > 0.0 {
                let g = if a[1] > 0.0 { (a[2] / a[1]).exp() } else { f64::NAN };
                println!("#L {} D={d} {} {:.3} {:.2}", m.2.replace(' ', "_"), a[0], a[1] / a[0], g);
            }
        }
    }
    if gap_only {
        println!("# score-gap discrepancy cost: scheme (rank or P %), d group, positions, winner at cost 0, at cost <= 1, mean moves at cost 0, at cost <= 1");
        for (gi, &g) in GAPS.iter().enumerate() {
            for dg in 0..2 {
                let r = qagg[gi][dg];
                if r[0] > 0.0 {
                    let name = match g {
                        u32::MAX => "rank".to_string(),
                        1000 => "class".to_string(),
                        1001 => "classP0".to_string(),
                        _ => format!("P{g}"),
                    };
                    println!("#Q {name} {} {} {:.3} {:.3} {:.2} {:.2}", ["d2-3", "d4+"][dg], r[0], r[1] / r[0], r[2] / r[0], r[3] / r[0], r[4] / r[0]);
                }
            }
        }
        println!("# top move forcing or quiet: class, d group, positions, first wins, share of all where the first loses and the best of the other class wins");
        for (fi, name) in ["quiet", "forcing"].iter().enumerate() {
            for dg in 0..2 {
                let r = fagg2[fi][dg];
                if r[0] > 0.0 {
                    println!("#C {name} {} {} {:.3} {:.3} other-class-exists {:.3} other-best-wins {:.3}", ["d2-3", "d4+"][dg], r[0], r[1] / r[0], r[2] / r[0], r[3] / r[0], r[4] / r[3].max(1.0));
                }
            }
        }
        println!("# no forced win within 4 threats: d group, positions, top forcing; per order (rank, quiet-first, interleaved): first wins, winner in first 2, mean rank of the first winner");
        for dg in 0..2 {
            let r = vagg[dg];
            if r[0] > 0.0 {
                println!("#V {} {} {:.3} | rank {:.3} {:.3} {:.2} | quiet-first {:.3} {:.3} {:.2} | interleaved {:.3} {:.3} {:.2}", ["d2-3", "d4+"][dg], r[0], r[1] / r[0], r[2] / r[0], r[3] / r[0], r[4] / r[0], r[5] / r[0], r[6] / r[0], r[7] / r[0], r[8] / r[0], r[9] / r[0], r[10] / r[0]);
            }
        }
        println!("# top-two score gap: bucket, d group, positions, first move wins, a move tied with the first wins");
        for (b, name) in ["tie", "le10", "le30", "gt30"].iter().enumerate() {
            for dg in 0..2 {
                let r = bagg[b][dg];
                if r[0] > 0.0 {
                    println!("#B {name} {} {} {:.3} {:.3}", ["d2-3", "d4+"][dg], r[0], r[1] / r[0], r[2] / r[0]);
                }
            }
        }
    }
    println!("# search nodes per root win depth, geometric mean vs move-score order: roots narrow W50 W200");
    for (d, r) in sagg.iter().enumerate() {
        if r[0] > 0.0 {
            println!("#S {d} {} {:.2} {:.2} {:.2}", r[0], (r[1] / r[0]).exp(), (r[2] / r[0]).exp(), (r[3] / r[0]).exp());
        }
    }
}
