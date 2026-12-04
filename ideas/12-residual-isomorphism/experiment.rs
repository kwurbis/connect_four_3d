//! How many positions would merge if the transposition table keyed on the
//! *residual game* up to isomorphism instead of the board?
//!
//! Residual game of a position: the empty cells (with their column order),
//! the live lines restricted to empty cells (labelled by owner and number of
//! stones), the side to move, and the number of pooled tempo moves. Two
//! positions with isomorphic residual games have the same value.
//!
//! We enumerate all positions reachable from random midgame positions (level
//! by level, deduplicated by exact tempo key) and compare the number of
//! distinct exact keys with the number of distinct Weisfeiler–Leman hashes of
//! the residual game (an upper bound on what an exact canonical form merges).
//!
//! Run: cargo run --release --example residual -- [start_stones] [levels] [samples]

use c43d::board::{geo, has_line, Pos};
use c43d::ntt::{key, live_cells, KeyMode};
use std::collections::{HashMap, HashSet};

fn h(a: u64, b: u64) -> u64 {
    let mut x = a ^ b.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^= x >> 31;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 29;
    x
}

/// Weisfeiler–Leman hash of the residual game.
fn residual_hash(p: &Pos) -> u64 {
    let g = geo();
    let (x, o) = (p.stones[0], p.stones[1]);
    let occ = x | o;
    let live = live_cells(x, o);
    // pool the dead top runs of open columns
    let d = !live;
    let t3 = d & 0xFFFF_0000_0000_0000;
    let t2 = d & (t3 >> 16);
    let t1 = d & (t2 >> 16);
    let t0 = d & (t1 >> 16);
    let td = t3 | t2 | t1 | t0;
    let e = !td & !occ;
    let closed = (e | (e >> 16) | (e >> 32) | (e >> 48)) & 0xFFFF;
    let open_t = td & !(closed * 0x0001_0001_0001_0001);
    let pooled = (open_t & !occ).count_ones() as u64;
    let empty = !occ & !open_t;
    // cells: empty cells; lines: live lines with an empty cell
    let cells: Vec<usize> = (0..64).filter(|&i| empty >> i & 1 == 1).collect();
    let mut idx = [usize::MAX; 64];
    for (k, &c) in cells.iter().enumerate() {
        idx[c] = k;
    }
    let mut lines: Vec<(u64, Vec<usize>)> = Vec::new();
    for &l in &g.lines {
        if l & x != 0 && l & o != 0 {
            continue;
        }
        let em = l & empty;
        if em == 0 {
            continue;
        }
        let label = if l & x != 0 { 10 + (l & x).count_ones() as u64 } else if l & o != 0 { 20 + (l & o).count_ones() as u64 } else { 1 };
        lines.push((label, (0..64).filter(|&i| em >> i & 1 == 1).map(|i| idx[i]).collect()));
    }
    let n = cells.len();
    // chain neighbours (the empty cell below / above in the same column)
    let below: Vec<Option<usize>> = cells.iter().map(|&c| if c >= 16 && idx[c - 16] != usize::MAX { Some(idx[c - 16]) } else { None }).collect();
    let above: Vec<Option<usize>> = cells.iter().map(|&c| if c + 16 < 64 && idx[c + 16] != usize::MAX { Some(idx[c + 16]) } else { None }).collect();
    let mut cc: Vec<u64> = (0..n).map(|k| h(below[k].is_none() as u64, (live >> cells[k] & 1) + 7)).collect();
    let mut lc: Vec<u64> = lines.iter().map(|l| l.0).collect();
    let mut inc: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (j, l) in lines.iter().enumerate() {
        for &k in &l.1 {
            inc[k].push(j);
        }
    }
    for _ in 0..4 {
        let nlc: Vec<u64> = lines.iter().enumerate().map(|(j, l)| {
            let mut v: Vec<u64> = l.1.iter().map(|&k| cc[k]).collect();
            v.sort_unstable();
            v.iter().fold(lc[j], |a, &b| h(a, b))
        }).collect();
        let ncc: Vec<u64> = (0..n).map(|k| {
            let mut v: Vec<u64> = inc[k].iter().map(|&j| lc[j]).collect();
            v.sort_unstable();
            let a = v.iter().fold(cc[k], |a, &b| h(a, b));
            let a = h(a, below[k].map_or(1, |b| cc[b]));
            h(a, above[k].map_or(2, |b| cc[b]))
        }).collect();
        cc = ncc;
        lc = nlc;
    }
    let mut all: Vec<u64> = cc.clone();
    all.extend(lc.iter().map(|&c| h(c, 99)));
    all.sort_unstable();
    let side = (p.moves as u64 + pooled) & 1; // parity of empty cells decides the mover
    all.iter().fold(h(pooled, side + 3 * p.side() as u64), |a, &b| h(a, b))
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let start: u32 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(40);
    let levels: u32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(6);
    let samples: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(5);
    let mut rng = c43d::rng::Rng::new(12);
    let mut tot_exact = vec![0usize; levels as usize + 1];
    let mut tot_res = vec![0usize; levels as usize + 1];
    for _ in 0..samples {
        let root = c43d::positions::random_position(&mut rng, start);
        let mut level: Vec<Pos> = vec![root];
        for lv in 1..=levels as usize {
            let mut seen: HashSet<u128> = HashSet::new();
            let mut next = Vec::new();
            for p in &level {
                let mut m = p.playable();
                while m != 0 {
                    let c = m.trailing_zeros() as usize;
                    m &= m - 1;
                    let q = p.play(c);
                    if has_line(q.stones[p.side()]) {
                        continue; // game over
                    }
                    if seen.insert(key(&q, KeyMode::Tempo)) {
                        next.push(q);
                    }
                }
            }
            let res: HashSet<u64> = next.iter().map(residual_hash).collect();
            tot_exact[lv] += next.len();
            tot_res[lv] += res.len();
            level = next;
        }
    }
    println!("start {start} stones, {samples} samples");
    println!("level,exact_keys,residual_classes,ratio");
    for lv in 1..=levels as usize {
        println!("{lv},{},{},{:.2}", tot_exact[lv], tot_res[lv], tot_exact[lv] as f64 / tot_res[lv].max(1) as f64);
    }
    let _ = HashMap::<u8, u8>::new();
}
