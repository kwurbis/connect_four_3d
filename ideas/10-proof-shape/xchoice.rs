//! Cost of every X move at an X-to-move position (fresh table per move,
//! node budget per move). Shows how much the choice of the first X move
//! matters for the proof cost.
//!
//! Run: cargo run --release --example xchoice -- <moves> [budget]

use c43d::board::{has_line, Pos};
use c43d::ntt::{KeyMode, NormTT};
use c43d::solver::{Config, Solver};
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let p = Pos::from_moves(&args[1]).unwrap();
    let budget: u64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(300_000_000);
    assert_eq!(p.side(), 0);
    let mut m = p.playable();
    while m != 0 {
        let c = m.trailing_zeros() as usize;
        m &= m - 1;
        let q = p.play(c);
        if has_line(q.stones[0]) {
            println!("col {:x}: immediate win", c & 15);
            continue;
        }
        let tt = NormTT::new(1 << 30, KeyMode::Tempo);
        let cfg = Config { attacker: 0, pairing: true, oddthreat: true, oddthreat2: true, xae: true, aftereven: true, twothreats: true, etc_max_moves: 40, node_limit: budget, ..Default::default() };
        let mut s = Solver::new(&tt, cfg);
        let t = Instant::now();
        let r = s.solve(&q);
        println!("col {:x}: {:?} {} nodes {:.1}s", c & 15, r, s.stats.nodes, t.elapsed().as_secs_f64());
    }
}
