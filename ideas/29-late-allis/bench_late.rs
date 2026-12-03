//! Idea 29: late Allis rules in the main solver. Random positions per stone
//! count, both attackers, all other rules on (column pairs included); nodes,
//! time, calls and hits for several thresholds `late_allis` (0 = off).
//! A fresh table (Tempo keys) per position and run; values compared.
//!
//! Run: bench_late <stone counts> <positions per count> <thresholds, e.g. 0,1000,10000> [table MB] [seed]

use c43d::ntt::{KeyMode, NormTT};
use c43d::positions::random_position;
use c43d::rng::Rng;
use c43d::solver::{Config, Solver};
use std::time::Instant;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let ks: Vec<u32> = a[1].split(',').map(|x| x.parse().unwrap()).collect();
    let n: usize = a[2].parse().unwrap();
    let ts: Vec<u64> = a[3].split(',').map(|x| x.parse().unwrap()).collect();
    let mb: usize = a.get(4).and_then(|x| x.parse().ok()).unwrap_or(64);
    let seed: u64 = a.get(5).and_then(|x| x.parse().ok()).unwrap_or(1);
    println!("| stones | attacker | threshold | nodes | time | calls | hits | factor nodes | factor time |");
    println!("|---|---|---|---|---|---|---|---|---|");
    for &k in &ks {
        let mut rng = Rng::new(seed * 1000 + k as u64);
        let ps: Vec<_> = (0..n).map(|_| random_position(&mut rng, k)).collect();
        for attacker in 0..2 {
            let cfg = Config { attacker, pairing: true, oddthreat: true, oddthreat2: true, xae: true, aftereven: true, twothreats: true, pairs_o: true, ..Default::default() };
            let mut base: Option<(u64, f64, Vec<bool>)> = None;
            for &t in &ts {
                let start = Instant::now();
                let (mut nodes, mut calls, mut hits, mut vals) = (0u64, 0u64, 0u64, Vec::new());
                for p in &ps {
                    let tt = NormTT::new(mb << 20, KeyMode::Tempo);
                    let mut s = Solver::new(&tt, Config { late_allis: t, ..cfg });
                    vals.push(s.solve(p).unwrap());
                    nodes += s.stats.nodes;
                    calls += s.stats.late_calls;
                    hits += s.stats.late_hits;
                }
                let time = start.elapsed().as_secs_f64();
                let b = base.get_or_insert((nodes, time, vals.clone()));
                assert_eq!(b.2, vals, "values differ");
                println!(
                    "| {k} | {} | {t} | {:.3e} | {:.1} s | {calls} | {hits} | {:.2}x | {:.2}x |",
                    ["X", "O"][attacker], nodes as f64, time, b.0 as f64 / nodes as f64, b.1 / time
                );
            }
        }
    }
}
