//! Idea 33: dump the expensive refuted X-to-move nodes of real searches.
//! Reads collect33 lines from stdin, solves every position with
//! min_nodes <= nodes <= max_nodes again (same rules) and prints
//! "ROOT i nodes" followed by the solver's "DUMP x o moves start end" lines
//! (nodes where X fails after at least `dump` nodes).
//!
//! Run: dump33 <dump min> <min nodes> <max nodes> < positions 2>&1

use c43d::board::Pos;
use c43d::ntt::{KeyMode, NormTT};
use c43d::solver::{set_dump_min, Config, Solver};
use std::io::BufRead;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let dm: u64 = a[1].parse().unwrap();
    let lo: u64 = a[2].parse().unwrap();
    let hi: u64 = a[3].parse().unwrap();
    let cfg = Config { attacker: 0, pairing: true, oddthreat: true, oddthreat2: true, xae: true, aftereven: true, twothreats: true, pairs_o: true, ..Default::default() };
    set_dump_min(dm);
    for (i, line) in std::io::stdin().lock().lines().enumerate() {
        let line = line.unwrap();
        let f: Vec<&str> = line.split_whitespace().collect();
        let nodes: u64 = f[4].parse().unwrap();
        if f[3] == "?" || nodes < lo || nodes > hi {
            continue;
        }
        let x = u64::from_str_radix(f[0], 16).unwrap();
        let o = u64::from_str_radix(f[1], 16).unwrap();
        let p = Pos::from_stones(x, o);
        let tt = NormTT::new(256 << 20, KeyMode::Tempo);
        let mut s = Solver::new(&tt, cfg);
        let v = s.solve(&p);
        eprintln!("ROOT {i} {} {:?}", s.stats.nodes, v);
    }
}
