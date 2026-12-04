//! Differential soundness test of the full rule set used by the proof driver:
//! full rules + tempo table vs. plain search (no knowledge rules, plain
//! exact keys), both attackers, random positions with 36..47 stones.
//!
//! Run: cargo run --release --example stress -- [count] [seed]

use c43d::ntt::{KeyMode, NormTT};
use c43d::solver::{Config, Solver};
use std::time::Instant;

fn full(attacker: usize) -> Config {
    Config { attacker, pairing: true, oddthreat: true, oddthreat2: true, xae: true, aftereven: true, twothreats: true, ..Default::default() }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let count: usize = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(10_000);
    let seed: u64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(77);
    let mut rng = c43d::rng::Rng::new(seed);
    let t = Instant::now();
    let tf = [NormTT::new(1 << 28, KeyMode::Tempo), NormTT::new(1 << 28, KeyMode::Tempo)];
    let tp = [NormTT::new(1 << 28, KeyMode::Plain), NormTT::new(1 << 28, KeyMode::Plain)];
    let tpar = [NormTT::new(1 << 28, KeyMode::Tempo), NormTT::new(1 << 28, KeyMode::Tempo)];
    let mut counts = [0u64; 3];
    let mut mismatches = 0;
    for i in 0..count {
        let d = 36 + (i % 12) as u32;
        let p = c43d::positions::random_position(&mut rng, d);
        let mut v = [false; 2];
        for a in 0..2 {
            let r_full = Solver::new(&tf[a], full(a)).solve(&p).unwrap();
            let r_plain = Solver::new(&tp[a], Config { attacker: a, ..Default::default() }).solve(&p).unwrap();
            if r_full != r_plain {
                println!("MISMATCH attacker {a} full {r_full} plain {r_plain} stones {:#x} {:#x}\n{}", p.stones[0], p.stones[1], p.to_string_board());
                diagnose(&p, a);
                mismatches += 1;
                if mismatches >= 5 {
                    std::process::exit(1);
                }
            }
            // the parallel (ABDADA) solver on a shared table must agree too
            if i % 4 == 0 {
                let (r_par, _) = c43d::solver::solve_parallel(&tpar[a], full(a), &p, 3, 64, None);
                if r_par != Some(r_plain) {
                    println!("MISMATCH parallel attacker {a} {:?} plain {r_plain} stones {:#x} {:#x}", r_par, p.stones[0], p.stones[1]);
                    std::process::exit(1);
                }
            }
            v[a] = r_full;
        }
        counts[if v[0] { 2 } else if v[1] { 0 } else { 1 }] += 1;
        if (i + 1) % 1000 == 0 {
            println!("{} positions ok (O wins, draws, X wins) = {:?}  [{:.0}s]", i + 1, counts, t.elapsed().as_secs_f64());
        }
    }
    println!("DONE {count} positions, no mismatch; {:?}", counts);
}

/// Which single rule (on top of plain search) reproduces the wrong answer?
fn diagnose(p: &c43d::board::Pos, a: usize) {
    let base = Config { attacker: a, ..Default::default() };
    let variants: Vec<(&str, Config)> = vec![
        ("plain+tempo", base),
        ("pairing", Config { pairing: true, ..base }),
        ("pairing+aftereven", Config { pairing: true, aftereven: true, ..base }),
        ("oddthreat", Config { oddthreat: true, ..base }),
        ("oddthreat2", Config { oddthreat: true, oddthreat2: true, ..base }),
        ("oddthreat2+xae", Config { oddthreat: true, oddthreat2: true, xae: true, ..base }),
        ("oddthreat+twothreats", Config { oddthreat: true, twothreats: true, ..base }),
        ("full", full(a)),
    ];
    for (name, cfg) in variants {
        let tt = NormTT::new(1 << 26, KeyMode::Tempo);
        let r = Solver::new(&tt, cfg).solve(p).unwrap();
        let tp = NormTT::new(1 << 26, KeyMode::Plain);
        let rp = Solver::new(&tp, cfg).solve(p).unwrap();
        println!("  {name:<22} tempo {r}  plain-key {rp}");
    }
}
