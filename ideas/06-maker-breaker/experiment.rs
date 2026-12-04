//! Maker–Breaker relaxation.
//!
//! In the relaxed game the defender's lines do not count (it can only block).
//! "X wins the real game" implies "X wins the relaxed game", so a relaxed
//! search that fails proves "X cannot win". How tight is the relaxation and
//! is the relaxed search cheaper?
//!
//! Run: cargo run --release --example maker_breaker

use c43d::ntt::{KeyMode, NormTT};
use c43d::positions::random_position;
use c43d::rng::Rng;
use c43d::solver::{Config, Solver};
use std::time::{Duration, Instant};

fn main() {
    let mut rng = Rng::new(5);
    let real_tt = NormTT::new(1 << 31, KeyMode::Tempo);
    let mb_tt = NormTT::new(1 << 31, KeyMode::Tempo);
    let base = Config { attacker: 0, pairing: true, oddthreat: true, ..Default::default() };
    let mb = Config { maker_breaker: true, ..base };
    println!("stones,positions,x_wins_real,x_wins_mb,gap,nodes_real_nowin,nodes_mb_nowin,nodes_real_win,nodes_mb_win");
    for d in [44u32, 40, 36, 32, 28] {
        let (mut wr, mut wm, mut gap) = (0, 0, 0);
        let (mut n_real_nw, mut n_mb_nw, mut n_real_w, mut n_mb_w) = (0u64, 0u64, 0u64, 0u64);
        let n = 200;
        for _ in 0..n {
            let p = random_position(&mut rng, d);
            let mut s1 = Solver::new(&real_tt, base);
            let r = s1.solve(&p).unwrap();
            let mut s2 = Solver::new(&mb_tt, mb);
            s2.deadline = Some(Instant::now() + Duration::from_secs(20));
            let m = s2.solve(&p);
            let Some(m) = m else { continue };
            assert!(!r || m, "relaxation violated");
            wr += r as u32;
            wm += m as u32;
            if m && !r {
                gap += 1;
            }
            if !m {
                n_real_nw += s1.stats.nodes;
                n_mb_nw += s2.stats.nodes;
            } else if r {
                n_real_w += s1.stats.nodes;
                n_mb_w += s2.stats.nodes;
            }
        }
        println!("{d},{n},{wr},{wm},{gap},{n_real_nw},{n_mb_nw},{n_real_w},{n_mb_w}");
    }
    // the relaxed game from the empty board and from Romen's 9-stone position
    for (name, moves) in [("empty board", ""), ("Romen 9-stone position", "0fc3484b7")] {
        let p = c43d::board::Pos::from_moves(moves).unwrap();
        let mut s = Solver::new(&mb_tt, mb);
        let t = Instant::now();
        s.deadline = Some(t + Duration::from_secs(120));
        let r = s.solve(&p);
        println!(
            "relaxed game, {name}: X wins = {:?} ({} nodes, {:.1}s)",
            r,
            s.stats.nodes,
            t.elapsed().as_secs_f64()
        );
    }
}
