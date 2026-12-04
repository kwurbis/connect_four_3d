//! Erdős–Selfridge potentials under gravity.
//!
//! Classical theorem (Maker–Breaker, no gravity): with Maker to move, if
//! Phi = sum over Maker's live lines of 2^-(#empty cells) < 1/2, Breaker can
//! prevent every Maker line. With Breaker to move the bound is Phi < 1.
//! Since "X wins the real game" implies "X wins the Maker–Breaker game",
//! the criterion would prove "X cannot win" statically.
//!
//! This experiment (1) looks for counterexamples under gravity, (2) measures
//! how many "X cannot win" positions each static rule would catch.
//!
//! Run: cargo run --release --example erdos_selfridge

use c43d::board::{geo, Pos};
use c43d::ntt::{KeyMode, NormTT};
use c43d::positions::random_position;
use c43d::rng::Rng;
use c43d::solver::{pairing_refutes, Config, Solver};

/// Erdős–Selfridge potential of player `p` (lines without opponent stones).
fn potential(pos: &Pos, p: usize) -> f64 {
    let empty = !pos.occ();
    geo()
        .lines
        .iter()
        .filter(|&&l| l & pos.stones[p ^ 1] == 0)
        .map(|&l| 0.5f64.powi((l & empty).count_ones() as i32))
        .sum()
}

/// Gravity-restricted variant: only count lines whose empty cells can all
/// still be reached (always true) -- kept for comparison with a variant that
/// weights each empty cell by its depth in the column (cells deep in a
/// column need more filler moves first).
fn potential_depth(pos: &Pos, p: usize) -> f64 {
    let occ = pos.occ();
    let empty = !occ;
    geo()
        .lines
        .iter()
        .filter(|&&l| l & pos.stones[p ^ 1] == 0)
        .map(|&l| {
            let mut w = 1.0;
            let mut c = l & empty;
            while c != 0 {
                let cell = c.trailing_zeros() as usize;
                c &= c - 1;
                // number of empty cells below (filler moves needed) + 1
                let col = cell & 15;
                let below = (0..cell >> 4).filter(|z| occ >> (col + 16 * z) & 1 == 0).count();
                w *= 0.5f64.powi(1 + below as i32);
            }
            w
        })
        .sum()
}

fn main() {
    let mut rng = Rng::new(31);
    let tt = NormTT::new(1 << 30, KeyMode::Tempo);
    let n = 4000;
    let mut stats = [[0u32; 6]; 2]; // per side to move: [total, x_cannot_win, es_claims, es_wrong, es_caught, pairing_caught]
    let mut counter = None;
    let mut phi_hist_win = vec![0u32; 12];
    let mut phi_hist_nowin = vec![0u32; 12];
    let mut depth_wrong = 0;
    let mut depth_claims = 0;
    for i in 0..n {
        let d = 28 + (i % 24) as u32;
        let pos = random_position(&mut rng, d);
        let s = pos.side();
        let mut solver = Solver::new(&tt, Config { attacker: 0, pairing: true, oddthreat: true, ..Default::default() });
        let x_wins = solver.solve(&pos).unwrap();
        let phi = potential(&pos, 0);
        let bound = if s == 0 { 0.5 } else { 1.0 };
        let es = phi < bound;
        let pd = potential_depth(&pos, 0);
        if pd < bound {
            depth_claims += 1;
            if x_wins {
                depth_wrong += 1;
            }
        }
        let st = &mut stats[s];
        st[0] += 1;
        let bucket = ((phi.max(1e-9).log2() + 6.0).max(0.0) as usize).min(11);
        if x_wins {
            phi_hist_win[bucket] += 1;
        } else {
            phi_hist_nowin[bucket] += 1;
            st[1] += 1;
        }
        if es {
            st[2] += 1;
            if x_wins {
                st[3] += 1;
                counter.get_or_insert((pos, phi));
            } else {
                st[4] += 1;
            }
        }
        if !x_wins && pairing_refutes(&pos, 0) {
            st[5] += 1;
        }
    }
    for (s, st) in stats.iter().enumerate() {
        println!(
            "{} to move: positions {}, X cannot win {}, ES criterion claims {} (wrong: {}), ES catches {} / pairing catches {}",
            ["X", "O"][s],
            st[0],
            st[1],
            st[2],
            st[3],
            st[4],
            st[5]
        );
    }
    println!("depth-weighted potential: claims {depth_claims}, wrong {depth_wrong}");
    println!("histogram of log2(Phi_X) (buckets from 2^-6 upward):");
    println!("  X wins       {:?}", phi_hist_win);
    println!("  X cannot win {:?}", phi_hist_nowin);
    // targeted counterexample search on many late positions
    let mut claims = 0;
    let mut wrong = 0;
    let (mut flat_claims, mut flat_wrong) = (0, 0);
    for i in 0..300_000u32 {
        let d = 36 + (i % 25);
        let pos = random_position(&mut rng, d);
        let s = pos.side();
        let phi = potential(&pos, 0);
        if phi >= if s == 0 { 0.5 } else { 1.0 } {
            continue;
        }
        claims += 1;
        let mut solver = Solver::new(&tt, Config { attacker: 0, pairing: true, oddthreat: true, ..Default::default() });
        let x_wins = solver.solve(&pos).unwrap();
        if x_wins {
            wrong += 1;
            counter.get_or_insert((pos, phi));
        }
        // sound special case: all relevant cells (empty cells of X-live lines) playable
        let empty = !pos.occ();
        let relevant = geo().lines.iter().filter(|&&l| l & pos.stones[1] == 0).fold(0u64, |a, &l| a | (l & empty));
        if relevant & !pos.playable() == 0 {
            flat_claims += 1;
            if x_wins {
                flat_wrong += 1;
            }
        }
    }
    println!("targeted search (300k late positions): ES claims {claims}, wrong {wrong}");
    println!("  flat-board special case (all relevant cells playable): claims {flat_claims}, wrong {flat_wrong}");
    if let Some((p, phi)) = counter {
        println!("counterexample: Phi_X = {phi:.3} but X wins ({} to move):", ["X", "O"][p.side()]);
        print!("{}", p.to_string_board());
    }
}
