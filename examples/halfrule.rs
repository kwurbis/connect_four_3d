//! Idea 44: two-part X strategy. Every second X move is fixed by a rule,
//! the others are chosen by the search. Restricting X is sound for X-win
//! proofs (a winning restricted strategy is a winning strategy) but may lose
//! proofs. Measured: how many X wins survive, how many nodes it saves, and
//! the spread of the node count over random column orders (seeds).
//!
//! Search: plain alpha-beta of idea 38 (immediate win, forced block, never
//! below an opponent threat) with an exact table of 2^20 entries; the table
//! key includes whether the next X move is a rule move.
//!
//! Rules (forced blocks always come first):
//!   follow : play directly on top of O's last stone if allowed, else greedy
//!   greedy : maximise sum over lines through the cell of 4^own (lines free of
//!            O) + 2*4^opp (lines free of X)
//!
//! Usage: halfrule START GAMES GAMESEED SEEDS LIMIT STONES...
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

const CENTER: [usize; 16] = [5, 6, 9, 10, 1, 2, 4, 7, 8, 11, 13, 14, 0, 3, 12, 15];

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Full,
    Follow(u8), // rule on X moves with this parity (0 = first X move)
    Greedy(u8),
}

struct S {
    tt: Vec<(u64, u64, u16)>,
    order: [usize; 16],
    mode: Mode,
    nodes: u64,
    limit: u64,
    cell_lines: Vec<Vec<u64>>,
}

impl S {
    fn greedy(&self, st: [u64; 2], moves: u64) -> u64 {
        let mut best = (-1i64, 0u64);
        for &c in &CENTER {
            let col = moves & (0x0001_0001_0001_0001u64 << c);
            if col == 0 {
                continue;
            }
            let cell = col.trailing_zeros() as usize;
            let mut sc = 0i64;
            for &l in &self.cell_lines[cell] {
                if l & st[1] == 0 {
                    sc += 4i64.pow((l & st[0]).count_ones());
                }
                if l & st[0] == 0 {
                    sc += 2 * 4i64.pow((l & st[1]).count_ones());
                }
            }
            if sc > best.0 {
                best = (sc, col);
            }
        }
        best.1
    }

