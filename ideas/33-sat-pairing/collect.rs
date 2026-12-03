//! Idea 33: positions for the SAT pairing test. Random positions with an
//! even stone count (X to move, X attacks), solved by the main solver with
//! all rules; prints one line per position:
//!   x o moves value nodes pairing pairing_ae
//! value: 1 X wins, 0 X cannot win, ? node limit; pairing / pairing_ae:
//! does the solver's own pairing rule (with aftereven) refute X at the root.
//!
//! Run: collect33 <stone counts, e.g. 32,36> <positions per count> [node limit] [seed]

use c43d::ntt::{KeyMode, NormTT};
use c43d::positions::random_position;
use c43d::rng::Rng;
use c43d::board::has_line;
use c43d::solver::{pairing_ae_refutes, pairing_refutes, Config, Solver};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let ks: Vec<u32> = a[1].split(',').map(|x| x.parse().unwrap()).collect();
    let n: usize = a[2].parse().unwrap();
    let limit: u64 = a.get(3).and_then(|x| x.parse().ok()).unwrap_or(50_000_000);
    let seed: u64 = a.get(4).and_then(|x| x.parse().ok()).unwrap_or(1);
    let cfg = Config { attacker: 0, pairing: true, oddthreat: true, oddthreat2: true, xae: true, aftereven: true, twothreats: true, pairs_o: true, node_limit: limit, ..Default::default() };
    for &k in &ks {
        assert!(k % 2 == 0);
        let mut rng = Rng::new(seed * 1000 + k as u64);
        let mut cnt = 0;
        while cnt < n {
            let p = random_position(&mut rng, k);
            if p.moves != k || has_line(p.stones[0]) || has_line(p.stones[1]) {
                continue;
            }
            cnt += 1;
            let tt = NormTT::new(256 << 20, KeyMode::Tempo);
            let mut s = Solver::new(&tt, cfg);
            let v = s.solve(&p);
            let v = match v { Some(true) => "1", Some(false) => "0", None => "?" };
            println!("{:x} {:x} {} {} {} {} {}", p.stones[0], p.stones[1], p.moves, v, s.stats.nodes, pairing_refutes(&p, 0) as u8, pairing_ae_refutes(&p, 0) as u8);
        }
    }
}
