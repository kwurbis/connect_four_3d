//! Idea 31, part C: the best pairing of one plane, exactly. All 2,027,025
//! perfect matchings of the plane's 16 cells are enumerated. A matching is
//! a legal strategy for O (second player) if, whatever X plays inside the
//! plane, the partner of X's cell is playable right after X's move (checked
//! by simulating every X sequence under gravity). A line of the plane is
//! destroyed if it contains both cells of a pair (X then never gets all of
//! it). Reports the maximum number of destroyed lines and the matchings
//! that reach it.
//!
//! Run: plane_pairing

use c43d::board::geo;
use std::collections::HashSet;

struct Plane {
    name: &'static str,
    cells: [usize; 16],
    gravity: bool,
}

fn legal(p: &Plane, partner: &[usize; 64], occ: u64, seen: &mut HashSet<u64>) -> bool {
    if !seen.insert(occ) {
        return true;
    }
    let playable = |occ: u64, c: usize| occ >> c & 1 == 0 && (!p.gravity || c < 16 || occ >> (c - 16) & 1 == 1);
    for &c in &p.cells {
        if !playable(occ, c) {
            continue;
        }
        let o1 = occ | 1 << c;
        let q = partner[c];
        if !playable(o1, q) {
            return false;
        }
        if !legal(p, partner, o1 | 1 << q, seen) {
            return false;
        }
    }
    true
}

fn main() {
    let planes = [
        Plane { name: "wall (columns 0, 1, 2, 3; gravity)", cells: std::array::from_fn(|i| (i & 3) + 16 * (i >> 2)), gravity: true },
        Plane { name: "bottom layer (z = 0)", cells: std::array::from_fn(|i| i), gravity: true },
    ];
    after_first_report();
    for p in &planes {
        let mask = p.cells.iter().fold(0u64, |a, &c| a | 1 << c);
        let lines: Vec<u64> = geo().lines.iter().copied().filter(|&l| l & !mask == 0).collect();
        let mut best = 0;
        let mut best_m: Vec<Vec<(usize, usize)>> = Vec::new();
        let (mut total, mut legal_n) = (0u64, 0u64);
        let mut hist = vec![0u64; lines.len() + 1];
        // enumerate matchings
        let mut stack: Vec<(u16, Vec<(usize, usize)>)> = vec![(0, Vec::new())];
        while let Some((used, m)) = stack.pop() {
            if used == 0xFFFF {
                total += 1;
                let mut partner = [0usize; 64];
                for &(a, b) in &m {
                    partner[a] = b;
                    partner[b] = a;
                }
                if !legal(p, &partner, 0, &mut HashSet::new()) {
                    continue;
                }
                legal_n += 1;
                let d = lines.iter().filter(|&&l| m.iter().any(|&(a, b)| l >> a & 1 == 1 && l >> b & 1 == 1)).count();
                hist[d] += 1;
                if d > best {
                    best = d;
                    best_m.clear();
                }
                if d == best {
                    best_m.push(m.clone());
                }
                continue;
            }
            let i = (!used).trailing_zeros() as usize;
            for j in i + 1..16 {
                if used >> j & 1 == 0 {
                    let mut m2 = m.clone();
                    m2.push((p.cells[i], p.cells[j]));
                    stack.push((used | 1 << i | 1 << j, m2));
                }
            }
        }
        println!("{}: {} lines; {total} matchings, {legal_n} legal for O", p.name, lines.len());
        println!("  destroyed lines (legal matchings): {:?}", hist.iter().enumerate().filter(|x| *x.1 > 0).map(|(d, n)| format!("{d}: {n}")).collect::<Vec<_>>());
        println!("  maximum {best} of {} lines, reached by {} matchings; first ones:", lines.len(), best_m.len());
        // the best matchings whose open lines share a cell
        let open_of = |m: &Vec<(usize, usize)>| -> Vec<u64> { lines.iter().copied().filter(|&l| !m.iter().any(|&(a, b)| l >> a & 1 == 1 && l >> b & 1 == 1)).collect() };
        let shared: Vec<&Vec<(usize, usize)>> = best_m.iter().filter(|m| open_of(m).iter().fold(!0u64, |a, &l| a & l) != 0).collect();
        println!("  of these, {} leave open lines that all share a cell", shared.len());
        let mut by_cell = std::collections::BTreeMap::new();
        for m in &shared {
            let c = open_of(m).iter().fold(!0u64, |a, &l| a & l).trailing_zeros() as usize;
            by_cell.entry(c).or_insert_with(Vec::new).push(*m);
        }
        for (c, ms) in &by_cell {
            println!("    shared cell ({}, {}): {} matchings", c & 3, (c >> 2) & 3, ms.len());
        }
        if let Some(m) = shared.first() {
            let open = open_of(m);
            let mut grid = [' '; 64];
            for (k, &(a, b)) in m.iter().enumerate() {
                grid[a] = (b'A' + k as u8) as char;
                grid[b] = (b'A' + k as u8) as char;
            }
            let shared_cell = open.iter().fold(!0u64, |a, &l| a & l);
            println!("    example (letters: pairs; * marks the shared cell of the open lines):");
            println!("            x=0  x=1  x=2  x=3");
            for y in 0..4 {
                let row: String = (0..4)
                    .map(|x| {
                        let c = p.cells[x + 4 * y];
                        format!("  {}{} ", grid[c], if shared_cell >> c & 1 == 1 { '*' } else { ' ' })
                    })
                    .collect();
                println!("      y={y} {row}");
            }
        }
        let name = |c: usize| format!("{:x}{}", c & 15, c >> 4);
        for m in best_m.iter().take(6) {
            let open: Vec<String> = lines
                .iter()
                .filter(|&&l| !m.iter().any(|&(a, b)| l >> a & 1 == 1 && l >> b & 1 == 1))
                .map(|&l| (0..64).filter(|&c| l >> c & 1 == 1).map(name).collect::<Vec<_>>().join("-"))
                .collect();
            let pairs: Vec<String> = m.iter().map(|&(a, b)| format!("{}/{}", name(a), name(b))).collect();
            println!("    pairs {}   open: {}", pairs.join(" "), open.join(", "));
        }
    }
}