    /// Does X win? `xply`: number of X moves made since the root.
    fn search(&mut self, st: [u64; 2], xply: u32, last_o: u64) -> bool {
        self.nodes += 1;
        if self.nodes > self.limit {
            return false;
        }
        let occ = st[0] | st[1];
        let me = (occ.count_ones() & 1) as usize;
        let pl = playable(occ);
        if pl == 0 {
            return false;
        }
        if threats(st[me], st[me ^ 1]) & pl != 0 {
            return me == 0;
        }
        let to = threats(st[me ^ 1], st[me]) & !occ;
        let top = to & pl;
        if top.count_ones() >= 2 {
            return me == 1;
        }
        let rule_ply = me == 0
            && match self.mode {
                Mode::Full => false,
                Mode::Follow(p) | Mode::Greedy(p) => xply % 2 == p as u32,
            };
        let slot = {
            let h = st[0].wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ st[1].wrapping_mul(0xC2B2_AE3D_27D4_EB4F).rotate_left(29) ^ (rule_ply as u64) << 7 ^ (last_o.trailing_zeros() as u64).wrapping_mul(0x2545_F491_4F6C_DD1D) * (rule_ply as u64);
            (h.wrapping_mul(0xD6E8_FEB8_6659_FD93) >> 44) as usize
        };
        // the follow rule depends on O's last stone: key it in, so that each
        // mode is an exact, path-independent restricted game
        let lo = if rule_ply && matches!(self.mode, Mode::Follow(_)) { last_o.trailing_zeros().min(63) as u16 + 1 } else { 0 };
        let tag = (rule_ply as u16) << 1 | lo << 2;
        let e = self.tt[slot];
        if e.2 != u16::MAX && e.0 == st[0] && e.1 == st[1] && e.2 & !1 == tag {
            return e.2 & 1 == 1;
        }
        let mut moves = if top != 0 { top } else { pl };
        moves &= !(to >> 16);
        let want = me == 0;
        let mut res = !want;
        if moves != 0 {
            if rule_ply && top == 0 {
                let up = last_o << 16;
                moves = if up & moves != 0 && matches!(self.mode, Mode::Follow(_)) { up } else { self.greedy(st, moves) };
            }
            let order = self.order;
            for &c in &order {
                let col = moves & (0x0001_0001_0001_0001u64 << c);
                if col == 0 {
                    continue;
                }
                let mut ns = st;
                ns[me] |= col;
                let r = if me == 0 { self.search(ns, xply + 1, last_o) } else { self.search(ns, xply, col) };
                if r == want {
                    res = want;
                    break;
                }
            }
        }
        if self.nodes <= self.limit {
            self.tt[slot] = (st[0], st[1], tag | res as u16);
        }
        res
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let start = a[1].clone();
    let games: usize = a[2].parse().unwrap();
    let gseed: u64 = a[3].parse().unwrap();
    let seeds: u64 = a[4].parse().unwrap();
    let limit: u64 = a[5].parse().unwrap();
    let stones: Vec<u32> = a[6..].iter().map(|s| s.parse().unwrap()).collect();
    let g = geo();
    let cell_lines: Vec<Vec<u64>> = (0..64).map(|c| g.lines.iter().copied().filter(|l| l >> c & 1 == 1).collect()).collect();
    let cfg = Config { attacker: 0, pairing: true, oddthreat: true, oddthreat2: true, xae: true, aftereven: true, twothreats: true, vcf_or: 4, vcf_sib: true, prefetch: true, ..Default::default() };
    let modes = [("full", Mode::Full), ("follow-odd", Mode::Follow(1)), ("follow-even", Mode::Follow(0)), ("greedy-odd", Mode::Greedy(1)), ("greedy-even", Mode::Greedy(0))];
    println!("stones mode         wins  kept  over  nodes(geo, vs full)  seed spread max/min (geo over positions)");
    let mut tt = vec![(0u64, 0u64, u16::MAX); 1 << 20];
    for &n in &stones {
        let mut rng = Rng::new(gseed);
        let mut pos = Vec::new();
        let mut tries = 0;
        while pos.len() < games && tries < games * 100 {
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
            let t = NormTT::new(64 << 20, KeyMode::Tempo);
            let (r, _) = solve_parallel(&t, cfg, &p, 1, 64, None);
            if r == Some(true) {
                pos.push(p.stones);
            }
        }
        // nodes[mode][pos][seed]
        let mut res: Vec<Vec<Vec<Option<u64>>>> = vec![vec![vec![]; pos.len()]; modes.len()];
        for (mi, &(_, m)) in modes.iter().enumerate() {
            for (pi, &st) in pos.iter().enumerate() {
                for sd in 0..seeds {
                    let mut order = CENTER;
                    if sd > 0 {
                        let mut r = Rng::new(sd * 7919 + 13);
                        for i in (1..16).rev() {
                            let j = (r.next() % (i as u64 + 1)) as usize;
                            order.swap(i, j);
                        }
                    }
                    tt.iter_mut().for_each(|e| e.2 = u16::MAX);
                    let mut s = S { tt: std::mem::take(&mut tt), order, mode: m, nodes: 0, limit, cell_lines: cell_lines.clone() };
                    let v = s.search(st, 0, 0);
                    let nd = s.nodes;
                    tt = s.tt;
                    res[mi][pi].push(if nd > limit { None } else if v { Some(nd) } else { Some(0) });
                }
            }
        }
        for (mi, &(name, _)) in modes.iter().enumerate() {
            let (mut kept, mut over) = (0, 0);
            let (mut lr, mut ls, mut lf, mut k) = (0f64, 0f64, 0f64, 0);
            // expected cost of "restricted first, full search if it fails",
            // relative to the full search, summed over all positions
            let (mut cost_try, mut cost_full) = (0f64, 0f64);
            for pi in 0..pos.len() {
                let r = &res[mi][pi];
                if r.iter().any(|x| x.is_none()) || res[0][pi].iter().any(|x| x.is_none()) {
                    over += 1;
                    continue;
                }
                let gmall = |v: &Vec<Option<u64>>| (v.iter().map(|x| (x.unwrap().max(1) as f64).ln()).sum::<f64>() / v.len() as f64).exp();
                let full_c = gmall(&res[0][pi]);
                cost_full += full_c;
                cost_try += if r.iter().all(|x| x.unwrap() > 0) { gmall(r) } else { full_c + gmall(r) };
                if r.iter().all(|x| x.unwrap() > 0) {
                    kept += 1;
                    let f = &res[0][pi];
                    if f.iter().all(|x| x.map_or(false, |v| v > 0)) {
                        let gm = |v: &Vec<Option<u64>>| v.iter().map(|x| (x.unwrap() as f64).ln()).sum::<f64>() / v.len() as f64;
                        lr += gm(r) - gm(f);
                        let mx = r.iter().map(|x| x.unwrap()).max().unwrap() as f64;
                        let mn = r.iter().map(|x| x.unwrap()).min().unwrap() as f64;
                        ls += (mx / mn).ln();
                        let fx = f.iter().map(|x| x.unwrap()).max().unwrap() as f64;
                        let fn_ = f.iter().map(|x| x.unwrap()).min().unwrap() as f64;
                        lf += (fx / fn_).ln();
                        k += 1;
                    }
                } else if r.iter().any(|x| x.unwrap() > 0) {
                    // proved under some orders only: impossible (value is order-independent)
                    println!("inconsistent result!");
                }
            }
            let kf = k.max(1) as f64;
            println!(
                "{n:6} {name:12} {:5} {kept:5} {over:5}  {:8.3}x            {:8.2} (full on same positions {:8.2})   try-first cost {:6.3}x",
                pos.len(),
                (lr / kf).exp(),
                (ls / kf).exp(),
                (lf / kf).exp(),
                cost_try / cost_full.max(1e-9)
            );
        }
    }
}
