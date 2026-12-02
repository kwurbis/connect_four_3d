//! Idea 28, step 2: where does the deciding tempo come from in the wins
//! that the existing rules do not settle?
//!
//! Input: the `pos` lines of coverage.rs on stdin. For every win (O wins
//! with X to move, X wins with O to move) the loser gets one pass:
//! * free pass: the loser may pass once at any time;
//! * zugzwang pass: only when every playable cell lies below a threat of the
//!   winner.
//! If the win survives neither, the loser is exactly one tempo short.
//! Features of the winner's threats (lowest per column; d = free cells
//! below the threat) separate wins from existing threats from wins whose
//! threats are still under construction.
//!
//! Run: coverage ... | grep '^pos' | gap <columns> [table MB]

#[path = "../27-game-family/family.rs"]
#[allow(dead_code)]
mod family;

use c43d::ntt::{KeyMode, NormTT};
use family::{Game, Solver};
use std::collections::BTreeMap;
use std::io::BufRead;

fn solver<'a>(g: &'a Game, attacker: usize, pass: [u32; 2], zz: bool, mb: usize) -> Solver<'a> {
    let mut tt = NormTT::new(mb << 20, KeyMode::Plain);
    tt.sym_max = 0;
    Solver { g, tt, attacker, nodes: 0, ckpt: None, pass, zz_only: zz }
}

/// (number of threat columns, with odd d, with even d) of `own`'s lowest threats
fn threat_shape(g: &Game, own: u64, opp: u64) -> (u32, u32, u32) {
    let occ = own | opp;
    let t = g.threats(own, opp) & !occ;
    let (mut n, mut odd, mut even) = (0, 0, 0);
    for c in 0..16 {
        let h = (0..4).filter(|&z| occ >> (c + 16 * z) & 1 == 1).count();
        if let Some(z) = (h..4).find(|&z| t >> (c + 16 * z) & 1 == 1) {
            n += 1;
            if (z - h) % 2 == 1 { odd += 1 } else { even += 1 }
        }
    }
    (n, odd, even)
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let cols: Vec<usize> = a[1].chars().map(|c| c.to_digit(16).unwrap() as usize).collect();
    let mb: usize = a.get(2).and_then(|x| x.parse().ok()).unwrap_or(256);
    let g = Game::new(&cols);
    // [winner][free pass / zugzwang pass]
    let mut sv: Vec<Vec<Solver>> = (0..2)
        .map(|w| {
            let pass = if w == 0 { [0, 1] } else { [1, 0] };
            vec![solver(&g, w, pass, false, mb), solver(&g, w, pass, true, mb)]
        })
        .collect();
    // key: (winner, settled by a rule, stone band) -> counts
    #[derive(Default)]
    struct Cnt {
        n: u32,
        survive_free: u32,
        survive_zz: u32,
        no_threat: u32,
        odd_threat: u32,
    }
    let mut tab: BTreeMap<(char, bool, u32), Cnt> = BTreeMap::new();
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.len() < 6 || f[0] != "pos" {
            continue;
        }
        let k: u32 = f[1].parse().unwrap();
        let s = [u64::from_str_radix(f[2], 16).unwrap(), u64::from_str_radix(f[3], 16).unwrap()];
        let p = (k & 1) as usize;
        let w = match (f[4], p) {
            ("O", 0) => 1,
            ("X", 1) => 0,
            _ => continue,
        };
        let r = f[5];
        let settled = if w == 1 { r.contains("-O") } else { r.split(',').any(|x| x.starts_with("odd") || x.starts_with("two") || x == "allis-odd") };
        let free = sv[w][0].search(s, p);
        let zz = sv[w][1].search(s, p);
        let (n, odd, _even) = threat_shape(&g, s[w], s[w ^ 1]);
        println!("gap {k} {} {} {} {} free_pass:{} zz_pass:{} threats:{n} odd_d:{odd}", f[2], f[3], ["X", "O"][w], r, if free { "win" } else { "lost" }, if zz { "win" } else { "lost" });
        let c = tab.entry((["X", "O"][w].chars().next().unwrap(), settled, k / 4 * 4)).or_default();
        c.n += 1;
        c.survive_free += free as u32;
        c.survive_zz += zz as u32;
        c.no_threat += (n == 0) as u32;
        c.odd_threat += (odd > 0) as u32;
    }
    println!("# winner | settled by a rule | stones | n | win survives a free pass | survives a zugzwang pass | winner has no threat yet | winner has a threat with odd d");
    for ((w, st, b), c) in &tab {
        println!("# {w} | {} | {b}–{} | {} | {} | {} | {} | {}", if *st { "yes" } else { "no" }, b + 3, c.n, c.survive_free, c.survive_zz, c.no_threat, c.odd_threat);
    }
}
