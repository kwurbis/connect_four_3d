//! Print a position (board, threats, playable cells) for a move string.
use c43d::board::{has_line, Pos};

fn main() {
    for m in std::env::args().skip(1) {
        let p = Pos::from_moves(&m).unwrap();
        let cells = |b: u64| (0..64).filter(|&i| b >> i & 1 == 1).map(|i| format!("({:x},{})", i & 15, i >> 4)).collect::<Vec<_>>().join(" ");
        println!("{m}: {} stones, {} to move", p.moves, if p.side() == 0 { "X" } else { "O" });
        print!("{}", p.to_string_board());
        println!("X threats: {}\nO threats: {}\nplayable: {}", cells(p.threats[0]), cells(p.threats[1]), cells(p.playable()));
        println!("X has line: {}  O has line: {}", has_line(p.stones[0]), has_line(p.stones[1]));
        let me = p.side();
        println!("mover immediate win: {}", p.threats[me] & p.playable() != 0);
    }
}
