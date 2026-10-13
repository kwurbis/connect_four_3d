//! Strategy stealing and zugzwang under gravity.
//!
//! The strategy-stealing proof that the first player cannot lose needs
//! "an extra stone never hurts its owner". With gravity a stone also opens
//! the cell above it, and having to move can be a disadvantage (zugzwang).
//! This experiment measures both effects exactly on late positions.
//!
//! Run: cargo run --release --example stealing

use c43d::board::{bit, geo, has_line};
use c43d::positions::random_position;
use c43d::rng::Rng;
use std::collections::HashMap;

/// Exact value for the side to move (+1 win, 0 draw, -1 loss).
/// `me`/`opp` are the stones of the side to move and of the opponent.
struct Exact {
    memo: HashMap<(u64, u64), i8>,
}

impl Exact {
    fn value(&mut self, me: u64, opp: u64) -> i8 {
        let occ = me | opp;
        if occ == !0 {
            return 0;
        }
        if let Some(&v) = self.memo.get(&(me, opp)) {
            return v;
        }
        let playable = !occ & ((occ << 16) | 0xFFFF);
        // immediate win
        let g = geo();
        let mut c = playable;
        while c != 0 {
            let cell = c.trailing_zeros() as usize;
            c &= c - 1;
            for &l in &g.cell_lines[cell][..g.cell_nlines[cell] as usize] {
                if (me | bit(cell)) & l == l {
                    self.memo.insert((me, opp), 1);
                    return 1;
                }
            }
        }
        let mut best = -1i8;
        let mut c = playable;
        while c != 0 {
            let cell = c.trailing_zeros() as usize;
            c &= c - 1;
            let v = -self.value(opp, me | bit(cell));
            if v > best {
                best = v;
                if best == 1 {
                    break;
                }
            }
        }
        self.memo.insert((me, opp), best);
        best
    }
}

fn show(x: u64, o: u64) -> String {
    let mut s = String::new();
    for z in (0..4).rev() {
        s += &format!("  z={z}: ");
        for y in 0..4 {
            for xx in 0..4 {
                let i = xx + 4 * y + 16 * z;
                s.push(if x >> i & 1 == 1 { 'X' } else if o >> i & 1 == 1 { 'O' } else { '.' });
            }
            s.push(' ');
        }
        s.push('\n');
    }
    s
}

fn main() {
    let mut rng = Rng::new(11);
    let mut ex = Exact { memo: HashMap::new() };
    let samples = 3000;
    let (mut zug, mut zug_strict, mut extra_hurts, mut extra_tested) = (0, 0, 0, 0);
    let mut example_zug = None;
    let mut example_extra = None;
    for i in 0..samples {
        if ex.memo.len() > 30_000_000 {
            ex.memo.clear();
        }
        let d = 46 + (i % 6) as u32;
        let p = random_position(&mut rng, d);
        let s = p.side();
        let (me, opp) = (p.stones[s], p.stones[s ^ 1]);
        if has_line(me) || has_line(opp) {
            continue;
        }
        // value for the mover if it moves, and if it could pass
        let v_move = ex.value(me, opp);
        let v_pass = -ex.value(opp, me);
        if v_pass > v_move {
            zug += 1;
            if v_move == -1 && v_pass == 1 {
                zug_strict += 1;
            }
            example_zug.get_or_insert((p, v_move, v_pass));
        }
        // extra stone for the mover on any playable cell, mover still to move
        let playable = !(me | opp) & (((me | opp) << 16) | 0xFFFF);
        let mut c = playable;
        while c != 0 {
            let cell = c.trailing_zeros() as usize;
            c &= c - 1;
            let me2 = me | bit(cell);
            if has_line(me2) {
                continue;
            }
            extra_tested += 1;
            let v_extra = ex.value(me2, opp);
            if v_extra < v_move {
                extra_hurts += 1;
                example_extra.get_or_insert((p, cell, v_move, v_extra));
            }
        }
    }
    println!("late positions sampled: {samples} (46..51 stones)");
    println!("zugzwang (mover would rather pass): {zug}, of which loss->win: {zug_strict}");
    println!("extra stone for the mover tested: {extra_tested}, outcome got worse: {extra_hurts}");
    if let Some((p, vm, vp)) = example_zug {
        println!("zugzwang example, {} to move: value if moving {vm}, if passing {vp}", ["X", "O"][p.side()]);
        print!("{}", show(p.stones[0], p.stones[1]));
    }
    if let Some((p, cell, vm, ve)) = example_extra {
        println!(
            "extra-stone example, {} to move: value {vm}; with an extra {} stone on cell {cell} (column {:x}, z={}) value {ve}",
            ["X", "O"][p.side()],
            ["X", "O"][p.side()],
            cell & 15,
            cell >> 4
        );
        print!("{}", show(p.stones[0], p.stones[1]));
    }
}
