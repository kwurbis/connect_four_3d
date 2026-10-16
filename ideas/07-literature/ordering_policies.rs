//! Offline evaluation of move-ordering policies at X-to-move nodes.
//!
//! For random positions (X to move, X wins) every root move is solved
//! separately; we record features, result and cost (nodes). A policy orders
//! the moves; its cost is the sum of the costs of all moves tried until (and
//! including) the first winning one. Compared with the oracle (cheapest win).
//!
//! Run: cargo run --release --example ordering_policies

use c43d::board::{bit, Pos};
use c43d::ntt::{KeyMode, NormTT};
use c43d::positions::random_position;
use c43d::rng::Rng;
use c43d::solver::{move_score, move_score_parity, Config, Solver};

#[derive(Clone, Debug)]
struct MoveRec {
    score: u32,
    score_parity: u32,
    /// X threats (anywhere) after the move
    threats: u32,
    /// X threats on layer 2 with an empty cell below ("odd threats")
    odd_threats: u32,
    /// O replies that do not lose at once (O's mobility) after the move
    o_mobility: u32,
    /// the move creates an immediate opening for X (forcing)
    forcing: bool,
    z: u32,
    win: bool,
    cost: u64,
}

fn features(p: &Pos, cell: usize) -> MoveRec {
    let pl = p.playable();
    let q = p.play(cell);
    let xt = q.threats[0];
    let qpl = q.playable();
    let odd = xt & 0x0000_FFFF_0000_0000 & !(q.occ() << 16) & !qpl;
    // O replies not losing immediately: if X has an opening O must block it
    let x_open = xt & qpl;
    let o_mob = if x_open.count_ones() >= 2 {
        0
    } else if x_open != 0 {
        1
    } else {
        (qpl & !(xt >> 16)).count_ones()
    };
    MoveRec {
        score: move_score(p, cell, pl),
        score_parity: move_score_parity(p, cell, pl),
        threats: xt.count_ones(),
        odd_threats: odd.count_ones(),
        o_mobility: o_mob,
        forcing: x_open != 0,
        z: (cell >> 4) as u32,
        win: false,
        cost: 0,
    }
}

fn policy_cost(moves: &[MoveRec], key: impl Fn(&MoveRec) -> i64) -> u64 {
    let mut idx: Vec<usize> = (0..moves.len()).collect();
    idx.sort_by_key(|&i| std::cmp::Reverse(key(&moves[i])));
    let mut c = 0;
    for i in idx {
        c += moves[i].cost;
        if moves[i].win {
            break;
        }
    }
    c
}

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
    let mut rng = Rng::new(77);
    let mut data: Vec<Vec<MoveRec>> = Vec::new();
    let target: usize = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(150);
    while data.len() < target {
        let d = 26 + 2 * rng.below(2) as u32;
        let p = random_position(&mut rng, d);
        let pl = p.playable();
        if p.threats[0] & pl != 0 || p.threats[1] & pl != 0 {
            continue; // trivial roots
        }
        let mask = pl & !(p.threats[1] >> 16);
        if mask.count_ones() < 4 {
            continue;
        }
        let mut recs = Vec::new();
        let mut any_win = false;
        let mut ok = true;
        for cell in (0..64).filter(|&c| mask & bit(c) != 0) {
            let mut r = features(&p, cell);
            let tt = NormTT::new(1 << 28, KeyMode::Tempo);
            let mut s = Solver::new(&tt, cfg);
            s.deadline = Some(std::time::Instant::now() + std::time::Duration::from_secs(20));
            match s.solve(&p.play(cell)) {
                Some(w) => {
                    r.win = w;
                    any_win |= w;
                }
                None => ok = false,
            }
            r.cost = s.stats.nodes;
            recs.push(r);
        }
        // keep positions with at least one win and at least one losing move
        if ok && any_win && recs.iter().any(|r| !r.win) {
            data.push(recs);
        }
    }
    let policies: Vec<(&str, Box<dyn Fn(&MoveRec) -> i64>)> = vec![
        ("heuristic (Romen)", Box::new(|r: &MoveRec| r.score as i64)),
        ("parity-aware heuristic", Box::new(|r: &MoveRec| r.score_parity as i64)),
        ("min O mobility, then heuristic", Box::new(|r: &MoveRec| -(r.o_mobility as i64) * 100_000 + r.score as i64)),
        ("most odd threats, then heuristic", Box::new(|r: &MoveRec| r.odd_threats as i64 * 100_000 + r.score as i64)),
        ("most threats, then heuristic", Box::new(|r: &MoveRec| r.threats as i64 * 100_000 + r.score as i64)),
        ("forcing first, then odd threats, then heuristic", Box::new(|r: &MoveRec| {
            (r.forcing as i64) * 10_000_000 + r.odd_threats as i64 * 100_000 + r.score as i64
        })),
        ("low cells first, then heuristic", Box::new(|r: &MoveRec| -(r.z as i64) * 100_000 + r.score as i64)),
    ];
    let oracle: u64 = data.iter().map(|m| m.iter().filter(|r| r.win).map(|r| r.cost).min().unwrap()).sum();
    let worst_first_win: u64 = data.iter().map(|m| m.iter().filter(|r| r.win).map(|r| r.cost).max().unwrap()).sum();
    println!("positions: {} (X to move, 26/28 stones, X wins, not all moves win)", data.len());
    println!("oracle (cheapest winning move only): {oracle}");
    println!("most expensive winning move only:    {worst_first_win}");
    for (name, f) in &policies {
        let c: u64 = data.iter().map(|m| policy_cost(m, f)).sum();
        println!("{name:<50} {c:>14}  ({:.2}x oracle)", c as f64 / oracle as f64);
    }
}
