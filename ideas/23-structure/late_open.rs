//! Late positions that the rules leave open: prints searched X-win positions
//! (O to move) with their column heights, threats and surviving lines, to
//! look at what the rules miss.
//!
//! Run: cargo run --release --example late_open -- <moves> <stones> [count] [min subtree]

use c43d::board::{geo, Pos};
use c43d::ntt::{KeyMode, NormTT};
use c43d::solver::{Config, Solver};

fn cell(i: usize) -> String {
    format!("{:x}{}", i & 15, i >> 4)
}
fn cells(b: u64) -> String {
    (0..64).filter(|&i| b >> i & 1 == 1).map(cell).collect::<Vec<_>>().join(" ")
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let p = Pos::from_moves(&args[1]).unwrap();
    let at: u32 = args[2].parse().unwrap();
    let count: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(5);
    let min: u64 = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(30);
    let cfg = Config { attacker: 0, pairing: true, oddthreat: true, oddthreat2: true, xae: true, aftereven: true, twothreats: true, ..Default::default() };
    let tt = NormTT::new(1 << 28, KeyMode::Tempo);
    let mut s = Solver::new(&tt, cfg);
    s.sample_moves = at;
    s.solve(&p).unwrap();
    let v: Vec<_> = s.samples.iter().filter(|x| x.1 && x.0.side() == 1 && x.2 >= min).collect();
    println!("{} searched X-win positions with O to move at {at} stones (subtree >= {min} nodes)", v.len());
    let step = (v.len() / count).max(1);
    for (q, _, n) in v.iter().step_by(step).take(count) {
        let occ = q.occ();
        println!("\n=== subtree {n} nodes; cells are written column (hex) + height");
        // top view: per column, the stones from the bottom up
        for y in (0..4).rev() {
            let mut row = String::new();
            for x in 0..4 {
                let c = x + 4 * y;
                let mut col = String::new();
                for z in 0..4 {
                    let b = 1u64 << (c + 16 * z);
                    col.push(if q.stones[0] & b != 0 { 'X' } else if q.stones[1] & b != 0 { 'O' } else { '.' });
                }
                row += &format!("{:x}:{col}  ", c);
            }
            println!("  {row}");
        }
        println!("  X threats: {}   O threats: {}", cells(q.threats[0]), cells(q.threats[1]));
        for (pl, name) in [(0usize, "X"), (1, "O")] {
            let mut out = Vec::new();
            for &l in &geo().lines {
                if l & q.stones[pl ^ 1] == 0 && l & !occ != 0 {
                    out.push(format!("[{} +{}: {}]", (l & q.stones[pl]).count_ones(), (l & !occ).count_ones(), cells(l & !occ)));
                }
            }
            println!("  {name} lines (stones +empty: empty cells): {}", out.join(" "));
        }
    }
}
