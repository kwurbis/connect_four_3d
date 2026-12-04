//! Idea 32: the full 4x4x4 game with only some line classes counting,
//! solved by the main solver (single thread, all static rules, tempo
//! table). Prints "can X win?", then "can O win?", with nodes and time.
//!
//! Run: lines <classes, e.g. vxy> [seconds per question] [table MB] [moves as hex columns]

use c43d::board::{set_active_lines, Pos};
use c43d::ntt::{KeyMode, NormTT};
use c43d::solver::{Config, Solver};
use std::time::{Duration, Instant};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    set_active_lines(&a[1]);
    let secs: u64 = a.get(2).and_then(|x| x.parse().ok()).unwrap_or(600);
    let mb: usize = a.get(3).and_then(|x| x.parse().ok()).unwrap_or(1024);
    let p = Pos::from_moves(a.get(4).map(|s| s.as_str()).unwrap_or("")).unwrap();
    let nl = c43d::board::active_mask().count_ones();
    print!("{} ({nl} lines) after '{}':", a[1], a.get(4).map(|s| s.as_str()).unwrap_or(""));
    // LINES_ONLY=O: only the question "can O win?"
    let first = if std::env::var("LINES_ONLY").is_ok_and(|v| v == "O") { 1 } else { 0 };
    for attacker in first..2 {
        // LINES_PLAIN=1: no static rules (cross-check)
        let plain = std::env::var("LINES_PLAIN").is_ok_and(|v| v == "1");
        let cfg = if plain { Config { attacker, ..Default::default() } } else { Config { attacker, pairing: true, oddthreat: true, oddthreat2: true, xae: true, aftereven: true, twothreats: true, pairs_o: true, ..Default::default() } };
        let key = if std::env::var("LINES_KEY").is_ok_and(|v| v == "plain") { KeyMode::Plain } else { KeyMode::Tempo };
        let tt = NormTT::new(mb << 20, key);
        let mut s = Solver::new(&tt, cfg);
        s.deadline = Some(Instant::now() + Duration::from_secs(secs));
        let t = Instant::now();
        let r = s.solve(&p);
        let who = ["X", "O"][attacker];
        match r {
            Some(w) => print!(" {who} can win: {w} ({:.2e} nodes, {:.1} s);", s.stats.nodes as f64, t.elapsed().as_secs_f64()),
            None => print!(" {who} can win: ? (aborted after {:.2e} nodes, {:.0} s);", s.stats.nodes as f64, t.elapsed().as_secs_f64()),
        }
        if r == Some(true) {
            break;
        }
    }
    println!();
}
