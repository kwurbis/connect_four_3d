//! Idea 28, step 4b: the O-win rules in the main solver. Random positions
//! per stone count, both attackers, all other rules on; nodes and time for
//! three variants, values compared:
//! * none;
//! * column pairs (`Config::pairs_o`);
//! * column pairs and the Allis cover with an Aftereven of O
//!   (`Config::allis_o_max`, at nodes with fewer stones than `allis_max`).
//!
//! A fresh table (Tempo keys) per position and run.
//!
//! Run: bench_main <stone counts, e.g. 24,28,32> <positions per count> [table MB] [seed] [allis_max]

use c43d::ntt::{KeyMode, NormTT};
use c43d::positions::random_position;
use c43d::rng::Rng;
use c43d::solver::{Config, Solver};
use std::time::Instant;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let ks: Vec<u32> = a[1].split(',').map(|x| x.parse().unwrap()).collect();
    let n: usize = a[2].parse().unwrap();
    let mb: usize = a.get(3).and_then(|x| x.parse().ok()).unwrap_or(64);
    let seed: u64 = a.get(4).and_then(|x| x.parse().ok()).unwrap_or(1);
    let amax: u32 = a.get(5).and_then(|x| x.parse().ok()).unwrap_or(64);
    println!("| stones | attacker | positions | attacker wins | nodes: none | column pairs | + allis-O | time: none | column pairs | + allis-O |");
    println!("|---|---|---|---|---|---|---|---|---|---|");
    for &k in &ks {
        let mut rng = Rng::new(seed * 1000 + k as u64);
        let ps: Vec<_> = (0..n).map(|_| random_position(&mut rng, k)).collect();
        for attacker in 0..2 {
            let cfg = Config { attacker, pairing: true, oddthreat: true, oddthreat2: true, xae: true, aftereven: true, twothreats: true, ..Default::default() };
            let variants = [cfg, Config { pairs_o: true, ..cfg }, Config { pairs_o: true, allis_o_max: amax, ..cfg }];
            let mut res: [(u64, f64, Vec<bool>); 3] = Default::default();
            for (j, c) in variants.iter().enumerate() {
                let t = Instant::now();
                for p in &ps {
                    let tt = NormTT::new(mb << 20, KeyMode::Tempo);
                    let mut s = Solver::new(&tt, *c);
                    res[j].2.push(s.solve(p).unwrap());
                    res[j].0 += s.stats.nodes;
                }
                res[j].1 = t.elapsed().as_secs_f64();
            }
            assert!(res[0].2 == res[1].2 && res[0].2 == res[2].2, "values differ");
            let wins = res[0].2.iter().filter(|&&v| v).count();
            println!(
                "| {k} | {} | {n} | {wins} | {:.3e} | {:.3e} | {:.3e} | {:.1} s | {:.1} s | {:.1} s |",
                ["X", "O"][attacker], res[0].0 as f64, res[1].0 as f64, res[2].0 as f64, res[0].1, res[1].1, res[2].1
            );
        }
    }
}
