//! Which X moves win in the middle game? Samples the X-win positions a proof
//! has to search (O to move), plays every O reply, and solves every X move
//! of the resulting positions. Each winning move is classified:
//!
//! * follow: on top of O's last move;
//! * forcing: creates a playable X opening;
//! * threat: creates a new X threat that is not yet playable (odd: at
//!   z = 2, the height X claims by zugzwang; even: z = 1 or 3);
//! * other.
//!
//! Run: cargo run --release --example xmoves -- <moves> <stones,...> [positions]

use c43d::board::Pos;
use c43d::ntt::{KeyMode, NormTT};
use c43d::solver::{Config, Solver};

const ODD: u64 = 0x0000_FFFF_0000_0000; // z = 2

fn class(p: &Pos, m: usize, last: usize) -> usize {
    if m == last + 16 {
        return 0;
    }
    let q = p.play(m);
    let new = q.threats[0] & !p.threats[0];
    if new & q.playable() != 0 {
        1
    } else if new & ODD != 0 {
        2
    } else if new != 0 {
        3
    } else {
        4
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let p = Pos::from_moves(&args[1]).unwrap();
    let stones: Vec<u32> = args[2].split(',').map(|s| s.parse().unwrap()).collect();
    let npos: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(60);
    let cfg = Config { attacker: 0, pairing: true, oddthreat: true, oddthreat2: true, xae: true, aftereven: true, twothreats: true, ..Default::default() };
    let names = ["follow", "forcing", "odd threat", "even threat", "other"];
    println!("{}: X-to-move positions after each O reply in sampled X-win positions", args[1]);
    for &at in &stones {
        let tt = NormTT::new(1 << 28, KeyMode::Tempo);
        let mut s = Solver::new(&tt, cfg);
        s.sample_moves = at;
        s.solve(&p).unwrap();
        let all: Vec<Pos> = s.samples.iter().filter(|x| x.1 && x.0.side() == 1).map(|x| x.0).collect();
        let step = (all.len() / npos).max(1);
        // per class: moves available, moves winning; positions where the class
        // contains a winning move; positions where it is the only winning class
        let mut avail = [0u64; 5];
        let mut win = [0u64; 5];
        let mut has = [0u64; 5];
        let mut only = [0u64; 5];
        let (mut npositions, mut nwin, mut nsafe, mut forced) = (0u64, 0u64, 0u64, 0u64);
        for q in all.iter().step_by(step).take(npos) {
            let pl = q.playable();
            let mut c = pl & !(q.threats[0] >> 16);
            while c != 0 {
                let o = c.trailing_zeros() as usize;
                c &= c - 1;
                let x = q.play(o);
                let xpl = x.playable();
                if x.threats[0] & xpl != 0 || x.threats[1] & xpl != 0 {
                    forced += 1; // X wins at once or must block: no choice
                    continue;
                }
                npositions += 1;
                let mut cls_win = [false; 5];
                let mut sm = xpl & !(x.threats[1] >> 16);
                while sm != 0 {
                    let m = sm.trailing_zeros() as usize;
                    sm &= sm - 1;
                    nsafe += 1;
                    let k = class(&x, m, o);
                    avail[k] += 1;
                    let mut s = Solver::new(&tt, cfg);
                    if s.solve(&x.play(m)).unwrap() {
                        win[k] += 1;
                        nwin += 1;
                        cls_win[k] = true;
                    }
                }
                for k in 0..5 {
                    if cls_win[k] {
                        has[k] += 1;
                        if cls_win.iter().filter(|&&b| b).count() == 1 {
                            only[k] += 1;
                        }
                    }
                }
            }
        }
        println!("\n{at} stones + O reply: {npositions} X choices ({forced} forced replies skipped); {:.1} safe moves, {:.1} winning per position", nsafe as f64 / npositions as f64, nwin as f64 / npositions as f64);
        println!("  class        moves/pos  win rate  positions where it has a winner  ... the only winning class");
        for k in 0..5 {
            println!(
                "  {:12} {:8.2}  {:7.1}%  {:30.1}%  {:6.1}%",
                names[k],
                avail[k] as f64 / npositions as f64,
                100.0 * win[k] as f64 / avail[k].max(1) as f64,
                100.0 * has[k] as f64 / npositions as f64,
                100.0 * only[k] as f64 / npositions as f64
            );
        }
    }
}
