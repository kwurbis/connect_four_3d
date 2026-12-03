//! Idea 31, part A: pairing strategies for O from the empty board.
//!
//! A column involution s (s(s(c)) = c) defines a strategy for O:
//! * s(c) != c: the columns c and s(c) are paired level by level; O answers
//!   X's stone at (c, z) with (s(c), z) (always legal: paired columns stay
//!   equally high). X picks one cell of every level pair.
//! * s(c) == c: claimeven in c; O answers on top. X gets z = 0, 2.
//! A line stays *open* (X can complete it against the strategy) iff it
//! holds no O cell of a claimeven column and no complete level pair.
//! Enumerates all 46,206,736 involutions of the 16 columns.
//!
//! Run: pairings

use c43d::board::geo;

fn col(x: usize, y: usize) -> usize {
    x + 4 * y
}

struct Ctx {
    /// lines blocked by pairing columns a and b
    pair: [[u128; 16]; 16],
    /// lines blocked by claimeven in column c
    ce: [u128; 16],
    all: u128,
    /// histogram of open lines: [all involutions, without fixed columns]
    hist: [[u64; 77]; 2],
    best: [(u32, Vec<[u8; 16]>); 2],
    /// involutions with 20 open lines, by number of claimeven columns
    min_by_fixed: [u64; 17],
}

fn kind(l: u64) -> &'static str {
    let cells: Vec<usize> = (0..64).filter(|&i| l >> i & 1 == 1).collect();
    let zs: Vec<usize> = cells.iter().map(|&i| i >> 4).collect();
    let cs: Vec<usize> = cells.iter().map(|&i| i & 15).collect();
    if cs.iter().all(|&c| c == cs[0]) {
        "vertical"
    } else if zs.iter().all(|&z| z == zs[0]) {
        "flat"
    } else {
        "rising"
    }
}

fn open_lines(ctx: &Ctx, s: &[u8; 16]) -> u128 {
    let mut blocked = 0u128;
    for c in 0..16 {
        let d = s[c] as usize;
        if d == c {
            blocked |= ctx.ce[c];
        } else {
            blocked |= ctx.pair[c][d];
        }
    }
    ctx.all & !blocked
}

fn describe(ctx: &Ctx, name: &str, s: &[u8; 16]) {
    let open = open_lines(ctx, s);
    let g = geo();
    let mut k = std::collections::BTreeMap::new();
    for i in 0..76 {
        if open >> i & 1 == 1 {
            *k.entry(kind(g.lines[i])).or_insert(0) += 1;
        }
    }
    let fixed: Vec<String> = (0..16).filter(|&c| s[c] as usize == c).map(|c| format!("{c:x}")).collect();
    let pairs: Vec<String> = (0..16).filter(|&c| (s[c] as usize) > c).map(|c| format!("{c:x}{:x}", s[c])).collect();
    println!("| {name} | {} | {} | {} | {:?} |", pairs.join(" "), if fixed.is_empty() { "–".into() } else { fixed.join("") }, open.count_ones(), k);
}

fn rec(ctx: &mut Ctx, s: &mut [u8; 16], used: u16, blocked: u128, nfixed: u32) {
    if used == 0xFFFF {
        let open = (ctx.all & !blocked).count_ones();
        if open == 20 {
            ctx.min_by_fixed[nfixed as usize] += 1;
        }
        for (t, on) in [(0, true), (1, nfixed == 0)] {
            if !on {
                continue;
            }
            ctx.hist[t][open as usize] += 1;
            let b = &mut ctx.best[t];
            if open < b.0 {
                *b = (open, Vec::new());
            }
            if open == b.0 && b.1.len() < 20 {
                b.1.push(*s);
            }
        }
        return;
    }
    let c = (!used).trailing_zeros() as usize;
    // claimeven in c
    s[c] = c as u8;
    rec(ctx, s, used | 1 << c, blocked | ctx.ce[c], nfixed + 1);
    for d in c + 1..16 {
        if used >> d & 1 == 0 {
            s[c] = d as u8;
            s[d] = c as u8;
            rec(ctx, s, used | 1 << c | 1 << d, blocked | ctx.pair[c][d], nfixed);
        }
    }
}

fn main() {
    let g = geo();
    let mut ctx = Ctx { pair: [[0; 16]; 16], ce: [0; 16], all: (1u128 << 76) - 1, hist: [[0; 77]; 2], best: [(99, Vec::new()), (99, Vec::new())], min_by_fixed: [0; 17] };
    for c in 0..16 {
        ctx.ce[c] = g.cell_line_mask[c + 16] | g.cell_line_mask[c + 48];
        for d in 0..16 {
            if c != d {
                for z in 0..4 {
                    ctx.pair[c][d] |= g.cell_line_mask[c + 16 * z] & g.cell_line_mask[d + 16 * z];
                }
            }
        }
    }
    // the floor symmetries that are involutions
    let sym = |f: &dyn Fn(usize, usize) -> (usize, usize)| {
        let mut s = [0u8; 16];
        for y in 0..4 {
            for x in 0..4 {
                let (a, b) = f(x, y);
                s[col(x, y)] = col(a, b) as u8;
            }
        }
        s
    };
    println!("| strategy | column pairs | claimeven columns | open lines | by kind |");
    println!("|---|---|---|---|---|");
    describe(&ctx, "point mirror", &sym(&|x, y| (3 - x, 3 - y)));
    describe(&ctx, "mirror x", &sym(&|x, y| (3 - x, y)));
    describe(&ctx, "mirror y", &sym(&|x, y| (x, 3 - y)));
    describe(&ctx, "diagonal", &sym(&|x, y| (y, x)));
    describe(&ctx, "anti-diagonal", &sym(&|x, y| (3 - y, 3 - x)));
    describe(&ctx, "claimeven", &sym(&|x, y| (x, y)));
    let mut s = [0u8; 16];
    rec(&mut ctx, &mut s, 0, 0, 0);
    println!("\ninvolutions with 20 open lines by number of claimeven columns: {:?}", ctx.min_by_fixed);
    for t in 0..2 {
        println!("\n{}: minimum {} open lines; histogram (open lines: count):", ["all involutions", "without claimeven columns"][t], ctx.best[t].0);
        let h: Vec<String> = (0..77).filter(|&i| ctx.hist[t][i] > 0).map(|i| format!("{i}: {}", ctx.hist[t][i])).collect();
        println!("{}", h.join(", "));
        println!("| best | column pairs | claimeven columns | open lines | by kind |");
        println!("|---|---|---|---|---|");
        for b in ctx.best[t].1.clone().iter().take(8) {
            describe(&ctx, "best", b);
        }
    }
}
