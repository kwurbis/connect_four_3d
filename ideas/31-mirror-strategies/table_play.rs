//! Idea 31, part F: X plays a fixed answer table (part E), O plays freely.
//! Can O still win?
//!
//! X's first stone is (s, 0). After every O move on cell a, X plays the
//! table partner of a if it is empty and playable. Otherwise (O took a
//! lone cell, or the table broke) X has a free move: the search tries all
//! of them. O wins if O completes a line before X does and before the
//! board is full. AND/OR search with a memo on O-to-move positions.
//!
//! Run: table_play [plan] [pairs] [s]
//!   plan: 16 owner strings (column c = x + 4y, layers bottom first),
//!   comma-separated; pairs: hex column pairs, comma-separated.
//!   Default: the centre plan of part E.

use c43d::board::{geo, LAYER0};
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

#[derive(Default)]
struct Fx(u64);
impl Hasher for Fx {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, _: &[u8]) {
        unreachable!()
    }
    fn write_u64(&mut self, v: u64) {
        self.0 = (self.0.rotate_left(5) ^ v).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }
}
type Map = HashMap<(u64, u64), u8, BuildHasherDefault<Fx>>;

const NONE: u8 = 255;

struct S {
    lines: Vec<u64>,
    clm: Vec<u128>,
    partner: [u8; 64],
    memo: Map,
    nodes: u64,
    free: u64,
    blocks: u64,
    tactics: bool,
    t0: std::time::Instant,
}

fn wins(lines: &[u64], clm: u128, b: u64) -> bool {
    let mut m = clm;
    while m != 0 {
        let i = m.trailing_zeros() as usize;
        m &= m - 1;
        if lines[i] & b == lines[i] {
            return true;
        }
    }
    false
}

fn playable(occ: u64) -> u64 {
    !occ & ((occ << 16) | LAYER0)
}

impl S {
    /// O to move. Returns O's winning move (+1 encoded) or NONE.
    fn o_node(&mut self, x: u64, o: u64) -> u8 {
        if let Some(&v) = self.memo.get(&(x, o)) {
            return v;
        }
        self.nodes += 1;
        if self.nodes % 10_000_000 == 0 {
            eprintln!("  {} O nodes, {} free X nodes, memo {}, {:.0} s", self.nodes, self.free, self.memo.len(), self.t0.elapsed().as_secs_f64());
        }
        let occ = x | o;
        let mut res = NONE;
        // O needs a line without X stones
        let alive = self.lines.iter().any(|&l| l & x == 0);
        if alive {
            let mut pl = playable(occ);
            // immediate win first
            let mut order: Vec<usize> = Vec::with_capacity(16);
            while pl != 0 {
                let a = pl.trailing_zeros() as usize;
                pl &= pl - 1;
                order.push(a);
            }
            let score = |a: usize| -> i32 {
                let nb = o | 1 << a;
                if wins(&self.lines, self.clm[a], nb) {
                    return 1000;
                }
                let p = self.partner[a];
                let lone = p == NONE || (occ >> p & 1 == 1) || (playable(occ | 1 << a) >> p & 1 == 0);
                let mut s = if lone { 50 } else { 0 };
                let mut m = self.clm[a];
                while m != 0 {
                    let i = m.trailing_zeros() as usize;
                    m &= m - 1;
                    if self.lines[i] & x == 0 {
                        s += 1 + (self.lines[i] & o).count_ones() as i32 * 3;
                    }
                }
                s
            };
            order.sort_by_key(|&a| -score(a));
            for a in order {
                let no = o | 1 << a;
                if wins(&self.lines, self.clm[a], no) || self.x_node(x, no, a) {
                    res = a as u8;
                    break;
                }
            }
        }
        self.memo.insert((x, o), res);
        res
    }

