//! Ramsey / Hales–Jewett experiments for 4x4x4 Connect Four.
//!
//! 1. Is the game decided by pigeonhole?  Search for "draw colourings": full
//!    boards with 32 X and 32 O stones and no monochromatic line.
//! 2. Gravity: can such a colouring be reached by a legal game (X first,
//!    alternating, stones stacked bottom-up)?
//! 3. Blocking number tau: the minimum number of cells meeting all 76 lines.
//!
//! Run: cargo run --release --example ramsey

use c43d::board::{bit, geo};
use c43d::rng::Rng;
use std::collections::HashSet;

/// Min-conflicts local search for a 32/32 colouring without monochromatic line.
fn find_draw(rng: &mut Rng) -> Option<u64> {
    let lines = &geo().lines;
    // random balanced start
    let mut cells: Vec<usize> = (0..64).collect();
    for i in (1..64).rev() {
        let j = rng.below(i as u64 + 1) as usize;
        cells.swap(i, j);
    }
    let mut x = 0u64;
    for &c in &cells[..32] {
        x |= bit(c);
    }
    let cost = |x: u64| lines.iter().filter(|&&l| x & l == l || x & l == 0).count();
    let mut cur = cost(x);
    for _ in 0..20000 {
        if cur == 0 {
            return Some(x);
        }
        // pick a monochromatic line, a cell in it, and swap with a random cell of the other colour
        let bad: Vec<u64> = lines.iter().copied().filter(|&l| x & l == l || x & l == 0).collect();
        let l = bad[rng.below(bad.len() as u64) as usize];
        let in_line: Vec<usize> = (0..64).filter(|&c| l >> c & 1 == 1).collect();
        let a = in_line[rng.below(4) as usize];
        let a_is_x = x >> a & 1 == 1;
        let others: Vec<usize> = (0..64).filter(|&c| (x >> c & 1 == 1) != a_is_x).collect();
        // best swap partner (with random tie-break / noise)
        let mut best = (usize::MAX, 0usize);
        for &b in &others {
            let y = x ^ bit(a) ^ bit(b);
            let c = cost(y) * 1000 + rng.below(1000) as usize;
            if c < best.0 {
                best = (c, b);
            }
        }
        let y = x ^ bit(a) ^ bit(best.1);
        let cy = cost(y);
        if cy <= cur || rng.below(10) == 0 {
            x = y;
            cur = cy;
        }
    }
    None
}

/// Can the final colouring (X stones = `x`) be produced by a legal game?
/// DFS over column heights; at ply k the mover is X iff k is even.
fn reachable(x: u64) -> bool {
    fn dfs(x: u64, heights: [u8; 16], ply: u32, seen: &mut HashSet<u64>) -> bool {
        if ply == 64 {
            return true;
        }
        let packed = heights.iter().enumerate().fold(0u64, |a, (i, &h)| a | (h as u64) << (3 * i));
        if !seen.insert(packed) {
            return false;
        }
        let want_x = ply % 2 == 0;
        for c in 0..16 {
            let h = heights[c] as usize;
            if h < 4 && ((x >> (c + 16 * h) & 1 == 1) == want_x) {
                let mut nh = heights;
                nh[c] += 1;
                if dfs(x, nh, ply + 1, seen) {
                    return true;
                }
            }
        }
        false
    }
    dfs(x, [0; 16], 0, &mut HashSet::new())
}

/// Minimum number of cells meeting every line (branch and bound).
fn blocking_number() -> (u32, u64) {
    let lines = &geo().lines;
    fn rec(lines: &[u64], chosen: u64, k: u32, best: &mut (u32, u64)) {
        if k >= best.0 {
            return;
        }
        // first unhit line
        let Some(&l) = lines.iter().find(|&&l| l & chosen == 0) else {
            *best = (k, chosen);
            return;
        };
        // lower bound: greedy packing of pairwise disjoint unhit lines
        let mut used = 0u64;
        let mut pack = 0;
        for &m in lines {
            if m & chosen == 0 && m & used == 0 {
                used |= m;
                pack += 1;
            }
        }
        if k + pack >= best.0 {
            return;
        }
        let mut cells = l;
        while cells != 0 {
            let c = cells.trailing_zeros();
            cells &= cells - 1;
            rec(lines, chosen | 1 << c, k + 1, best);
        }
    }
    // order lines: verticals first (they are disjoint, giving good bounds)
    let mut ls = lines.clone();
    ls.sort_by_key(|&l| {
        let z_span = (0..4).filter(|z| l >> (16 * z) & 0xFFFF != 0).count();
        std::cmp::Reverse(z_span * 10 + if l.count_ones() == 4 { 0 } else { 1 })
    });
    let mut best = (64, 0);
    rec(&ls, 0, 0, &mut best);
    best
}

fn layer_counts(b: u64) -> [u32; 4] {
    [0, 1, 2, 3].map(|z| (b >> (16 * z) & 0xFFFF).count_ones())
}

fn main() {
    let mut rng = Rng::new(2024);
    let target = 300;
    let mut draws = Vec::new();
    let mut tries = 0;
    while draws.len() < target && tries < 20 * target {
        tries += 1;
        if let Some(x) = find_draw(&mut rng) {
            draws.push(x);
        }
    }
    println!("draw colourings found: {} (in {} local-search runs)", draws.len(), tries);
    let mut reach = 0;
    let mut layer_x = [0u32; 4];
    let mut example = None;
    for &x in &draws {
        let r = reachable(x);
        if r {
            reach += 1;
            example.get_or_insert(x);
        }
        let lc = layer_counts(x);
        for z in 0..4 {
            layer_x[z] += lc[z];
        }
    }
    println!("reachable under gravity (X first, alternating): {reach} / {}", draws.len());
    println!(
        "average number of X stones per layer z=0..3 in draw colourings: {:?}",
        layer_x.map(|v| v as f64 / draws.len().max(1) as f64)
    );
    if let Some(x) = example {
        println!("example reachable draw (X = 'X', O = 'o'), layers z=3 (top) .. z=0:");
        for z in (0..4).rev() {
            let mut s = String::new();
            for y in 0..4 {
                for xx in 0..4 {
                    s.push(if x >> (xx + 4 * y + 16 * z) & 1 == 1 { 'X' } else { 'o' });
                }
                s.push(' ');
            }
            println!("  z={z}: {s}");
        }
    }
    let (tau, set) = blocking_number();
    println!("blocking number tau (min cells meeting all 76 lines) = {tau}");
    println!("  per layer: {:?}", layer_counts(set));
}
