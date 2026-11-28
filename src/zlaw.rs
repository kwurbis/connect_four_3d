//! The zugzwang law (ideas/26-parity-law): the static zugzwang game, in
//! which only the existing threats count, is decided by a formula. With N
//! neutral cells (empty cells below the cell directly beneath the lowest
//! threat of each column; all empty cells of columns without threats) and
//! s_p switches of each player (lowest gates whose opening reverses who is
//! stuck), the player to move wins iff s_me + (N mod 2) > s_opp, after a
//! race of win gates (own threats stacked so that opening wins).
//! Exact for the static game with at most one gate per column; a heuristic
//! for the real game, where new threats can still be built.

use crate::board::Pos;

/// Some(true) if X wins the static zugzwang game of `pos`, Some(false) if
/// not; None if a threat is playable (not quiet).
pub fn predict_x_wins(pos: &Pos) -> Option<bool> {
    let occ = pos.occ();
    let t = pos.threats;
    if (t[0] | t[1]) & pos.playable() != 0 {
        return None;
    }
    let mut neutral = 0u32;
    let mut switches = [0u32; 2];
    let mut win_n = [u32::MAX; 2];
    for c in 0..16 {
        let h = ((occ >> c) & 0x0001_0001_0001_0001).count_ones() as usize;
        let mut tc = [[false; 5]; 2];
        for z in h..4 {
            let b = 1u64 << (c + 16 * z);
            tc[0][z] = t[0] & b != 0;
            tc[1][z] = t[1] & b != 0;
        }
        let Some(z0) = (h..4).find(|&z| tc[0][z] || tc[1][z]) else {
            neutral += (4 - h) as u32;
            continue;
        };
        let n0 = (z0 - 1 - h) as u32;
        neutral += n0;
        for p in 0..2 {
            if !tc[p][z0] {
                continue;
            }
            // p plays the gate cell; forced replies follow
            let (mut mover, mut z) = (p ^ 1, z0);
            let mut result = 0; // 0: stop, 1: p wins, 2: p loses
            while z < 4 {
                if tc[mover][z] {
                    result = if mover == p { 1 } else { 2 };
                    break;
                }
                if tc[mover ^ 1][z] {
                    mover ^= 1;
                    z += 1;
                    continue;
                }
                break;
            }
            if result == 2 {
                continue;
            }
            if result == 1 {
                win_n[p] = win_n[p].min(n0);
                break;
            }
            let k = match (z + 1..4).find(|&y| tc[0][y] || tc[1][y]) {
                None => 4 - z,
                Some(nx) => (nx - 1).saturating_sub(z),
            };
            let same = mover == p;
            if (same && k % 2 == 1) || (!same && k % 2 == 0) {
                switches[p] += 1;
            }
            break;
        }
    }
    let me = pos.side();
    let opp = me ^ 1;
    let mover_wins = if win_n[me] != u32::MAX && win_n[me] <= win_n[opp] {
        true
    } else if win_n[opp] != u32::MAX {
        false
    } else {
        switches[me] + neutral % 2 > switches[opp]
    };
    Some(mover_wins == (me == 0))
}
