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
