//! df-pn vs depth-first search on random positions (node counts, time).
use c43d::dfpn::Dfpn;
use c43d::ntt::{KeyMode, NormTT};
use c43d::solver::{Config, Solver};
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let stones: u32 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(40);
    let count: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(20);
    let dfs_from: u32 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(65);
    let mut rng = c43d::rng::Rng::new(3);
    let cfg = Config { attacker: 0, pairing: true, oddthreat: true, oddthreat2: true, xae: true, aftereven: true, twothreats: true, ..Default::default() };
    let (mut n1, mut n2, mut t1, mut t2) = (0u64, 0u64, 0.0, 0.0);
    for _ in 0..count {
        let p = c43d::positions::random_position(&mut rng, stones);
        let tt = NormTT::new(1 << 27, KeyMode::Tempo);
        let t = Instant::now();
        let mut s = Solver::new(&tt, cfg);
        let r1 = s.solve(&p).unwrap();
        t1 += t.elapsed().as_secs_f64();
        n1 += s.stats.nodes;
        let dtt = NormTT::new(1 << 27, KeyMode::Tempo);
        let t = Instant::now();
        let mut d = Dfpn::new(cfg, 1 << 28, &dtt);
        d.dfs_from = dfs_from;
        d.probe = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(0);
        let r2 = d.solve(&p).unwrap();
        t2 += t.elapsed().as_secs_f64();
        n2 += d.nodes + d.dfs_nodes;
        assert_eq!(r1, r2);
        println!("{r1}: dfs {} nodes | dfpn {} mid calls + {} dfs nodes", s.stats.nodes, d.nodes, d.dfs_nodes);
    }
    println!("TOTAL dfs {n1} nodes {t1:.2}s | dfpn {n2} {t2:.2}s");
}
