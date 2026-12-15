//! Idea 46: how early can X force four in a row? For positions that X wins,
//! the smallest depth bound D such that X completes a line against every
//! defence before the search passes D stones (the line itself is stone D+1
//! or D+2: immediate wins and double threats are seen one or two stones
//! below the bound). O delays as long as it can, X wins as fast as it can.
//! Only rules that show "X cannot win" are used (they stay sound under a
//! depth bound); the zugzwang rules for X and the forcing searches are off.
//! Usage: winlen LIMIT POSITION...   (one line per position)
use c43d::board::Pos;
use c43d::ntt::{KeyMode, NormTT};
use c43d::solver::{Config, Solver};

fn bounded(p: &Pos, d: u32, limit: u64) -> (Option<bool>, u64) {
    let cfg = Config { attacker: 0, pairing: true, xae: true, aftereven: true, prefetch: true, depth_limit: d, node_limit: limit, ..Default::default() };
    let tt = NormTT::new(64 << 20, KeyMode::Tempo);
    let mut s = Solver::new(&tt, cfg);
    let r = s.solve(p);
    (r, s.stats.nodes)
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let limit: u64 = a[1].parse().unwrap();
    for ms in &a[2..] {
        let p = Pos::from_moves(ms).unwrap();
        // binary search the smallest D in [moves, 64] with a forced win
        let (mut lo, mut hi) = (p.moves, 64u32);
        let mut nodes = 0;
        let mut open = false;
        // hi = 64 means "no bound": confirm the win itself
        while lo < hi {
            let mid = (lo + hi) / 2;
            let (r, n) = bounded(&p, mid, limit);
            nodes += n;
            match r {
                Some(true) => hi = mid,
                Some(false) => lo = mid + 1,
                None => {
                    // left open by the bound, or out of nodes: then the
                    // result is only an upper bound
                    if n > limit {
                        open = true;
                    }
                    lo = mid + 1;
                }
            }
        }
        println!("{ms} stones {} bound {} {} nodes {nodes}", p.moves, lo, if open { "upper-bound" } else { "exact" });
    }
}
