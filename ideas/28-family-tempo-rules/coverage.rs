//! Idea 28, step 1: how much of the game family do the main solver's
//! parity rules settle, and are they ever wrong there?
//!
//! A family position (stones only in the allowed columns) is embedded in the
//! full 4x4x4 board by filling every other column completely with "filler"
//! stones, coloured so that every line that leaves the allowed columns holds
//! stones of both colours (dead for both sides). Filled columns have no free
//! cells, so parity and playability are unchanged, and the main solver's rule
//! functions see exactly the family's lines.
//!
//! Positions: tactical random play (win, block, never below an opponent
//! threat, otherwise random weighted by move score) up to k stones, kept
//! only if quiet (no playable threat for either side). Exact value from the
//! family solver (idea 27). Output: one line per position for later analysis
//! and a summary per k.
//!
//! Run: cargo run --release --example coverage -- <columns> <k list, e.g. 8,12,16> <positions per k> [table MB] [seed]

#[path = "../27-game-family/family.rs"]
#[allow(dead_code)]
mod family;

use c43d::allis;
use c43d::board::{geo, Pos};
use c43d::ntt::{KeyMode, NormTT};
use c43d::rng::Rng;
use c43d::solver::{claimeven_refutes, es_flat_refutes, odd_threat2_wins, odd_threat_wins, pairing2_refutes, pairing_ae_refutes, pairing_refutes, two_odd_threats_wins};
use family::{Game, Solver};
use c43d::board::rep;

const ODD_LAYERS: u64 = 0xFFFF_0000_FFFF_0000;

/// The cells the defender O surely gets under the pairing strategy of
/// `pairing_refutes`: the upper cell of each follow-up pair in columns with
/// an even number of empty cells.
fn pairing_guard(pos: &Pos) -> u64 {
    let occ = pos.occ();
    let odd = (occ ^ (occ >> 16) ^ (occ >> 32) ^ (occ >> 48)) & 0xFFFF;
    !occ & ODD_LAYERS & rep(!odd & 0xFFFF)
}

/// Filler colouring of the cells outside `mask`: every line that is not
/// entirely inside `mask` gets cells of both colours. WalkSAT with restarts.
fn filler(mask: u64, rng: &mut Rng) -> Option<(u64, u64)> {
    let outside = !mask;
    let edges: Vec<u64> = geo().lines.iter().map(|&l| l & outside).filter(|&f| f != 0).collect();
    assert!(edges.iter().all(|f| f.count_ones() >= 2), "a line has a single cell outside the board");
    for _ in 0..20 {
        let mut x = rng.next() & outside;
        for _ in 0..100_000 {
            let bad: Vec<u64> = edges.iter().copied().filter(|&f| f & x == 0 || f & !x == 0).collect();
            if bad.is_empty() {
                return Some((x, outside & !x));
            }
            let f = bad[rng.below(bad.len() as u64) as usize];
            let cells: Vec<usize> = (0..64).filter(|&i| f >> i & 1 == 1).collect();
            let i = cells[rng.below(cells.len() as u64) as usize];
            x ^= 1 << i;
        }
    }
    None
}

/// Tactical random play on the family board up to `k` stones. None if the
/// game ended or the position is not quiet.
fn playout(g: &Game, k: u32, rng: &mut Rng) -> Option<[u64; 2]> {
    let mut s = [0u64; 2];
    let mut p = 0;
    for _ in 0..k {
        let occ = s[0] | s[1];
        let pl = g.playable(occ);
        let q = p ^ 1;
        if g.threats(s[p], s[q]) & pl != 0 {
            return None; // p would win
        }
        let tq = g.threats(s[q], s[p]) & !occ;
        let open = tq & pl;
        let cell = if open != 0 {
            if open & (open - 1) != 0 {
                return None;
            }
            open.trailing_zeros() as usize
        } else {
            let safe = pl & !(tq >> 16);
            let cand = if safe != 0 { safe } else { pl };
            let mut mv: Vec<(u64, usize)> = Vec::new();
            let mut c = cand;
            while c != 0 {
                let i = c.trailing_zeros() as usize;
                c &= c - 1;
                mv.push((1 + g.move_score(s[p], s[q], i) as u64, i));
            }
            let tot: u64 = mv.iter().map(|m| m.0).sum();
            let mut r = rng.below(tot);
            let mut pick = mv[0].1;
            for &(w, i) in &mv {
                if r < w {
                    pick = i;
                    break;
                }
                r -= w;
            }
            pick
        };
        s[p] |= 1 << cell;
        p = q;
    }
    let occ = s[0] | s[1];
    let pl = g.playable(occ);
    if pl == 0 || (g.threats(s[0], s[1]) | g.threats(s[1], s[0])) & pl != 0 {
        return None;
    }
    Some(s)
}

