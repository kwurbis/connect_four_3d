//! Idea 50: print X's candidate moves at a position in the solver's order
//! (move score, ties by column), one hex column per move.
//! Usage: rootorder MOVES...
use c43d::board::Pos;
use c43d::solver::move_score;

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
        println!("{s} {cols} {}", sc.join(","));
    }
}
