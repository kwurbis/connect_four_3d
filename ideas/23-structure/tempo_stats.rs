//! How many pure tempo moves do the positions of a proof search have?
//! Samples searched positions and prints the distribution of the pooled
//! tempo count t of the table key (`ntt::normalized`, mode Tempo), the number
//! of dead empty cells in total, and the number of live lines.
//!
//! Run: cargo run --release --example tempo_stats -- <moves> <stones,...>

use c43d::board::{lines_within, Pos};
use c43d::ntt::{live_cells, normalized, KeyMode, NormTT};
use c43d::solver::{Config, Solver};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let p = Pos::from_moves(&args[1]).unwrap();
    let stones: Vec<u32> = args[2].split(',').map(|s| s.parse().unwrap()).collect();
    let cfg = Config { attacker: 0, pairing: true, oddthreat: true, oddthreat2: true, xae: true, aftereven: true, twothreats: true, ..Default::default() };
    println!("stones  positions | pooled tempo moves t: 0 1 2 3 4 5 6+ (%) | mean t | dead empty cells (mean) of empty | live lines X O (mean)");
    for &at in &stones {
        let tt = NormTT::new(1 << 28, KeyMode::Tempo);
        let mut s = Solver::new(&tt, cfg);
        s.sample_moves = at;
        s.solve(&p).unwrap();
        let n = s.samples.len().max(1) as f64;
        let mut hist = [0usize; 7];
        let (mut st, mut dead, mut lx, mut lo) = (0u64, 0u64, 0u64, 0u64);
        for (q, _, _) in &s.samples {
            let t = normalized(q, KeyMode::Tempo).3 as usize;
            hist[t.min(6)] += 1;
            st += t as u64;
            let live = live_cells(q.stones[0], q.stones[1]);
            dead += (!q.occ() & !live).count_ones() as u64;
            lx += lines_within(!q.stones[1]).count_ones() as u64;
            lo += lines_within(!q.stones[0]).count_ones() as u64;
        }
        let h: Vec<String> = hist.iter().map(|&c| format!("{:4.1}", 100.0 * c as f64 / n)).collect();
        println!("{at:6} {:10} | {} | {:5.2} | {:5.2} of {:2} | {:4.1} {:4.1}", s.samples.len(), h.join(" "), st as f64 / n, dead as f64 / n, 64 - at, lx as f64 / n, lo as f64 / n);
    }
}
