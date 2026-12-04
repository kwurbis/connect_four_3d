//! Idea 30: how often is a side frozen (can never get a new threat), per
//! stone count, in random positions; and how many lines with two or more
//! empty cells does each side still have (median)?
//!
//! Run: freq <positions per count> [seed]

use c43d::board::{geo, has_line, lines_within};
use c43d::positions::random_position;
use c43d::rng::Rng;
use c43d::zstatic::frozen;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let n: usize = a[1].parse().unwrap();
    let seed: u64 = a.get(2).and_then(|x| x.parse().ok()).unwrap_or(1);
    let lines = &geo().lines;
    println!("| stones | positions | X frozen | O frozen | both | median open lines X / O |");
    println!("|---|---|---|---|---|---|");
    for k in (24..=60).step_by(4) {
        let mut rng = Rng::new(seed * 1000 + k as u64);
        let (mut cnt, mut fx, mut fo, mut fb) = (0, 0, 0, 0);
        let mut open = [Vec::new(), Vec::new()];
        while cnt < n {
            let p = random_position(&mut rng, k);
            if has_line(p.stones[p.side() ^ 1]) || p.moves != k {
                continue;
            }
            cnt += 1;
            let (x, o) = (frozen(&p, 0), frozen(&p, 1));
            fx += x as usize;
            fo += o as usize;
            fb += (x && o) as usize;
            let empty = !p.occ();
            for f in 0..2 {
                let mut m = lines_within(p.stones[f] | empty);
                let mut c = 0;
                while m != 0 {
                    let i = m.trailing_zeros() as usize;
                    m &= m - 1;
                    c += ((lines[i] & empty).count_ones() >= 2) as u32;
                }
                open[f].push(c);
            }
        }
        for v in &mut open {
            v.sort();
        }
        let pc = |x: usize| 100.0 * x as f64 / n as f64;
        println!("| {k} | {n} | {:.1} % | {:.1} % | {:.1} % | {} / {} |", pc(fx), pc(fo), pc(fb), open[0][n / 2], open[1][n / 2]);
    }
}