/// Bottom layer, after X's first move `c`: O takes cell `s` and pairs the
/// other 14 cells. Returns a matching under which every line of the layer
/// holds `s` or a pair, if there is one (exact search).
pub fn after_first(lines: &[u64], c: usize, s: usize) -> Option<Vec<(usize, usize)>> {
    fn rec(cells: &[usize], need: &[u64], m: &mut Vec<(usize, usize)>) -> bool {
        if need.is_empty() {
            // the rest may be paired arbitrarily
            for k in (0..cells.len()).step_by(2) {
                m.push((cells[k], cells[k + 1]));
            }
            return true;
        }
        if cells.len() / 2 < need.len() {
            return false;
        }
        let a = cells[0];
        for j in 1..cells.len() {
            let b = cells[j];
            let rest: Vec<usize> = cells[1..].iter().copied().filter(|&x| x != b).collect();
            let need2: Vec<u64> = need.iter().copied().filter(|&l| !(l >> a & 1 == 1 && l >> b & 1 == 1)).collect();
            m.push((a, b));
            if rec(&rest, &need2, m) {
                return true;
            }
            m.pop();
        }
        false
    }
    let need: Vec<u64> = lines.iter().copied().filter(|&l| l >> s & 1 == 0).collect();
    let cells: Vec<usize> = (0..16).filter(|&x| x != c && x != s).collect();
    let mut m = Vec::new();
    rec(&cells, &need, &mut m).then_some(m)
}

/// For X's first move on a corner, an edge cell and a centre cell: the
/// cells O can answer with so that a pairing of the rest destroys all 10
/// bottom lines, and one such pairing as a grid.
fn after_first_report() {
    let lines: Vec<u64> = geo().lines.iter().copied().filter(|&l| l & !0xFFFF == 0).collect();
    println!("bottom layer after X's first move: O answers on cell s and pairs the other 14 cells");
    for (c, name) in [(0usize, "corner (0, 0)"), (1, "edge (1, 0)"), (5, "centre (1, 1)")] {
        let ok: Vec<usize> = (0..16).filter(|&s| s != c && after_first(&lines, c, s).is_some()).collect();
        let cells: Vec<String> = ok.iter().map(|&s| format!("({}, {})", s & 3, s >> 2)).collect();
        println!("  X on {name}: all 10 lines destroyed for O's answer on {}", cells.join(" "));
        let s = ok[0];
        let m = after_first(&lines, c, s).unwrap();
        let mut grid = [' '; 16];
        grid[c] = 'X';
        grid[s] = 'O';
        for (k, &(a, b)) in m.iter().enumerate() {
            grid[a] = (b'A' + k as u8) as char;
            grid[b] = (b'A' + k as u8) as char;
        }
        println!("            x=0  x=1  x=2  x=3");
        for y in 0..4 {
            let row: String = (0..4).map(|x| format!("   {} ", grid[x + 4 * y])).collect();
            println!("      y={y} {row}");
        }
    }
}
