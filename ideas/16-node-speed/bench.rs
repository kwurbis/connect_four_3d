//! Microbenchmark of the per-node bit kernels: scalar group loops against
//! 16-lane versions written for auto-vectorization.
use c43d::board::{has_line, GROUPS};
use c43d::ntt::live_cells;
use std::hint::black_box;
use std::time::Instant;

const fn lanes() -> ([u64; 16], [u64; 16]) {
    let mut b = [0u64; 16];
    let mut s = [1u64; 16];
    let mut i = 0;
    while i < 13 {
        b[i] = GROUPS[i].0;
        s[i] = GROUPS[i].1 as u64;
        i += 1;
    }
    (b, s)
}
const L: ([u64; 16], [u64; 16]) = lanes();

#[inline(never)]
fn has_line16(b: u64) -> bool {
    let mut acc = 0u64;
    for i in 0..16 {
        let s = L.1[i];
        acc |= b & (b >> s) & (b >> (2 * s)) & (b >> (3 * s)) & L.0[i];
    }
    acc != 0
}

#[inline(never)]
fn live16(x: u64, o: u64) -> u64 {
    let mut r = [0u64; 16];
    for i in 0..16 {
        let (base, s) = (L.0[i], L.1[i]);
        let hx = (x | (x >> s) | (x >> (2 * s)) | (x >> (3 * s))) & base;
        let ho = (o | (o >> s) | (o >> (2 * s)) | (o >> (3 * s))) & base;
        let alive = base & !(hx & ho);
        r[i] = alive | (alive << s) | (alive << (2 * s)) | (alive << (3 * s));
    }
    r.iter().fold(0, |a, &v| a | v)
}

#[inline(never)]
fn has_line_old(b: u64) -> bool {
    has_line(b)
}
#[inline(never)]
fn live_old(x: u64, o: u64) -> u64 {
    live_cells(x, o)
}

fn main() {
    let mut rng = c43d::rng::Rng::new(1);
    let ps: Vec<(u64, u64)> = (0..1 << 16).map(|i| {
        let p = c43d::positions::random_position(&mut rng, 30 + (i % 25) as u32);
        (p.stones[0], p.stones[1])
    }).collect();
    for &(x, o) in &ps {
        assert_eq!(has_line16(x), has_line_old(x));
        assert_eq!(has_line16(x | !(x | o)), has_line_old(x | !(x | o)));
        assert_eq!(live16(x, o), live_old(x, o));
        assert_eq!(c43d::board::threat_cells(x), c43d::board::threat_cells_scalar(x));
        assert_eq!(c43d::board::threat_cells(o), c43d::board::threat_cells_scalar(o));
    }
    for round in 0..3 {
        let t = Instant::now();
        let mut a = 0u64;
        for _ in 0..200 { for &(x, o) in &ps { a += has_line_old(black_box(x | !(x | o))) as u64; } }
        let t1 = t.elapsed().as_secs_f64();
        let t = Instant::now();
        for _ in 0..200 { for &(x, o) in &ps { a += has_line16(black_box(x | !(x | o))) as u64; } }
        let t2 = t.elapsed().as_secs_f64();
        let t = Instant::now();
        for _ in 0..200 { for &(x, o) in &ps { a ^= live_old(black_box(x), o); } }
        let t3 = t.elapsed().as_secs_f64();
        let t = Instant::now();
        for _ in 0..200 { for &(x, o) in &ps { a ^= live16(black_box(x), o); } }
        let t4 = t.elapsed().as_secs_f64();
        let n = 200.0 * ps.len() as f64;
        let t = Instant::now();
        for _ in 0..200 { for &(x, _) in &ps { a ^= c43d::board::threat_cells_scalar(black_box(x)); } }
        let t5 = t.elapsed().as_secs_f64();
        let t = Instant::now();
        for _ in 0..200 { for &(x, _) in &ps { a ^= c43d::board::threat_cells(black_box(x)); } }
        let t6 = t.elapsed().as_secs_f64();
        let t = Instant::now();
        for _ in 0..200 { for &(x, o) in &ps { a ^= c43d::board::lines_within_scalar(black_box(!o)) as u64; } }
        let t9 = t.elapsed().as_secs_f64();
        let t = Instant::now();
        for _ in 0..200 { for &(x, o) in &ps { a ^= c43d::board::lines_within(black_box(!o)) as u64 ^ x; } }
        let t10 = t.elapsed().as_secs_f64();
        println!("         lines_within {:.2} ns -> {:.2} ns", t9 / n * 1e9, t10 / n * 1e9);
        println!("         threat_cells {:.2} ns -> {:.2} ns", t5 / n * 1e9, t6 / n * 1e9);
        println!("round {round}: has_line {:.2} ns -> {:.2} ns | live_cells {:.2} ns -> {:.2} ns  ({a})", t1 / n * 1e9, t2 / n * 1e9, t3 / n * 1e9, t4 / n * 1e9);
    }
}
