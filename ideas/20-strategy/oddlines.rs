//! How many O lines keep the odd-threat rule from firing? For sampled
//! searched X-win positions (O to move) and the best zugzwang column c: O's
//! lines that survive when X takes the upper cell of every even column pair
//! and c's cells at z = 2, 3 (the guard of `odd_threat2_wins`), split into
//! lines that avoid the other odd columns (no matching can stop them) and
//! lines through them (left to the column matching).
//!
//! Run: cargo run --release --example oddlines -- <moves> <stones,...>

use c43d::board::{bit, geo, lines_within, rep, Pos};
use c43d::ntt::{KeyMode, NormTT};
use c43d::solver::{Config, Solver};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let p = Pos::from_moves(&args[1]).unwrap();
    let stones: Vec<u32> = args[2].split(',').map(|s| s.parse().unwrap()).collect();
    let cfg = Config { attacker: 0, pairing: true, oddthreat: true, oddthreat2: true, xae: true, aftereven: true, twothreats: true, ..Default::default() };
    for &at in &stones {
        let tt = NormTT::new(1 << 28, KeyMode::Tempo);
        let mut s = Solver::new(&tt, cfg);
        s.sample_moves = at;
        s.solve(&p).unwrap();
        let v: Vec<Pos> = s.samples.iter().filter(|x| x.1 && x.0.side() == 1).map(|x| x.0).collect();
        let mut hist_free = [0usize; 9];
        let mut hist_all = [0usize; 9];
        let mut cells_hist = [0usize; 5]; // empty cells of the best free line
        let mut owner = [0usize; 4]; // the free lines' empty cells: z level
        for q in &v {
            let occ = q.occ();
            let empty = !occ;
            let odd = (occ ^ (occ >> 16) ^ (occ >> 32) ^ (occ >> 48)) & 0xFFFF;
            let cands = odd & occ & !(occ >> 16) & (q.threats[0] >> 32);
            let mut best = (usize::MAX, usize::MAX, 0u128);
            let mut m = cands;
            while m != 0 {
                let c = m.trailing_zeros() as usize;
                m &= m - 1;
                let guard = (empty & 0xFFFF_0000_FFFF_0000 & rep(!odd & 0xFFFF)) | bit(c + 32) | bit(c + 48);
                let reach = q.stones[1] | (empty & !guard);
                let others = odd & !(1 << c);
                let free = lines_within(reach & !(empty & rep(others)));
                let all = lines_within(reach);
                let k = (free.count_ones() as usize, all.count_ones() as usize, free);
                if (k.0, k.1) < (best.0, best.1) {
                    best = k;
                }
            }
            if best.0 == usize::MAX {
                continue; // no zugzwang column
            }
            hist_free[best.0.min(8)] += 1;
            hist_all[best.1.min(8)] += 1;
            if best.0 > 0 {
                let l = geo().lines[best.2.trailing_zeros() as usize];
                let e = l & empty;
                cells_hist[e.count_ones() as usize] += 1;
                for z in 0..4 {
                    if e & (0xFFFF << (16 * z)) != 0 {
                        owner[z] += 1;
                    }
                }
            }
        }
        let n = v.len().max(1) as f64;
        let pct = |h: &[usize]| h.iter().map(|&x| format!("{:5.1}", 100.0 * x as f64 / n)).collect::<Vec<_>>().join(" ");
        println!("{at} stones, {} positions", v.len());
        println!("  O lines avoiding other odd columns (0..8+): {}", pct(&hist_free));
        println!("  all surviving O lines (0..8+):              {}", pct(&hist_all));
        println!("  first such line: empty cells (0..4) {:?}, has empty cell at z=0,1,2,3: {:?}", cells_hist, owner);
    }
}
