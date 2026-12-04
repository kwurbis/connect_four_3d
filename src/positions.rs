//! Benchmark position generator: "random legal and reasonable play sequences".
//! A player who can win immediately would do so (the sequence is discarded),
//! a player facing an opening must block it, otherwise moves are uniform.

use crate::board::{bit, Pos};
use crate::rng::Rng;

/// Returns a non-terminal position with `stones` stones and the move string.
pub fn random_game(rng: &mut Rng, stones: u32) -> (Pos, String) {
    'restart: loop {
        let mut p = Pos::new();
        let mut s = String::new();
        while p.moves < stones {
            let me = p.side();
            let pl = p.playable();
            if p.threats[me] & pl != 0 {
                continue 'restart; // the mover would win: game over
            }
            let forced = p.threats[me ^ 1] & pl;
            let choices = if forced != 0 { forced } else { pl };
            if forced.count_ones() > 1 {
                continue 'restart; // lost anyway
            }
            let cells: Vec<usize> = (0..64).filter(|&i| choices & bit(i) != 0).collect();
            let c = cells[rng.below(cells.len() as u64) as usize];
            s.push(char::from_digit((c & 15) as u32, 16).unwrap());
            p = p.play(c);
        }
        return (p, s);
    }
}

pub fn random_position(rng: &mut Rng, stones: u32) -> Pos {
    random_game(rng, stones).0
}
