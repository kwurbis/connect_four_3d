//! Idea 28: how often do the O-win rules fire on the full board? Random
//! positions with X to move, per stone count: share where column pairs
//! (`pairs_o_wins`) or the Allis cover with an Aftereven of O
//! (`allis::controller_wins`) holds, and the time per call.
//!
//! Run: fire_main <stone counts> <positions per count>

use c43d::positions::random_position;
use c43d::rng::Rng;
use std::time::Instant;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let ks: Vec<u32> = a[1].split(',').map(|x| x.parse().unwrap()).collect();
    let n: usize = a[2].parse().unwrap();
    println!("| stones | positions | column pairs | Allis-O | Allis-O only | µs per call: column pairs | Allis-O |");
    println!("|---|---|---|---|---|---|---|");
    for &k in &ks {
        let mut rng = Rng::new(7000 + k as u64);
        let ps: Vec<_> = (0..n).map(|_| random_position(&mut rng, k)).filter(|p| p.side() == 0).collect();
        let t = Instant::now();
        let pc: Vec<bool> = ps.iter().map(c43d::solver::pairs_o_wins).collect();
        let tp = t.elapsed().as_secs_f64();
        let t = Instant::now();
        let al: Vec<bool> = ps.iter().map(c43d::allis::controller_wins).collect();
        let ta = t.elapsed().as_secs_f64();
        let m = ps.len() as f64;
        let cnt = |v: &[bool]| v.iter().filter(|&&x| x).count();
        let only = pc.iter().zip(&al).filter(|(p, a)| !**p && **a).count();
        println!("| {k} | {} | {:.1} % | {:.1} % | {:.1} % | {:.1} | {:.1} |", ps.len(), 100.0 * cnt(&pc) as f64 / m, 100.0 * cnt(&al) as f64 / m, 100.0 * only as f64 / m, 1e6 * tp / m, 1e6 * ta / m);
    }
}
