//! Shape of X-win proofs: how is the work split among O's alternatives?
//!
//! For an X-win position, walk down the proof: at X nodes take the cheapest
//! winning move, at O nodes solve every O reply separately (fresh table) and
//! continue with the most expensive one. The ratio sum/max at O nodes is the
//! effective branching factor of the proof at that level.
//!
//! Run: cargo run --release --example proof_shape -- <moves> [min_nodes] [x_budget] [show_stones,...]

use c43d::board::{has_line, Pos};
use c43d::ntt::{KeyMode, NormTT};
use c43d::solver::{Config, Solver};

fn cfg() -> Config {
    Config { attacker: 0, pairing: true, oddthreat: true, oddthreat2: true, xae: true, aftereven: true, twothreats: true, ..Default::default() }
}

fn solve(p: &Pos) -> (bool, u64) {
    let (r, n) = solve_budget(p, 0);
    (r.unwrap(), n)
}

/// Solve with a node budget (0 = none); None if the budget ran out.
fn solve_budget(p: &Pos, budget: u64) -> (Option<bool>, u64) {
    if has_line(p.stones[0]) {
        return (Some(true), 0);
    }
    let tt = NormTT::new(1 << 28, KeyMode::Tempo);
    let mut s = Solver::new(&tt, Config { node_limit: budget, ..cfg() });
    let r = s.solve(p);
    (r, s.stats.nodes)
}

fn cells(m: u64) -> Vec<usize> {
    (0..64).filter(|&i| m >> i & 1 == 1).collect()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut moves = args[1].clone();
    let min_nodes: u64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(100_000);
    let xbudget: u64 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(0);
    let show: Vec<u32> = args.get(4).map(|s| s.split(',').filter_map(|v| v.parse().ok()).collect()).unwrap_or_default();
    let mut p = Pos::from_moves(&moves).unwrap();
    let (r, n) = solve(&p);
    println!("root {moves} X wins: {r}, {n} nodes");
    assert!(r, "need an X-win position");
    loop {
        let kids = cells(p.playable());
        // X nodes: budget per move (losing moves can be very expensive to refute)
        let budget = if p.side() == 0 { xbudget } else { 0 };
        let mut res: Vec<(usize, bool, u64)> = kids.iter().map(|&c| {
            let q = p.play(c);
            let (r, n) = solve_budget(&q, budget);
            (c, r.unwrap_or(false), n)
        }).collect();
        if show.contains(&p.moves) {
            println!("{}", p.to_string_board());
        }
        if p.side() == 0 {
            let best = res.iter().filter(|x| x.1).min_by_key(|x| x.2).copied().unwrap();
            let wins = res.iter().filter(|x| x.1).count();
            println!("{:2} stones X: {} winning moves of {}, cheapest col {:x} ({} nodes)", p.moves, wins, res.len(), best.0 & 15, best.2);
            if best.2 < min_nodes {
                break;
            }
            p = p.play(best.0);
            moves.push(char::from_digit((best.0 & 15) as u32, 16).unwrap());
        } else {
            assert!(res.iter().all(|x| x.1));
            res.sort_by_key(|x| std::cmp::Reverse(x.2));
            let sum: u64 = res.iter().map(|x| x.2).sum();
            let max = res[0].2;
            let costs: Vec<String> = res.iter().map(|x| format!("{:x}:{}", x.0 & 15, x.2)).collect();
            println!("{:2} stones O: sum {sum} max {max} b_eff {:.2}  [{}]", p.moves, sum as f64 / max.max(1) as f64, costs.join(" "));
            if max < min_nodes {
                break;
            }
            p = p.play(res[0].0);
            moves.push(char::from_digit((res[0].0 & 15) as u32, 16).unwrap());
        }
    }
    println!("final line {moves}");
}
