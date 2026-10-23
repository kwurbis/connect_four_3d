//! Which winning X move has the cheapest proof? Samples X-to-move positions
//! that a proof had to search (X wins), solves every safe X move with a fresh
//! table and records its result, its cost (nodes) and cheap features.
//!
//! Output, one line per move:
//! pos_id stones cell result nodes score forcing o_replies x_threats new_z2
//! o_threats z rule probe x_two o_live o_two
//!
//! Run: cargo run --release --example movecost -- <moves> <stones,...> <positions per level> <budget> [threads] [min subtree size]

use c43d::board::{geo, lines_within, Pos};
use c43d::ntt::{KeyMode, NormTT};
use c43d::solver::{move_score, odd_threat2_wins, two_odd_threats_wins, Config, Solver};

fn cfg(limit: u64) -> Config {
    Config { attacker: 0, pairing: true, oddthreat: true, oddthreat2: true, xae: true, aftereven: true, twothreats: true, node_limit: limit, ..Default::default() }
}

fn count_lines(own: u64, opp: u64, min: u32) -> u32 {
    let mut ls = lines_within(!opp);
    let mut n = 0;
    while ls != 0 {
        let l = geo().lines[ls.trailing_zeros() as usize];
        ls &= ls - 1;
        if (l & own).count_ones() >= min {
            n += 1;
        }
    }
    n
}

fn features(p: &Pos, m: usize) -> Vec<f64> {
    let pl = p.playable();
    let q = p.play(m);
    let qpl = q.playable();
    let forcing = (q.threats[0] & qpl != 0) as u32;
    let o_replies = if forcing == 1 { 1 } else { (qpl & !(q.threats[0] >> 16)).count_ones() };
    let new_z2 = ((q.threats[0] & !p.threats[0]) >> 32 & 0xFFFF).count_ones();
    let rule = (odd_threat2_wins(&q, true) || two_odd_threats_wins(&q)) as u32;
    // shallow probe: solved within 1,000 nodes?
    let tt = NormTT::new(1 << 16, KeyMode::Tempo);
    let mut s = Solver::new(&tt, cfg(1000));
    let probe = match s.solve(&q) {
        Some(true) => 2,
        Some(false) => 0,
        None => 1,
    };
    vec![
        move_score(p, m, pl) as f64,
        forcing as f64,
        o_replies as f64,
        q.threats[0].count_ones() as f64,
        new_z2 as f64,
        q.threats[1].count_ones() as f64,
        (m / 16) as f64,
        rule as f64,
        probe as f64,
        count_lines(q.stones[0], q.stones[1], 2) as f64,
        count_lines(q.stones[1], q.stones[0], 0) as f64,
        count_lines(q.stones[1], q.stones[0], 2) as f64,
    ]
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let p = Pos::from_moves(&args[1]).unwrap();
    let stones: Vec<u32> = args[2].split(',').map(|s| s.parse().unwrap()).collect();
    let per: usize = args[3].parse().unwrap();
    let budget: u64 = args[4].parse().unwrap();
    let threads: usize = args.get(5).and_then(|s| s.parse().ok()).unwrap_or(2);
    let min_cost: u64 = args.get(6).and_then(|s| s.parse().ok()).unwrap_or(100);
    let mut jobs: Vec<(usize, Pos)> = Vec::new();
    for &at in &stones {
        let tt = NormTT::new(1 << 27, KeyMode::Tempo);
        // sampling run: completed subtrees only, so an abort is harmless
        let mut s = Solver::new(&tt, cfg(300_000_000));
        s.sample_moves = at;
        let _ = s.solve(&p);
        let all: Vec<Pos> = s.samples.iter().filter(|x| x.1 && x.0.side() == 0 && x.2 >= min_cost).map(|x| x.0).collect();
        let step = (all.len() / per).max(1);
        for q in all.iter().step_by(step).take(per) {
            jobs.push((jobs.len(), *q));
        }
    }
    eprintln!("{} positions", jobs.len());
    let jobs = std::sync::Mutex::new(jobs);
    std::thread::scope(|sc| {
        for _ in 0..threads {
            sc.spawn(|| {
                loop {
                    let Some((id, q)) = jobs.lock().unwrap().pop() else { break };
                    let pl = q.playable();
                    let mut c = pl & !(q.threats[1] >> 16);
                    let mut out = String::new();
                    while c != 0 {
                        let m = c.trailing_zeros() as usize;
                        c &= c - 1;
                        let tt = NormTT::new(1 << 26, KeyMode::Tempo);
                        let mut s = Solver::new(&tt, cfg(budget));
                        let r = match s.solve(&q.play(m)) {
                            Some(true) => 1,
                            Some(false) => 0,
                            None => 2,
                        };
                        let f: Vec<String> = features(&q, m).iter().map(|x| format!("{x}")).collect();
                        out += &format!("{id} {} {m} {r} {} {}\n", q.moves, s.stats.nodes, f.join(" "));
                    }
                    print!("{out}");
                }
            });
        }
    });
}
