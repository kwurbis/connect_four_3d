//! Prints the zugzwang law's prediction (src/zlaw.rs) for positions given
//! as 64-character strings (R = X, G = O), one per line: 1 / 0 / -.
use c43d::board::Pos;
use std::io::BufRead;

fn main() {
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        let s = line.split_whitespace().next().unwrap_or("");
        let (mut x, mut o) = (0u64, 0u64);
        for (i, ch) in s.chars().enumerate() {
            if ch == 'R' {
                x |= 1 << i;
            } else if ch == 'G' {
                o |= 1 << i;
            }
        }
        let p = Pos::from_stones(x, o);
        println!("{}", match c43d::zlaw::predict_x_wins(&p) { Some(true) => "1", Some(false) => "0", None => "-" });
    }
}
