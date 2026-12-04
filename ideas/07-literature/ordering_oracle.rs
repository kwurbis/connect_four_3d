//! Headroom of move ordering (motivated by learned policies in Hex solvers,
//! e.g. FDFPN-CNN). For root positions where X (to move) wins: how many nodes
//! does the proof need when X's first root move is chosen by the heuristic,
//! versus the cheapest winning move (oracle)?
//!
//! Run: cargo run --release --example ordering_oracle

use c43d::board::{bit, Pos};
use c43d::ntt::{KeyMode, NormTT};
use c43d::solver::{move_score, Config, Solver};

fn main() {
    let cfg = Config {
        attacker: 0,
        pairing: true,
        oddthreat: true,
        oddthreat2: true,
        xae: true,
        aftereven: true,
        ..Default::default()
    };
    let suite = std::fs::read_to_string("suites/hard.txt").unwrap();
    println!("position,moves_tried,heuristic_first_move_cost,heuristic_total,oracle_cheapest_win,winning_moves");
    for line in suite.lines() {
        let m = line.split_whitespace().next().unwrap();
        let p = Pos::from_moves(m).unwrap();
        if p.side() != 0 {
            continue;
        }
        // root move list in heuristic order (as the solver would try it)
        let pl = p.playable();
        let mask = pl & !(p.threats[1] >> 16);
        let mask = if mask == 0 { pl } else { mask };
        let mut cand: Vec<(u32, usize)> = (0..64).filter(|&c| mask & bit(c) != 0).map(|c| (move_score(&p, c, pl), c)).collect();
        cand.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        let mut costs = Vec::new();
        for &(_, c) in &cand {
            let tt = NormTT::new(1 << 31, KeyMode::Tempo);
            let mut s = Solver::new(&tt, cfg);
            s.deadline = Some(std::time::Instant::now() + std::time::Duration::from_secs(60));
            let r = s.solve(&p.play(c));
            costs.push((c, r, s.stats.nodes));
        }
        // heuristic: cost of failed moves before the first win + the first win
        let mut total = 0u64;
        let mut first_win = 0u64;
        for &(_, r, n) in &costs {
            total += n;
            if r == Some(true) {
                first_win = n;
                break;
            }
        }
        let wins: Vec<u64> = costs.iter().filter(|x| x.1 == Some(true)).map(|x| x.2).collect();
        let oracle = wins.iter().min().copied().unwrap_or(0);
        println!("{m},{},{first_win},{total},{oracle},{}", costs.len(), wins.len());
    }
}
