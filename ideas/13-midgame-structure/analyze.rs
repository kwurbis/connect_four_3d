//! What do the positions look like that a proof has to *search* at a given
//! depth (no rule or table hit settled them)? Samples them during a solve and
//! prints statistics and the largest ones.
//!
//! Run: cargo run --release --example midgame -- <moves> <sample_stones> [show]

use c43d::board::Pos;
use c43d::ntt::{KeyMode, NormTT};
use c43d::solver::{Config, Solver};

fn cells(b: u64) -> String {
    (0..64).filter(|&i| b >> i & 1 == 1).map(|i| format!("({:x},{})", i & 15, i >> 4)).collect::<Vec<_>>().join(" ")
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let p = Pos::from_moves(&args[1]).unwrap();
    let at: u32 = args[2].parse().unwrap();
    let show: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(3);
    let tt = NormTT::new(1 << 31, KeyMode::Tempo);
    let cfg = Config { attacker: 0, pairing: true, oddthreat: true, oddthreat2: true, xae: true, aftereven: true, twothreats: true, etc_max_moves: 40, ..Default::default() };
    let mut s = Solver::new(&tt, cfg);
    s.sample_moves = at;
    let r = s.solve(&p).unwrap();
    let total = s.stats.nodes;
    let mut samples = std::mem::take(&mut s.samples);
    let sub: u64 = samples.iter().map(|x| x.2).sum();
    println!("{} X wins: {r}, {total} nodes; {} searched positions at {at} stones, their subtrees {sub} nodes ({:.1}%)",
        args[1], samples.len(), 100.0 * sub as f64 / total as f64);
    let wins = samples.iter().filter(|x| x.1).count();
    let win_nodes: u64 = samples.iter().filter(|x| x.1).map(|x| x.2).sum();
    println!("  X wins in {wins} ({win_nodes} nodes), X fails in {} ({} nodes)", samples.len() - wins, sub - win_nodes);
    // would Allis' rules have settled them?
    let mut allis_nodes = 0u64;
    let mut allis_n = 0;
    for (q, res, n) in &samples {
        let settled = if q.side() == 1 { *res && c43d::allis::odd_threat_holds(q) } else { !*res && c43d::allis::defender_holds(q) };
        if settled {
            allis_n += 1;
            allis_nodes += n;
        }
    }
    println!("  Allis would settle {allis_n} of them ({:.1}% of their nodes)", 100.0 * allis_nodes as f64 / sub.max(1) as f64);
    // size distribution
    samples.sort_by_key(|x| std::cmp::Reverse(x.2));
    let mut buckets = [0u64; 40];
    for x in &samples {
        buckets[(64 - x.2.leading_zeros()) as usize] += 1;
    }
    println!("  subtree size histogram (log2: count): {:?}", buckets.iter().enumerate().filter(|x| *x.1 > 0).collect::<Vec<_>>());
    for (q, res, n) in samples.iter().take(show) {
        println!("--- {n} nodes, X wins {res}, {} to move", if q.side() == 0 { "X" } else { "O" });
        print!("{}", q.to_string_board());
        println!("X threats {}\nO threats {}", cells(q.threats[0]), cells(q.threats[1]));
    }
}
