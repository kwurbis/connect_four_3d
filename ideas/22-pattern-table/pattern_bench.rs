//! Depth-first search of the main solver (full rules) with and without the
//! pattern table, on random positions: node counts and times without the
//! path dependence of df-pn.
//!
//! Run: cargo run --release --example pattern_bench -- <stones,...> [positions] [node limit]

use c43d::ntt::{KeyMode, NormTT};
use c43d::ptt::PatternTT;
use c43d::solver::{Config, Solver};
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let stones: Vec<u32> = args[1].split(',').map(|s| s.parse().unwrap()).collect();
    let npos: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(20);
    let limit: u64 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(200_000_000);
    let full = Config { attacker: 0, pairing: true, oddthreat: true, oddthreat2: true, xae: true, aftereven: true, twothreats: true, vcf_or: 4, vcf_sib: true, node_limit: limit, ..Default::default() };
    // (name, key table used, pattern ways (0: none), table limit in stones);
    // PLAIN=1: the key table uses exact plain keys (no dead-stone
    // normalization, no tempo pooling, no symmetry)
    let plain = std::env::var_os("PLAIN").is_some();
    let variants: [(&str, bool, usize, u32); 7] = [
        ("key table only", true, 0, 64),
        ("+ patterns, 2 ways", true, 2, 64),
        ("+ patterns, 8 ways", true, 8, 64),
        ("+ patterns, 8 ways, < 48 stones", true, 8, 48),
        ("patterns only, 2 ways", false, 2, 64),
        ("patterns only, 8 ways", false, 8, 64),
        ("patterns only, 32 ways", false, 32, 64),
    ];
    for &at in &stones {
        let mut rng = c43d::rng::Rng::new(at as u64 + 100);
        let positions: Vec<_> = (0..npos).map(|_| c43d::positions::random_position(&mut rng, at)).collect();
        let mut base: Option<(u64, f64, Vec<Option<bool>>)> = None;
        println!("{at} stones, {npos} random positions");
        for (name, keys, ways, pmax) in variants {
            let mut nodes = 0u64;
            let mut res = Vec::new();
            let t = Instant::now();
            for p in &positions {
                let mut tt = NormTT::new(256 << 20, if plain { KeyMode::Plain } else { KeyMode::Tempo });
                if plain {
                    tt.sym_max = 0;
                }
                let pt = (ways > 0).then(|| PatternTT::new(256 << 20, ways));
                let cfg = Config { tt_max_moves: if keys { 64 } else { 0 }, pat_max: pmax, ..full };
                let mut s = Solver::new(&tt, cfg);
                s.ptt = pt.as_ref();
                res.push(s.solve(p));
                nodes += s.stats.nodes;
            }
            let secs = t.elapsed().as_secs_f64();
            match &base {
                None => {
                    println!("  {name:34} {nodes:12} nodes {secs:7.2} s");
                    base = Some((nodes, secs, res));
                }
                Some((n0, s0, r0)) => {
                    assert!(res.iter().zip(r0).all(|(a, b)| a.is_none() || b.is_none() || a == b), "results differ");
                    println!("  {name:34} {nodes:12} nodes {secs:7.2} s   {:.2}x fewer nodes, {:.2}x faster", *n0 as f64 / nodes as f64, s0 / secs);
                }
            }
        }
    }
}
