//! Symbolic (BDD) analysis of 4x4x4 Connect Four.
//!
//! 1. Validation: forward reachability on 2D w x 4 Connect Four, compared with
//!    the position counts published by Böck (2025).
//! 2. 4x4x4: size of the termination criterion under several column orders.
//! 3. 4x4x4: forward layers (all positions at ply i) as far as feasible.
//! 4. 4x4x4: layered retrograde analysis from the full board backwards.
//!
//! Run: cargo run --release --example bdd -- [validate|terminal|forward N|retro N]

use c43d::bdd::{Bdd, Board, Ref, FALSE, TRUE};
use std::time::Instant;

fn forward(board: &Board, b: &mut Bdd, max_ply: usize, verbose: bool) -> f64 {
    let t0 = board.has_line(b, 0);
    let t1 = board.has_line(b, 1);
    let l0 = board.states(b, 0);
    // roots: [layer, terminal X, terminal O]
    let mut roots: [Ref; 3] = [l0, t0, t1];
    let mut total = 0.0;
    let start = Instant::now();
    for ply in 0..=max_ply.min(4 * board.ncols) {
        let layer = roots[0];
        let n = b.satcount(layer);
        total += n;
        if verbose {
            println!(
                "  ply {ply:2}: positions {n:>24.0}  bdd nodes {:>11}  [{:.0}s]",
                b.size(&[layer]),
                start.elapsed().as_secs_f64()
            );
        }
        if ply == 4 * board.ncols || ply == max_ply {
            break;
        }
        // stop at terminals: the player who made the last move has a line
        // (stones 1, 3, 5, ... are X's, so after `ply` stones X moved last iff ply is odd)
        let t = if ply == 0 { FALSE } else if ply % 2 == 1 { roots[1] } else { roots[2] };
        let nt = b.not(t);
        let live = b.and(layer, nt);
        roots[0] = board.image(b, live, ply % 2);
        if b.needs_gc() {
            b.compact(&mut roots);
        }
    }
    let _ = TRUE;
    total
}

