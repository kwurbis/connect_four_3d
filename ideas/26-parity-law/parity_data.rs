//! Labelled quiet positions for testing parity laws. Games are played by a
//! tactical random player (win if possible, block an opening, never play
//! directly below an opponent threat, otherwise a random move weighted
//! towards the move ordering's choice) up to a target number of stones;
//! positions where a side has a playable threat are skipped ("quiet"). Each
//! position is solved for X with full rules and forcing sequences.
//!
//! Output lines: <64 chars, R = X, G = O, . = empty> <1: X wins, 0: not>
//! Run: cargo run --release --example parity_data -- <stones,...> <per level> <node limit> <seed>

use c43d::board::Pos;
use c43d::ntt::{KeyMode, NormTT};
use c43d::solver::{move_score, Config, Solver};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let levels: Vec<u32> = args[1].split(',').map(|s| s.parse().unwrap()).collect();
    let per: usize = args[2].parse().unwrap();
    let limit: u64 = args[3].parse().unwrap();
    let mut rng = c43d::rng::Rng::new(args[4].parse().unwrap());
    let cfg = Config { attacker: 0, pairing: true, oddthreat: true, oddthreat2: true, xae: true, aftereven: true, twothreats: true, vcf_or: 4, vcf_sib: true, node_limit: limit, ..Default::default() };
    let tt = NormTT::new(512 << 20, KeyMode::Tempo);
    for &at in &levels {
        let (mut got, mut tries) = (0, 0);
        while got < per && tries < per * 50 {
            tries += 1;
            let mut p = Pos::new();
            let mut ok = true;
            while p.moves < at {
                let me = p.side();
                let pl = p.playable();
                if p.threats[me] & pl != 0 || p.threats[me ^ 1] & pl & (p.threats[me ^ 1] & pl).wrapping_sub(1) != 0 {
                    ok = false; // someone wins: game over
                    break;
                }
                let block = p.threats[me ^ 1] & pl;
                let mut c = if block != 0 { block } else { pl & !(p.threats[me ^ 1] >> 16) };
                if c == 0 {
                    ok = false;
                    break;
                }
                // weighted choice: move score + noise
                let mut best = (0u64, 0usize);
                while c != 0 {
                    let m = c.trailing_zeros() as usize;
                    c &= c - 1;
                    let w = move_score(&p, m, pl) as u64 * 4 + rng.below(400);
                    if w >= best.0 {
                        best = (w, m);
                    }
                }
                p = p.play(best.1);
            }
            if !ok || p.moves != at || p.side() != 0 {
                continue;
            }
            let pl = p.playable();
            if (p.threats[0] | p.threats[1]) & pl != 0 {
                continue; // not quiet
            }
            let mut s = Solver::new(&tt, cfg);
            let Some(r) = s.solve(&p) else { continue };
            got += 1;
            let b: String = (0..64).map(|i| if p.stones[0] >> i & 1 == 1 { 'R' } else if p.stones[1] >> i & 1 == 1 { 'G' } else { '.' }).collect();
            println!("{b} {}", r as u8);
        }
        eprintln!("{at} stones: {got} positions ({tries} games)");
    }
}
