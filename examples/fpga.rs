//! Idea 42: cycle-count model of an FPGA search engine.
//!
//! The "dumb" search of idea 38 (immediate win, forced block, never below an
//! opponent threat, fixed column order, no rules), written the way a circuit
//! would run it: a state machine with an explicit stack that does one step
//! per clock cycle. A step is either
//!   ENTER  - evaluate a node (wins, threats, legal moves: pure bit logic,
//!            one cycle) and descend into its first child, or detect that it
//!            is terminal, or
//!   RETURN - hand a result to the parent, which either cuts off or descends
//!            into its next child.
//! Optional small per-engine transposition table (on-chip block RAM) or a
//! large shared one (the "huge memory": HBM), probed in ENTER, written on
//! RETURN. Results are checked against the real solver.
//!
//! Usage: fpga START GAMES SEED LIMIT MIN_SMART TTBITS,TTBITS,... STONES...
//! (TTBITS 0 = no table; e.g. 0,10,13,22)
use c43d::board::{geo, Pos};
use c43d::ntt::{KeyMode, NormTT};
use c43d::rng::Rng;
use c43d::solver::{solve_parallel, Config};

fn playable(occ: u64) -> u64 {
    !occ & ((occ << 16) | 0xFFFF)
}

fn threats(own: u64, opp: u64) -> u64 {
    let mut t = 0;
    for &l in &geo().lines {
        if l & opp == 0 && (l & own).count_ones() == 3 {
            t |= l & !own;
        }
    }
    t
}

const ORDER: [usize; 16] = [5, 6, 9, 10, 1, 2, 4, 7, 8, 11, 13, 14, 0, 3, 12, 15];

#[derive(Clone, Copy)]
struct Frame {
    st: [u64; 2],
    moves: u64,
    idx: u8,
    want: bool,
}

#[derive(Default, Clone, Copy)]
struct Count {
    enter_terminal: u64,
    enter_internal: u64,
    tt_hits: u64,
    returns: u64,
    max_depth: usize,
}

struct Engine {
    /// approximate set of positions known NOT to be X wins (Bloom filter,
    /// 3 hashes). A false positive only makes X miss a win, it can never
    /// create a false win proof.
    bloom: Vec<u64>,
    bloom_fill: u64,
    bloom_fp_checks: u64,
    tt: Vec<(u64, u64, u8)>,
    shift: u32,
    c: Count,
    limit: u64,
}

enum Eval {
    Done(bool),
    Open(Frame),
}