/// Column orders (columns c = x + 4y of the 4x4 grid).
fn orders() -> Vec<(&'static str, Vec<usize>)> {
    let row_major: Vec<usize> = (0..16).collect();
    let snake: Vec<usize> = (0..4).flat_map(|y| (0..4).map(move |x| if y % 2 == 0 { x + 4 * y } else { 3 - x + 4 * y })).collect();
    let mut diag: Vec<usize> = (0..16).collect();
    diag.sort_by_key(|&c| ((c & 3) + (c >> 2), c & 3));
    // centre first, then edges, then corners
    let mut centre_out: Vec<usize> = (0..16).collect();
    centre_out.sort_by_key(|&c| {
        let (x, y) = ((c & 3) as i32, (c >> 2) as i32);
        ((2 * x - 3).abs() + (2 * y - 3).abs(), c as i32)
    });
    // 2x2 blocks
    let blocks: Vec<usize> = [0, 1, 4, 5, 2, 3, 6, 7, 8, 9, 12, 13, 10, 11, 14, 15].to_vec();
    // ring: outer ring clockwise, then inner 2x2
    let ring: Vec<usize> = [0, 1, 2, 3, 7, 11, 15, 14, 13, 12, 8, 4, 5, 6, 10, 9].to_vec();
    vec![
        ("row-major", row_major),
        ("snake", snake),
        ("anti-diagonals", diag),
        ("centre-out", centre_out),
        ("2x2-blocks", blocks),
        ("ring", ring),
    ]
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mode = args.get(1).map(|s| s.as_str()).unwrap_or("validate");
    match mode {
        "validate" => {
            // Böck (2025), Table 1: 4x4 161,029; 5x4 3,945,711; 6x4 94,910,577
            for (w, expect) in [(4usize, 161_029f64), (5, 3_945_711.0), (6, 94_910_577.0)] {
                let board = Board::flat(w);
                let mut b = Bdd::new(board.nvars(), 26, 22);
                let t = Instant::now();
                let total = forward(&board, &mut b, 4 * w, false);
                println!("{w}x4: {total:.0} positions (Böck: {expect:.0}) {} in {:.1}s", if total == expect { "OK" } else { "MISMATCH" }, t.elapsed().as_secs_f64());
            }
        }
        "terminal" => {
            // add the lines of one player one by one (sorted by their extent in
            // the variable order) and record the BDD size until a node limit
            let limit: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(60_000_000);
            for (name, order) in orders() {
                let board = Board::cube(&order);
                let mut b = Bdd::new(board.nvars(), 28, 23);
                let t = Instant::now();
                let mut lines: Vec<&Vec<(usize, usize)>> = board.lines.iter().collect();
                lines.sort_by_key(|l| l.iter().map(|&(c, _)| board.col_pos[c]).max().unwrap());
                let mut roots: [Ref; 1] = [FALSE];
                let mut trace = Vec::new();
                let mut done = 0;
                for (i, l) in lines.iter().enumerate() {
                    let mut t1 = TRUE;
                    for &(c, z) in l.iter() {
                        let x = board.cell_is(&mut b, c, z, 0);
                        t1 = b.and(t1, x);
                    }
                    roots[0] = b.or(roots[0], t1);
                    if b.needs_gc() {
                        b.compact(&mut roots);
                    }
                    if (i + 1) % 8 == 0 || i + 1 == lines.len() {
                        let sz = b.size(&roots);
                        trace.push(format!("{}:{}", i + 1, sz));
                        if sz > limit {
                            break;
                        }
                    }
                    done = i + 1;
                }
                println!("{name:<16} lines added {done:>2}/76  size after k lines: {}  ({:.0}s)", trace.join(" "), t.elapsed().as_secs_f64());
            }
        }
        "forward" => {
            let max: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(10);
            let name = args.get(3).map(|s| s.as_str()).unwrap_or("row-major");
            let order = orders().into_iter().find(|(n, _)| *n == name).unwrap().1;
            let board = Board::cube(&order);
            let mut b = Bdd::new(board.nvars(), 28, 24);
            println!("4x4x4 forward pass, column order {name}");
            let total = forward(&board, &mut b, max, true);
            println!("total positions up to ply {max}: {total:.0}");
        }
        "local" => {
            // symbolic solve of single positions vs. the explicit solver
            use c43d::ntt::{KeyMode, NormTT};
            use c43d::solver::{Config, Solver};
            let order: Vec<usize> = (0..16).collect();
            let board = Board::cube(&order);
            let mut rng = c43d::rng::Rng::new(5);
            println!("stones,value,bdd_s,bdd_peak_nodes,max_layer_nodes,dfs_s,dfs_nodes");
            for stones in [48u32, 44, 40, 36, 34, 32] {
                for _ in 0..3 {
                    let p = c43d::positions::random_position(&mut rng, stones);
                    let t = Instant::now();
                    let mut b = Bdd::new(board.nvars(), 26, 22);
                    let r = board.solve_local(&mut b, p.stones[0], p.stones[1]);
                    let bt = t.elapsed().as_secs_f64();
                    let t = Instant::now();
                    let mut nodes = 0;
                    let mut val = 0;
                    for a in 0..2 {
                        let tt = NormTT::new(1 << 30, KeyMode::Tempo);
                        let cfg = Config { attacker: a, pairing: true, oddthreat: true, oddthreat2: true, xae: true, aftereven: true, ..Default::default() };
                        let mut s = Solver::new(&tt, cfg);
                        let w = s.solve(&p).unwrap();
                        nodes += s.stats.nodes;
                        if w {
                            val = if a == 0 { 1 } else { -1 };
                            break;
                        }
                    }
                    assert_eq!(val, r.value);
                    println!(
                        "{stones},{},{bt:.2},{},{},{:.2},{nodes}",
                        r.value,
                        r.peak_nodes,
                        r.layer_nodes.iter().max().unwrap(),
                        t.elapsed().as_secs_f64()
                    );
                }
            }
        }
        "scale" => {
            // symbolic solve only: how do the BDDs grow with the number of empty cells?
            let order: Vec<usize> = (0..16).collect();
            let board = Board::cube(&order);
            let mut rng = c43d::rng::Rng::new(9);
            println!("stones,value,seconds,peak_nodes,max_layer_nodes,max_layer_positions");
            for stones in [36u32, 34, 32, 30, 28] {
                for _ in 0..2 {
                    let p = c43d::positions::random_position(&mut rng, stones);
                    let t = Instant::now();
                    let mut b = Bdd::new(board.nvars(), 27, 23);
                    let r = board.solve_local(&mut b, p.stones[0], p.stones[1]);
                    println!(
                        "{stones},{},{:.1},{},{},{:.3e}",
                        r.value,
                        t.elapsed().as_secs_f64(),
                        r.peak_nodes,
                        r.layer_nodes.iter().max().unwrap(),
                        r.layer_positions.iter().cloned().fold(0.0, f64::max)
                    );
                }
            }
        }
        _ => eprintln!("unknown mode"),
    }
}
