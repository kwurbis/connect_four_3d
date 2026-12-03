//! Idea 32: soundness of the main solver with only some line classes
//! counting. Random positions (stone counts given), both attackers, all
//! static rules on; compared with a plain minimax that reads the active
//! lines directly.
//!
//! Run: check <classes, e.g. vxy> <stone counts, e.g. 44,48> <positions per count>

use c43d::board::{geo, set_active_lines, Pos, LAYER0};
use c43d::ntt::{KeyMode, NormTT};
use c43d::positions::random_position;
use c43d::rng::Rng;
use c43d::solver::{Config, Solver};
use std::collections::HashMap;

/// Plain minimax: 1 X wins, 0 draw, -1 O wins (side to move from parity).
fn brute(x: u64, o: u64, lines: &[u64], memo: &mut HashMap<(u64, u64), i8>) -> i8 {
    if lines.iter().any(|&l| l & x == l) {
        return 1;
    }
    if lines.iter().any(|&l| l & o == l) {
        return -1;
    }
    let occ = x | o;
    let pl = !occ & ((occ << 16) | LAYER0);
    if pl == 0 {
        return 0;
    }
    if let Some(&v) = memo.get(&(x, o)) {
        return v;
    }
    let xt = occ.count_ones() % 2 == 0;
    let mut best = if xt { -1 } else { 1 };
    let mut m = pl;
    while m != 0 {
        let b = m & m.wrapping_neg();
        m &= m - 1;
        let v = if xt { brute(x | b, o, lines, memo) } else { brute(x, o | b, lines, memo) };
        if xt { best = best.max(v) } else { best = best.min(v) }
        if (xt && best == 1) || (!xt && best == -1) {
            break;
        }
    }
    memo.insert((x, o), best);
    best
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    set_active_lines(&a[1]);
    let ks: Vec<u32> = a[2].split(',').map(|x| x.parse().unwrap()).collect();
    let n: usize = a[3].parse().unwrap();
    let act = c43d::board::active_mask();
    let lines: Vec<u64> = geo().lines.iter().enumerate().filter(|&(i, _)| act >> i & 1 == 1).map(|(_, &l)| l).collect();
    println!("classes {}: {} lines", a[1], lines.len());
    let mut rng = Rng::new(7);
    let (mut ok, mut wins) = (0, [0; 3]);
    for &k in &ks {
        for _ in 0..n {
            let p: Pos = random_position(&mut rng, k);
            let v = brute(p.stones[0], p.stones[1], &lines, &mut HashMap::new());
            wins[(v + 1) as usize] += 1;
            for attacker in 0..2 {
                let cfg = Config { attacker, pairing: true, oddthreat: true, oddthreat2: true, xae: true, aftereven: true, twothreats: true, pairs_o: true, ..Default::default() };
                let tt = NormTT::new(16 << 20, KeyMode::Tempo);
                let r = Solver::new(&tt, cfg).solve(&p).unwrap();
                let want = if attacker == 0 { v == 1 } else { v == -1 };
                assert_eq!(r, want, "attacker {attacker}, value {v}\n{}", p.to_string_board());
                ok += 1;
            }
        }
    }
    println!("{ok} searches agree; O wins / draws / X wins: {wins:?}");
}