    /// X to move after O played a. Returns true if O wins.
    fn x_node(&mut self, x: u64, o: u64, a: usize) -> bool {
        let occ = x | o;
        if occ == !0 {
            return false;
        }
        let pl = playable(occ);
        if self.tactics {
            // win at once, else block O's playable threat
            let mut m = pl;
            let mut block = NONE;
            while m != 0 {
                let f = m.trailing_zeros() as usize;
                m &= m - 1;
                if wins(&self.lines, self.clm[f], x | 1 << f) {
                    return false;
                }
                if wins(&self.lines, self.clm[f], o | 1 << f) {
                    if block != NONE {
                        return true; // two playable O threats
                    }
                    block = f as u8;
                }
            }
            if block != NONE {
                self.blocks += 1;
                return self.o_node(x | 1 << block, o) != NONE;
            }
        }
        let p = self.partner[a];
        if p != NONE && pl >> p & 1 == 1 {
            let nx = x | 1 << p;
            if wins(&self.lines, self.clm[p as usize], nx) {
                return false;
            }
            return self.o_node(nx, o) != NONE;
        }
        // free move: O wins only if it wins against every choice
        self.free += 1;
        let mut m = pl;
        while m != 0 {
            let f = m.trailing_zeros() as usize;
            m &= m - 1;
            let nx = x | 1 << f;
            if wins(&self.lines, self.clm[f], nx) {
                return false;
            }
            if self.o_node(nx, o) == NONE {
                return false;
            }
        }
        true
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let plan_s = args.get(1).cloned().unwrap_or("HHOX,HHOX,HOXL,HHOX,HHOX,XOXL,OXOX,HHOX,HOXL,HOXL,OXOX,HHOX,HHOX,OXOX,HOXL,HHOX".into());
    let pairs_s = args.get(2).cloned().unwrap_or("04,13,2e,7b,89,cf".into());
    let s: usize = args.get(3).map(|v| usize::from_str_radix(v, 16).unwrap()).unwrap_or(5);
    let plan: Vec<Vec<u8>> = plan_s.split(',').map(|p| p.as_bytes().to_vec()).collect();
    assert_eq!(plan.len(), 16);
    let mut partner = [NONE; 64];
    let mut colp = [NONE; 16];
    for pr in pairs_s.split(',').filter(|p| !p.is_empty()) {
        let c = usize::from_str_radix(&pr[0..1], 16).unwrap();
        let d = usize::from_str_radix(&pr[1..2], 16).unwrap();
        colp[c] = d as u8;
        colp[d] = c as u8;
    }
    let t = (0..16).find(|&c| c != s && plan[c][0] == b'S');
    for c in 0..16 {
        for z in 0..4 {
            let i = c + 16 * z;
            match plan[c][z] {
                b'H' => partner[i] = (colp[c] as usize + 16 * z) as u8,
                b'O' => {
                    assert_eq!(plan[c][z + 1], b'X');
                    partner[i] = (i + 16) as u8;
                    partner[i + 16] = i as u8;
                }
                b'S' if c == s => partner[i] = (t.unwrap() + 16 * (z - 1)) as u8,
                b'S' => partner[i] = (s + 16 * (z + 1)) as u8,
                _ => {}
            }
        }
    }
    for i in 0..64 {
        if partner[i] != NONE {
            assert_eq!(partner[partner[i] as usize] as usize, i, "partner map not symmetric at {i}");
        }
    }
    let g = geo();
    let mut st = S { lines: g.lines.clone(), clm: g.cell_line_mask.to_vec(), partner, memo: Map::default(), nodes: 0, free: 0, blocks: 0, tactics: std::env::var("TACTICS").map_or(false, |v| v == "1"), t0: std::time::Instant::now() };
    println!("plan {plan_s} pairs {pairs_s} first stone column {s:x}, X blocks threats: {}", st.tactics);
    let x0 = 1u64 << s;
    let r = st.o_node(x0, 0);
    println!("O can win against the table: {} ({} O nodes, {} free X moves, {} blocks, {:.1} s)", r != NONE, st.nodes, st.free, st.blocks, st.t0.elapsed().as_secs_f64());
    if r != NONE {
        // one game: O's winning moves, X's table answers, first free choice
        let (mut x, mut o) = (x0, 0u64);
        let mut game = vec![format!("X {s:x}1")];
        loop {
            let a = st.memo[&(x, o)] as usize;
            o |= 1 << a;
            game.push(format!("O {:x}{}", a & 15, a / 16 + 1));
            if wins(&st.lines, st.clm[a], o) {
                game.push("O wins".into());
                break;
            }
            let occ = x | o;
            let p = st.partner[a];
            let threat = (0..64).find(|&f| playable(occ) >> f & 1 == 1 && wins(&st.lines, st.clm[f], o | 1 << f));
            let f = if st.tactics && threat.is_some() {
                game.push("(block)".into());
                threat.unwrap()
            } else if p != NONE && playable(occ) >> p & 1 == 1 {
                p as usize
            } else {
                // the free move that survives longest is not tracked; take a losing one that keeps O's line in the memo
                let mut m = playable(occ);
                let mut pick = m.trailing_zeros() as usize;
                while m != 0 {
                    let f = m.trailing_zeros() as usize;
                    m &= m - 1;
                    if st.memo.get(&(x | 1 << f, o)).map_or(false, |&v| v != NONE) {
                        pick = f;
                        break;
                    }
                }
                game.push("(free)".into());
                pick
            };
            x |= 1 << f;
            game.push(format!("X {:x}{}", f & 15, f / 16 + 1));
        }
        println!("one game (cell = column hex + layer 1..4): {}", game.join(" "));
    }
}
