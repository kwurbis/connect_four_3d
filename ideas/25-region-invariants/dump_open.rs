//! Writes searched positions of a proof (X to move, no table hit or rule
//! settled them) as 64-character strings (cell = x + 4y + 16z; R = X, G = O,
//! . = empty) with the solver's result (1: X wins, 0: X does not win) and
//! the size of the subtree.
//!
//! Run: cargo run --release --example dump_open -- <moves> <stones> <count> [min subtree]

use c43d::board::Pos;
use c43d::ntt::{KeyMode, NormTT};
use c43d::solver::{Config, Solver};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let p = Pos::from_moves(&args[1]).unwrap();
    let at: u32 = args[2].parse().unwrap();
    let count: usize = args[3].parse().unwrap();
    let min: u64 = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(20);
    let cfg = Config { attacker: 0, pairing: true, oddthreat: true, oddthreat2: true, xae: true, aftereven: true, twothreats: true, ..Default::default() };
    let tt = NormTT::new(1 << 28, KeyMode::Tempo);
    let mut s = Solver::new(&tt, cfg);
    s.sample_moves = at;
    s.solve(&p).unwrap();
    let v: Vec<_> = s.samples.iter().filter(|x| x.0.side() == 0 && x.2 >= min).collect();
    let step = (v.len() / count).max(1);
    for (q, r, n) in v.iter().step_by(step).take(count) {
        let b: String = (0..64)
            .map(|i| if q.stones[0] >> i & 1 == 1 { 'R' } else if q.stones[1] >> i & 1 == 1 { 'G' } else { '.' })
            .collect();
        println!("{b} {} {n}", *r as u8);
    }
}
