//! Idea 50: print X's candidate moves at a position in the solver's order
//! (move score, ties by column), one hex column per move, their scores, and
//! which of the first 6 moves commute with an earlier one: both are threats
//! with a single forced O block, and playing them in either order (each
//! followed by its block) gives the same position. Such a pair usually has
//! the same proof, so a second split member on it duplicates work.
//! Usage: rootorder MOVES...
use c43d::board::Pos;
use c43d::solver::move_score;

/// X plays `cell`; if that makes exactly one playable threat, O blocks it.
/// None if the cell is not playable or the move is not a single threat.
fn with_block(p: &Pos, cell: usize) -> Option<Pos> {
    if p.playable() >> cell & 1 == 0 {
        return None;
    }
    let me = p.side();
    let q = p.play(cell);
    let t = q.threats[me] & q.playable();
    if t.count_ones() != 1 {
        return None;
    }
    Some(q.play(t.trailing_zeros() as usize))
}

fn column_cell(p: &Pos, col: usize) -> Option<usize> {
    p.cell_in_column(col)
}

fn main() {
    for s in std::env::args().skip(1) {
        let p = Pos::from_moves(&s).unwrap();
        let pl = p.playable();
        let me = p.side();
        let block = p.threats[me ^ 1] & pl;
        let m = if block != 0 { block } else { pl };
        let mut v: Vec<(u32, usize)> = (0..64).filter(|&c| m >> c & 1 == 1).map(|c| (move_score(&p, c, pl), c)).collect();
        v.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        let cols: String = v.iter().map(|&(_, c)| std::char::from_digit((c % 16) as u32, 16).unwrap()).collect();
        let sc: Vec<String> = v.iter().map(|&(x, _)| x.to_string()).collect();
        // commuting pairs among the first 6 moves (ranks from 1)
        let mut comm = Vec::new();
        let top: Vec<usize> = v.iter().take(6).map(|&(_, c)| c).collect();
        for j in 1..top.len() {
            for i in 0..j {
                let (a, b) = (top[i], top[j]);
                let ab = with_block(&p, a).and_then(|q| column_cell(&q, b % 16).and_then(|cb| with_block(&q, cb)));
                let ba = with_block(&p, b).and_then(|q| column_cell(&q, a % 16).and_then(|ca| with_block(&q, ca)));
                if let (Some(x), Some(y)) = (ab, ba) {
                    if x.stones == y.stones {
                        comm.push(format!("{}={}", j + 1, i + 1));
                        break;
                    }
                }
            }
        }
        let c = if comm.is_empty() { "-".to_string() } else { comm.join(",") };
        println!("{s} {cols} {} {c}", sc.join(","));
    }
}
