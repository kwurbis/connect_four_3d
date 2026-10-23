//! Why do the zugzwang rules not settle the X-win positions a proof has to
//! search? Threat inventory of sampled searched X-win positions (O to move).
//!
//! Run: cargo run --release --example whynot -- <moves> <stones,...>

use c43d::board::Pos;
use c43d::ntt::{KeyMode, NormTT};
use c43d::solver::{Config, Solver};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let p = Pos::from_moves(&args[1]).unwrap();
    let stones: Vec<u32> = args[2].split(',').map(|s| s.parse().unwrap()).collect();
    let cfg = Config { attacker: 0, pairing: true, oddthreat: true, oddthreat2: true, xae: true, aftereven: true, twothreats: true, ..Default::default() };
    println!("share of positions with ... (searched X-win positions, O to move)");
    println!("stones     n | odd cols >9 | X z2 threat: col h=1  h=0 | X threat z3 | none at z2 | O threats  | X z2 threat with O threat below in same col");
    for &at in &stones {
        let tt = NormTT::new(1 << 28, KeyMode::Tempo);
        let mut s = Solver::new(&tt, cfg);
        s.sample_moves = at;
        s.solve(&p).unwrap();
        let v: Vec<Pos> = s.samples.iter().filter(|x| x.1 && x.0.side() == 1).map(|x| x.0).collect();
        let n = v.len().max(1) as f64;
        let mut c = [0usize; 7];
        for q in &v {
            let occ = q.occ();
            let odd = (occ ^ (occ >> 16) ^ (occ >> 32) ^ (occ >> 48)) & 0xFFFF;
            let z2 = (q.threats[0] >> 32) & 0xFFFF;
            let h1 = occ & !(occ >> 16) & 0xFFFF;
            let h0 = !occ & 0xFFFF;
            if odd.count_ones() > 9 {
                c[0] += 1;
            }
            if z2 & h1 != 0 {
                c[1] += 1;
            }
            if z2 & h0 != 0 {
                c[2] += 1;
            }
            if q.threats[0] >> 48 != 0 {
                c[3] += 1;
            }
            if z2 == 0 {
                c[4] += 1;
            }
            if q.threats[1] != 0 {
                c[5] += 1;
            }
            // an O threat at z = 1 under the X threat at z = 2 (h = 0 or 1)
            if z2 & (q.threats[1] >> 16) & 0xFFFF != 0 {
                c[6] += 1;
            }
        }
        let f = |i: usize| 100.0 * c[i] as f64 / n;
        println!("{at:6} {:5} | {:10.1}% | {:18.1}% {:4.1}% | {:10.1}% | {:9.1}% | {:9.1}% | {:6.1}%", v.len(), f(0), f(1), f(2), f(3), f(4), f(5), f(6));
    }
}
