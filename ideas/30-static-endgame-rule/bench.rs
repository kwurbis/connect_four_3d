//! Idea 30: the static endgame rule in the main solver. Random positions
//! per stone count, both attackers, all other rules on (column pairs
//! included); nodes, time, calls, hits and static nodes for several
//! variants "min:budget:strict" (min 0 = off). A fresh table (Tempo keys)
//! per position and run; values compared.
//!
//! Run: bench <stone counts> <positions per count> <variants, e.g. 0:0:1,44:2000:0> [table MB] [seed]

use c43d::ntt::{KeyMode, NormTT};
use c43d::positions::random_position;
use c43d::rng::Rng;
use c43d::solver::{Config, Solver};
use std::time::Instant;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let ks: Vec<u32> = a[1].split(',').map(|x| x.parse().unwrap()).collect();
    let n: usize = a[2].parse().unwrap();
    let vs: Vec<(u32, u64, bool)> = a[3]
        .split(',')
        .map(|v| {
            let f: Vec<&str> = v.split(':').collect();
            (f[0].parse().unwrap(), f[1].parse().unwrap(), f[2] == "1")
        })
        .collect();
    let mb: usize = a.get(4).and_then(|x| x.parse().ok()).unwrap_or(64);
    let seed: u64 = a.get(5).and_then(|x| x.parse().ok()).unwrap_or(1);
    println!("| stones | attacker | min:budget:strict | nodes | time | calls | hits | static nodes | factor nodes | factor time |");
    println!("|---|---|---|---|---|---|---|---|---|---|");
    for &k in &ks {
        let mut rng = Rng::new(seed * 1000 + k as u64);
        let ps: Vec<_> = (0..n).map(|_| random_position(&mut rng, k)).collect();
        for attacker in 0..2 {
            let cfg = Config { attacker, pairing: true, oddthreat: true, oddthreat2: true, xae: true, aftereven: true, twothreats: true, pairs_o: true, ..Default::default() };
            let mut base: Option<(u64, f64, Vec<bool>)> = None;
            for &(min, budget, strict) in &vs {
                let start = Instant::now();
                let (mut nodes, mut calls, mut hits, mut sn, mut vals) = (0u64, 0u64, 0u64, 0u64, Vec::new());
                for p in &ps {
                    let tt = NormTT::new(mb << 20, KeyMode::Tempo);
                    let mut s = Solver::new(&tt, Config { static_min: min, static_budget: budget, static_strict: strict, ..cfg });
                    vals.push(s.solve(p).unwrap());
                    nodes += s.stats.nodes;
                    calls += s.stats.static_calls;
                    hits += s.stats.static_hits;
                    sn += s.stats.static_nodes;
                }
                let time = start.elapsed().as_secs_f64();
                let b = base.get_or_insert((nodes, time, vals.clone()));
                assert_eq!(b.2, vals, "values differ");
                println!(
                    "| {k} | {} | {min}:{budget}:{} | {:.3e} | {:.1} s | {calls} | {hits} | {:.2e} | {:.2}x | {:.2}x |",
                    ["X", "O"][attacker], strict as u8, nodes as f64, time, sn as f64, b.0 as f64 / nodes as f64, b.1 / time
                );
            }
        }
    }
}