const RULES: [&str; 13] = [
    "claimeven", "pairing", "pairing+ae", "pairing2", "allis-def", "es-flat", // X cannot win (X to move)
    "oddthreat", "oddthreat2", "oddthreat2+xae", "two-odd", "allis-odd", // X wins (O to move)
    "claimeven-O", "pairing-O", // O wins (X to move): X refuted and O completes a line on its follow-up cells
];

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let cols: Vec<usize> = a[1].chars().map(|c| c.to_digit(16).unwrap() as usize).collect();
    let ks: Vec<u32> = a[2].split(',').map(|x| x.parse().unwrap()).collect();
    let per_k: usize = a[3].parse().unwrap();
    let mb: usize = a.get(4).and_then(|x| x.parse().ok()).unwrap_or(512);
    let seed: u64 = a.get(5).and_then(|x| x.parse().ok()).unwrap_or(1);
    let g = Game::new(&cols);
    let mut rng = Rng::new(seed);
    // two-coloured filler (all outside lines dead for both sides) if one
    // exists; for T, triangle and U none does (exact search), and the rules
    // that look at the lines of both sides are skipped there
    let two = filler(g.mask, &mut rng);
    let out = !g.mask;
    let fam_line = |b: u64| g.lines.iter().any(|&l| l & b == l);
    let mut solvers: Vec<Solver> = (0..2)
        .map(|attacker| {
            let mut tt = NormTT::new(mb << 20, KeyMode::Plain);
            tt.sym_max = 0;
            Solver { g: &g, tt, attacker, nodes: 0, ckpt: None, pass: [0, 0], zz_only: false }
        })
        .collect();
    println!("# columns {} ({} cells, {} lines), two-coloured filler: {:?}", a[1], g.mask.count_ones(), g.lines.len(), two.map(|(x, o)| format!("x={x:016x} o={o:016x}")));
    println!("# pos <k> <x> <o> <value> <rules fired> <zlaw>");
    for &k in &ks {
        let p = (k & 1) as usize;
        // value counts [X wins, draw, O wins]; per rule: fired, wrong
        let mut val = [0usize; 3];
        let mut fired = [0usize; RULES.len()];
        let mut wrong = [0usize; RULES.len()];
        let mut zl = [[0usize; 2]; 2]; // [predicted X wins][X really wins]
        let mut ow_any = 0usize;
        let mut any = [0usize; 2]; // settled by some rule: X to move (X cannot win) / O to move (X wins)
        let t = std::time::Instant::now();
        let mut n = 0;
        let mut seen = std::collections::HashSet::new();
        let mut tries = 0u64;
        while n < per_k && tries < 2000 * per_k as u64 {
            tries += 1;
            let Some(s) = playout(&g, k, &mut rng) else { continue };
            if !seen.insert(g.canon(s)) {
                continue;
            }
            n += 1;
            let xw = solvers[0].search(s, p);
            let ow = !xw && solvers[1].search(s, p);
            let v = if xw { 0 } else if ow { 2 } else { 1 };
            val[v] += 1;
            let occ = s[0] | s[1];
            let th = [g.threats(s[0], s[1]) & !occ, g.threats(s[1], s[0]) & !occ];
            let mv = occ.count_ones() + out.count_ones();
            // outside filled with O: X's lines are exactly the family's
            let pox = Pos { stones: [s[0], s[1] | out], threats: th, moves: mv };
            // outside filled with X: O's lines are exactly the family's
            let pxo = Pos { stones: [s[0] | out, s[1]], threats: th, moves: mv };
            let p2 = two.map(|(fx, fo)| {
                let q = Pos::from_stones(s[0] | fx, s[1] | fo);
                assert_eq!(q.threats, th, "filler changes threats");
                q
            });
            assert_eq!(pox.side(), p);
            let both = |f: &dyn Fn(&Pos) -> bool| p2.as_ref().is_some_and(f);
            let r: [bool; RULES.len()] = if p == 0 {
                [
                    claimeven_refutes(&pox, 0),
                    pairing_refutes(&pox, 0),
                    both(&|q| pairing_ae_refutes(q, 0)),
                    pairing2_refutes(&pox, 0, 2),
                    both(&|q| allis::defender_holds(q)),
                    es_flat_refutes(&pox, 0),
                    false, false, false, false, false,
                    claimeven_refutes(&pox, 0) && fam_line(s[1] | (!occ & g.mask & ODD_LAYERS)),
                    pairing_refutes(&pox, 0) && fam_line(s[1] | (pairing_guard(&pox) & g.mask)),
                ]
            } else {
                [
                    false, false, false, false, false,
                    es_flat_refutes(&pox, 0),
                    odd_threat_wins(&pxo),
                    odd_threat2_wins(&pxo, false),
                    both(&|q| odd_threat2_wins(q, true)),
                    both(&|q| two_odd_threats_wins(q)),
                    both(&|q| allis::odd_threat_holds(q)),
                    false, false,
                ]
            };
            let mut names = Vec::new();
            for (i, &f) in r.iter().enumerate() {
                if f {
                    fired[i] += 1;
                    names.push(RULES[i]);
                    // rules 0..6: "X cannot win"; 6..11: "X wins"; 11..: "O wins"
                    if (i < 6 && xw) || ((6..11).contains(&i) && !xw) || (i >= 11 && !ow) {
                        wrong[i] += 1;
                    }
                }
            }
            if r[11..].iter().any(|&f| f) && ow {
                ow_any += 1;
            }
            if r[..6].iter().any(|&f| f) && !xw {
                any[0] += 1;
            }
            if r[6..11].iter().any(|&f| f) && xw {
                any[1] += 1;
            }
            let z = if p == 0 { c43d::zlaw::predict_x_wins(&pox) } else { None };
            if let Some(zx) = z {
                zl[zx as usize][xw as usize] += 1;
            }
            println!(
                "pos {k} {:016x} {:016x} {} {} {}",
                s[0],
                s[1],
                ["X", "D", "O"][v],
                if names.is_empty() { "-".to_string() } else { names.join(",") },
                match z { Some(true) => "X", Some(false) => "notX", None => "-" }
            );
        }
        println!(
            "# k={k} ({} to move): {n} positions, X wins {} draws {} O wins {}  ({:.1} s, nodes {} / {})",
            ["X", "O"][p], val[0], val[1], val[2], t.elapsed().as_secs_f64(), solvers[0].nodes, solvers[1].nodes
        );
        for i in 0..RULES.len() {
            if fired[i] > 0 {
                println!("#   {:<15} fired {:>5}  wrong {}", RULES[i], fired[i], wrong[i]);
            }
        }
        if p == 0 {
            println!("#   any 'X cannot win' rule: {} of {} non-X-wins", any[0], val[1] + val[2]);
            println!("#   any 'O wins' rule: {} of {} O wins", ow_any, val[2]);
            println!("#   zlaw: predicts X wins {} (right {}), predicts not {} (right {})", zl[1][0] + zl[1][1], zl[1][1], zl[0][0] + zl[0][1], zl[0][0]);
        } else {
            println!("#   any 'X wins' rule: {} of {} X wins", any[1], val[0]);
        }
    }
}
