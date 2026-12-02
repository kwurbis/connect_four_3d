//! Idea 28, step 3: the column-pair rule, tested on the solved positions of
//! coverage.rs (stdin, `pos` lines with exact values).
//!
//! X to move, every column of even height except 2k odd ones (the number is
//! even because the stone count is even). O pairs up the odd columns. O's
//! strategy:
//! * X plays in a column of even height (its next cell is on layer 1 or 3,
//!   counted from 1): O plays directly above it (follow-up);
//! * X plays in an odd column A (its next cell is on layer 2 or 4): O plays
//!   the next cell of A's partner B. Now A and B have even height, and the
//!   follow-up rule covers them from then on.
//!
//! So X gets the free cells on layers 1 and 3 plus exactly one of the two
//! "pair cells" (next free cells of A and B) of each pair, and O gets all
//! other free cells on layers 2 and 4. If for every choice of X no X line fits
//! in X's cells, X cannot win ("pairs-noX"). If moreover for every choice O
//! has a complete line in its cells, O wins ("pairs-O"): the board fills up
//! and O's line with it, X never completes one.
//!
//! Run: grep '^pos' out/cov_L.txt | pairs <columns>

#[path = "../27-game-family/family.rs"]
#[allow(dead_code)]
mod family;

use std::collections::BTreeMap;
use std::io::BufRead;

const LOW: u64 = 0x0000_FFFF_0000_FFFF; // layers 1 and 3 (z = 0, 2)
const HIGH: u64 = 0xFFFF_0000_FFFF_0000; // layers 2 and 4 (z = 1, 3)

fn matchings(v: &[usize]) -> Vec<Vec<(usize, usize)>> {
    if v.is_empty() {
        return vec![vec![]];
    }
    let mut out = Vec::new();
    for j in 1..v.len() {
        let rest: Vec<usize> = v[1..].iter().copied().filter(|&c| c != v[j]).collect();
        for mut m in matchings(&rest) {
            m.push((v[0], v[j]));
            out.push(m);
        }
    }
    out
}

/// (X cannot win, O wins) under the column-pair strategy, best pairing for each claim
fn pairs_rule(g: &family::Game, s: [u64; 2]) -> (bool, bool) {
    let has = |b: u64| g.lines.iter().any(|&l| l & b == l);
    let occ = s[0] | s[1];
    let empty = !occ & g.mask;
    let mut next = [0usize; 16];
    let mut odd = Vec::new();
    for c in 0..16 {
        if g.mask >> c & 1 == 1 {
            let h = (0..4).filter(|&z| occ >> (c + 16 * z) & 1 == 1).count();
            next[c] = c + 16 * h;
            if h % 2 == 1 {
                odd.push(c);
            }
        }
    }
    if odd.len() > 8 {
        return (false, false);
    }
    let bx = s[0] | (empty & LOW);
    let bo = s[1] | (empty & HIGH);
    let (mut nox, mut ow) = (false, false);
    for m in matchings(&odd) {
        let k = m.len();
        let (mut all_nox, mut all_ow) = (true, true);
        for choice in 0..1u32 << k {
            let mut xc = 0u64;
            for (i, &(a, b)) in m.iter().enumerate() {
                xc |= 1 << next[if choice >> i & 1 == 0 { a } else { b }];
            }
            if has(bx | xc) {
                all_nox = false;
                all_ow = false;
                break;
            }
            if !has(bo & !xc) {
                all_ow = false;
            }
        }
        nox |= all_nox;
        ow |= all_ow;
        if ow {
            break;
        }
    }
    (nox, ow)
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let cols: Vec<usize> = a[1].chars().map(|c| c.to_digit(16).unwrap() as usize).collect();
    let g = family::Game::new(&cols);
    // band -> [non-X-wins, old 'X cannot win', +pairs-noX, O wins, old O rules, +pairs-O, wrong]
    let mut tab: BTreeMap<u32, [u32; 7]> = BTreeMap::new();
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.len() < 6 || f[0] != "pos" {
            continue;
        }
        let k: u32 = f[1].parse().unwrap();
        if k % 2 == 1 {
            continue;
        }
        let s = [u64::from_str_radix(f[2], 16).unwrap(), u64::from_str_radix(f[3], 16).unwrap()];
        let v = f[4];
        let rules: Vec<&str> = f[5].split(',').collect();
        let old_nox = rules.iter().any(|r| ["claimeven", "pairing", "pairing+ae", "pairing2", "allis-def", "es-flat"].contains(r));
        let old_ow = rules.iter().any(|r| r.ends_with("-O"));
        let (nox, ow) = pairs_rule(&g, s);
        let t = tab.entry(k / 4 * 4).or_default();
        if (nox && v == "X") || (ow && v != "O") {
            t[6] += 1;
            println!("WRONG {line} pairs-noX={nox} pairs-O={ow}");
        }
        if v != "X" {
            t[0] += 1;
            t[1] += old_nox as u32;
            t[2] += (old_nox || nox) as u32;
        }
        if v == "O" {
            t[3] += 1;
            t[4] += old_ow as u32;
            t[5] += (old_ow || ow) as u32;
        }
    }
    println!("| stones | X does not win: old rules | with pairs-noX | O wins: old rules | with pairs-O | wrong |");
    println!("|---|---|---|---|---|---|");
    let pc = |a: u32, b: u32| if b == 0 { "-".to_string() } else { format!("{:.1} %", 100.0 * a as f64 / b as f64) };
    for (b, t) in &tab {
        println!("| {b}–{} | {} | {} | {} | {} | {} |", b + 3, pc(t[1], t[0]), pc(t[2], t[0]), pc(t[4], t[3]), pc(t[5], t[3]), t[6]);
    }
}