impl Engine {
    fn new(ttbits: u32, bloombits: u32, limit: u64) -> Self {
        let n = if ttbits == 0 { 0 } else { 1usize << ttbits };
        let b = if bloombits == 0 { 0 } else { 1usize << (bloombits - 6) };
        Engine {
            bloom: vec![0; b],
            bloom_fill: 0,
            bloom_fp_checks: 0,
            tt: vec![(0, 0, 2); n],
            shift: 64 - ttbits.max(1),
            c: Count::default(),
            limit,
        }
    }
    fn bloom_idx(&self, st: [u64; 2]) -> [usize; 3] {
        let m = (self.bloom.len() * 64) as u64;
        let h1 = (st[0] ^ 0x5851_F42D_4C95_7F2D).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ st[1].wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let h1 = (h1 ^ (h1 >> 31)).wrapping_mul(0x94D0_49BB_1331_11EB);
        let h2 = (h1 ^ (h1 >> 29)).wrapping_mul(0xD6E8_FEB8_6659_FD93) | 1;
        [(h1 % m) as usize, (h1.wrapping_add(h2) % m) as usize, (h1.wrapping_add(h2.wrapping_mul(2)) % m) as usize]
    }
    fn bloom_has(&self, st: [u64; 2]) -> bool {
        self.bloom_idx(st).iter().all(|&i| self.bloom[i >> 6] >> (i & 63) & 1 == 1)
    }
    fn bloom_add(&mut self, st: [u64; 2]) {
        // a full filter answers "yes" to everything: clear it at ~10 bits/entry
        if self.bloom_fill * 10 > (self.bloom.len() * 64) as u64 {
            self.bloom.iter_mut().for_each(|w| *w = 0);
            self.bloom_fill = 0;
        }
        for i in self.bloom_idx(st) {
            self.bloom[i >> 6] |= 1 << (i & 63);
        }
        self.bloom_fill += 1;
    }
    fn slot(&self, st: [u64; 2]) -> usize {
        let h = st[0].wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ st[1].wrapping_mul(0xC2B2_AE3D_27D4_EB4F).rotate_left(29);
        (h.wrapping_mul(0xD6E8_FEB8_6659_FD93) >> self.shift) as usize
    }
    /// One ENTER step: the combinational evaluation of a node.
    fn eval(&mut self, st: [u64; 2]) -> Eval {
        let occ = st[0] | st[1];
        let me = (occ.count_ones() & 1) as usize;
        let pl = playable(occ);
        let done = |c: &mut Count, v| {
            c.enter_terminal += 1;
            Eval::Done(v)
        };
        if pl == 0 {
            return done(&mut self.c, false);
        }
        if threats(st[me], st[me ^ 1]) & pl != 0 {
            return done(&mut self.c, me == 0);
        }
        let to = threats(st[me ^ 1], st[me]) & !occ;
        let top = to & pl;
        if top.count_ones() >= 2 {
            return done(&mut self.c, me == 1);
        }
        if !self.tt.is_empty() {
            let e = self.tt[self.slot(st)];
            if e.2 < 2 && e.0 == st[0] && e.1 == st[1] {
                self.c.tt_hits += 1;
                return done(&mut self.c, e.2 == 1);
            }
        }
        if !self.bloom.is_empty() && self.bloom_has(st) {
            self.c.tt_hits += 1;
            self.bloom_fp_checks += 1;
            return done(&mut self.c, false);
        }
        let mut moves = if top != 0 { top } else { pl };
        moves &= !(to >> 16);
        let want = me == 0;
        if moves == 0 {
            return done(&mut self.c, !want);
        }
        self.c.enter_internal += 1;
        Eval::Open(Frame { st, moves, idx: 0, want })
    }
    fn store(&mut self, st: [u64; 2], v: bool) {
        if !v && !self.bloom.is_empty() {
            self.bloom_add(st);
            return;
        }
        if !self.tt.is_empty() {
            let s = self.slot(st);
            self.tt[s] = (st[0], st[1], v as u8);
        }
    }
    /// Next child of the frame in column order, if any.
    fn next_child(f: &mut Frame) -> Option<[u64; 2]> {
        let me = ((f.st[0] | f.st[1]).count_ones() & 1) as usize;
        while (f.idx as usize) < 16 {
            let c = ORDER[f.idx as usize];
            f.idx += 1;
            let col = f.moves & (0x0001_0001_0001_0001u64 << c);
            if col != 0 {
                let mut ns = f.st;
                ns[me] |= col;
                return Some(ns);
            }
        }
        None
    }
    /// Run the state machine to completion. None if over the limit.
    fn run(&mut self, root: [u64; 2]) -> Option<bool> {
        let mut stack: Vec<Frame> = Vec::with_capacity(64);
        let mut res;
        let mut cur = root;
        loop {
            // ENTER
            if self.c.enter_internal + self.c.enter_terminal > self.limit {
                return None;
            }
            match self.eval(cur) {
                Eval::Done(v) => res = v,
                Eval::Open(mut f) => {
                    cur = Self::next_child(&mut f).unwrap();
                    stack.push(f);
                    self.c.max_depth = self.c.max_depth.max(stack.len());
                    continue;
                }
            }
            // RETURN chain
            loop {
                self.c.returns += 1;
                let Some(f) = stack.last_mut() else { return Some(res) };
                if res == f.want {
                    let st = f.st;
                    stack.pop();
                    self.store(st, res);
                    continue;
                }
                match Self::next_child(f) {
                    Some(ns) => {
                        cur = ns;
                        break;
                    }
                    None => {
                        res = !f.want;
                        let st = f.st;
                        stack.pop();
                        self.store(st, res);
                    }
                }
            }
        }
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let start = a[1].clone();
    let games: usize = a[2].parse().unwrap();
    let seed: u64 = a[3].parse().unwrap();
    let limit: u64 = a[4].parse().unwrap();
    let min_smart: u64 = a[5].parse().unwrap();
    // "13" = exact table of 2^13 entries; "12b19" = exact 2^12 for X wins
    // plus a Bloom filter of 2^19 bits for non-wins
    let ttb: Vec<(u32, u32)> = a[6]
        .split(',')
        .map(|s| match s.split_once('b') {
            Some((t, b)) => (t.parse().unwrap(), b.parse().unwrap()),
            None => (s.parse().unwrap(), 0),
        })
        .collect();
    let stones: Vec<u32> = a[7..].iter().map(|s| s.parse().unwrap()).collect();
    let cfg = Config {
        attacker: 0,
        pairing: true,
        oddthreat: true,
        oddthreat2: true,
        xae: true,
        aftereven: true,
        twothreats: true,
        vcf_or: 4,
        vcf_sib: true,
        prefetch: true,
        ..Default::default()
    };
    println!("stones tt-bits positions over  real-nodes  engine-nodes  ratio(sum)  ratio(geo)  steps/node  steps/node(leaf-fused)  tt-hit%  max-stack");
    for &n in &stones {
        // same positions for every table size
        let mut rng = Rng::new(seed);
        let mut pos = Vec::new();
        let mut tries = 0;
        while pos.len() < games && tries < games * 50 {
            tries += 1;
            let mut p = Pos::from_moves(&start).unwrap();
            let mut ok = true;
            while p.moves < n {
                let pl = p.playable();
                let me = p.side();
                if p.threats[me] & pl != 0 {
                    ok = false;
                    break;
                }
                let top = p.threats[me ^ 1] & pl;
                let mut cand = if top != 0 { top } else { pl & !(p.threats[me ^ 1] >> 16) };
                if cand == 0 {
                    ok = false;
                    break;
                }
                let r = (rng.next() % cand.count_ones() as u64) as usize;
                for _ in 0..r {
                    cand &= cand - 1;
                }
                p = p.play(cand.trailing_zeros() as usize);
            }
            if !ok || p.side() != 0 || (p.threats[0] | p.threats[1]) & p.playable() != 0 {
                continue;
            }
            let tt = NormTT::new(64 << 20, KeyMode::Tempo);
            let (r, st) = solve_parallel(&tt, cfg, &p, 1, 64, None);
            if st.nodes < min_smart {
                continue;
            }
            pos.push((p.stones, r.unwrap(), st.nodes));
        }
        for &(tb, bb) in &ttb {
            let (mut k, mut over, mut missed) = (0, 0, 0);
            let (mut sr, mut se, mut lr) = (0u64, 0u64, 0f64);
            let mut tot = Count::default();
            for &(stn, val, rn) in &pos {
                let mut e = Engine::new(tb, bb, limit);
                match e.run(stn) {
                    None => over += 1,
                    Some(v) => {
                        if bb == 0 {
                            assert_eq!(v, val, "engine and real solver disagree");
                        } else {
                            // soundness: never a win the real solver does not confirm
                            assert!(!v || val, "Bloom engine claims a false win");
                            if v != val {
                                missed += 1;
                            }
                        }
                        let en = e.c.enter_internal + e.c.enter_terminal;
                        k += 1;
                        sr += rn;
                        se += en;
                        lr += (en as f64 / rn as f64).ln();
                        tot.enter_internal += e.c.enter_internal;
                        tot.enter_terminal += e.c.enter_terminal;
                        tot.returns += e.c.returns;
                        tot.tt_hits += e.c.tt_hits;
                        tot.max_depth = tot.max_depth.max(e.c.max_depth);
                    }
                }
            }
            let nodes = (tot.enter_internal + tot.enter_terminal).max(1) as f64;
            let steps = nodes + tot.returns as f64;
            let fused = steps - tot.enter_terminal as f64;
            let tl = if bb == 0 { format!("{tb}") } else { format!("{tb}b{bb}") };
            println!(
                "{n:6} {tl:>7} {k:9} {over:4} {sr:11} {se:13} {:11.1} {:11.1} {:11.2} {:22.2} {:8.1} {:10}",
                se as f64 / sr.max(1) as f64,
                (lr / k.max(1) as f64).exp(),
                steps / nodes,
                fused / nodes,
                100.0 * tot.tt_hits as f64 / nodes,
                tot.max_depth
            );
            if bb != 0 {
                println!("{:>14} wins missed because of filter false positives: {missed}", "");
            }
        }
    }
}
