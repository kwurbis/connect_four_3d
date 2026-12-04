//! Principal variation of a family position given by its stones.
//! Run: explore <columns> <x hex> <o hex> [table MB]

#[path = "../27-game-family/family.rs"]
#[allow(dead_code)]
mod family;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let cols: Vec<usize> = a[1].chars().map(|c| c.to_digit(16).unwrap() as usize).collect();
    let s = [u64::from_str_radix(&a[2], 16).unwrap(), u64::from_str_radix(&a[3], 16).unwrap()];
    let mb: usize = a.get(4).and_then(|x| x.parse().ok()).unwrap_or(256);
    let g = family::Game::new(&cols);
    let p = ((s[0] | s[1]).count_ones() & 1) as usize;
    let col: Vec<usize> = (0..16).filter(|&c| g.mask >> c & 1 == 1).collect();
    println!("start ({} to move):", ["X", "O"][p]);
    for z in (0..4).rev() {
        let row: String = col.iter().map(|&c| {
            let b = 1u64 << (c + 16 * z);
            if s[0] & b != 0 { 'X' } else if s[1] & b != 0 { 'O' } else { '.' }
        }).collect();
        println!("  z{} {row}", z + 1);
    }
    println!("     {}", col.iter().map(|c| format!("{c:x}")).collect::<String>());
    family::pv(&g, s, p, mb);
}
