//! Idea 28, step 4b: the column-pair rule for O (`Config::pairs_o`) in the
//! main solver. Random positions per stone count, both attackers, all other
//! rules on; nodes and time without and with the rule, values compared.
//!
//! A fresh table (Tempo keys) per position and run.
//!
//! Run: bench_main <stone counts, e.g. 24,28,32> <positions per count> [table MB] [seed]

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
    println!("| stones | attacker | positions | attacker wins | nodes without | nodes with | factor | time without | time with | rule hits |");
    println!("|---|---|---|---|---|---|---|---|---|---|");
    for &k in &ks {
        let mut rng = Rng::new(seed * 1000 + k as u64);
        let ps: Vec<_> = (0..n).map(|_| random_position(&mut rng, k)).collect();
        for attacker in 0..2 {
            let cfg = Config { attacker, pairing: true, oddthreat: true, oddthreat2: true, xae: true, aftereven: true, twothreats: true, ..Default::default() };
            let mut res: [(u64, f64, u64, Vec<bool>); 2] = Default::default();
            for (j, pairs_o) in [false, true].into_iter().enumerate() {
                let t = Instant::now();
                for p in &ps {
                    let tt = NormTT::new(mb << 20, KeyMode::Tempo);
                    let mut s = Solver::new(&tt, Config { pairs_o, ..cfg });
                    let v = s.solve(p).unwrap();
                    res[j].0 += s.stats.nodes;
                    res[j].2 += s.stats.pairs_o_hits;
                    res[j].3.push(v);
                }
                res[j].1 = t.elapsed().as_secs_f64();
            }
            assert_eq!(res[0].3, res[1].3, "values differ");
            let wins = res[0].3.iter().filter(|&&v| v).count();
            println!(
                "| {k} | {} | {n} | {wins} | {:.3e} | {:.3e} | {:.2}x | {:.1} s | {:.1} s | {} |",
                ["X", "O"][attacker], res[0].0 as f64, res[1].0 as f64, res[0].0 as f64 / res[1].0.max(1) as f64, res[0].1, res[1].1, res[1].2
            );
        }
    }
}
