//! Idea 38: how many more nodes does a "dumb" GPU-style solver need?
//!
//! A GPU thread can run a plain alpha-beta search with a fixed stack, no
//! table and no rules (immediate win, forced block and "not below an
//! opponent threat" are kept: they are cheap and local). This example
//! counts its nodes against the real solver (table + rules, settings of the
//! proof jobs' probes) on positions from random no-blunder games after
//! `START`, X to move, at the given stone counts.
//!
//! Usage: dumb START GAMES SEED LIMIT MIN_SMART STONES...
//! (MIN_SMART: keep only positions the real solver needs at least that many nodes for)
use c43d::board::{bit, geo, Pos};
use c43d::ntt::{KeyMode, NormTT};
use c43d::rng::Rng;
use c43d::solver::{solve_parallel, Config};
use std::time::Instant;

struct Dumb {
    nodes: u64,
    limit: u64,
}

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

impl Dumb {
    /// Does X win? Side to move from the stone count.
    fn search(&mut self, st: [u64; 2]) -> bool {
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
        let lose = me == 1;
        let mut moves = if top != 0 {
            if top.count_ones() >= 2 {
                return lose;
            }
            top
        } else {
            pl
        };
        moves &= !(to >> 16);
        // fixed static order: central columns first
        const ORDER: [usize; 16] = [5, 6, 9, 10, 1, 2, 4, 7, 8, 11, 13, 14, 0, 3, 12, 15];
        let want = me == 0;
        for &c in &ORDER {
            let col = moves & (0x0001_0001_0001_0001u64 << c);
            if col == 0 {
                continue;
            }
            let mut ns = st;
            ns[me] |= col;
            if self.search(ns) == want {
                return want;
            }
        }
        !want
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let start = args.get(1).cloned().unwrap_or("0fc3484b7".into());
    let games: usize = args.get(2).map_or(30, |s| s.parse().unwrap());
    let seed: u64 = args.get(3).map_or(1, |s| s.parse().unwrap());
    let limit: u64 = args.get(4).map_or(1 << 30, |s| s.parse().unwrap());
    let min_smart: u64 = args.get(5).map_or(0, |s| s.parse().unwrap());
    let stones: Vec<u32> = args[6..].iter().map(|s| s.parse().unwrap()).collect();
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
    let mut rng = Rng::new(seed);
    println!("stones positions  smart-nodes(geo-mean)  dumb-nodes(geo-mean)  ratio(geo-mean)  max-ratio  dumb-over-limit  smart-s  dumb-s  sum-ratio  dumb-nodes/s");
    for &n in &stones {
        let (mut ls, mut ld, mut k, mut over, mut maxr) = (0f64, 0f64, 0, 0, 0f64);
        let (mut ts, mut td) = (0f64, 0f64);
        let (mut ss, mut sd) = (0u64, 0u64);
        let mut tries = 0;
        while k < games && tries < games * 50 {
            tries += 1;
            // random no-blunder game to n stones, X to move, nothing immediate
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
            let t = Instant::now();
            let (r, st) = solve_parallel(&tt, cfg, &p, 1, 64, None);
            ts += t.elapsed().as_secs_f64();
            if st.nodes < min_smart {
                continue;
            }
            let mut d = Dumb { nodes: 0, limit };
            let t = Instant::now();
            let v = d.search(p.stones);
            td += t.elapsed().as_secs_f64();
            if d.nodes > limit {
                over += 1;
                continue;
            }
            assert_eq!(r, Some(v), "values differ");
            let sn = st.nodes.max(1) as f64;
            let dn = d.nodes as f64;
            ls += sn.ln();
            ld += dn.ln();
            maxr = maxr.max(dn / sn);
            ss += st.nodes;
            sd += d.nodes;
            k += 1;
        }
        let _ = bit(0);
        let kf = k.max(1) as f64;
        println!(
            "{n:6} {k:9} {:22.0} {:21.0} {:16.1} {:10.0} {:16} {:8.2} {:7.2} {:10.1} {:12.2e}",
            (ls / kf).exp(),
            (ld / kf).exp(),
            ((ld - ls) / kf).exp(),
            maxr,
            over,
            ts,
            td,
            sd as f64 / ss.max(1) as f64,
            sd as f64 / td.max(1e-9)
        );
    }
}
