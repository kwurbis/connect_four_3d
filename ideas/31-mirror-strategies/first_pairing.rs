//! Idea 31, part D: X's first stone, then a fixed column pairing for X.
//!
//! X plays (s, 0) and then answers every O move by a fixed involution p
//! of the 16 columns:
//! * c != s, p(c) = d != c: level pairs (c, z)-(d, z), answered at the
//!   same height (legal: c and d stay equally high).
//! * c != s, p(c) = c: O plays first in c, X on top: X owns z = 1, 3.
//! * p(s) = s: X owns (s, 0), (s, 2); after O's (s, 3) X has a free move.
//! * p(s) = t != s: column s is one stone ahead, so the pairs are shifted:
//!   (s, z+1)-(t, z) for z = 0, 1, 2 (legal: h(s) = h(t) + 1 is kept).
//!   (t, 3) is unpaired; if O takes it, X has a free move.
//! 63 cells are left after X's first stone, an odd number, so exactly one
//! free move of X is unavoidable. A line is *closed* if it holds a cell
//! X owns or a complete pair; otherwise it is *open*: O can complete it
//! while X follows the strategy. `free` is an optimistic bound: the single
//! free stone on the best cell, ignoring that it may break the pairing.
//!
//! Run: first_pairing

use c43d::board::geo;

struct Ctx {
    clm: [u128; 64],
    all: u128,
    s: usize,
    leaves: u64,
    best: u32,
    best_n: u64,
    best_ex: Option<[u8; 16]>,
    best_free: u32,
    best_free_ex: Option<[u8; 16]>,
    sym_best: u32,
    sym_ex: Option<[u8; 16]>,
    sym_n: u64,
    /// [min open, count, example] for: no top columns besides s; s shifted; minima list
    pure: (u32, u64, Option<[u8; 16]>),
    shift: (u32, u64, Option<[u8; 16]>),
    mins: Vec<[u8; 16]>,
    nfix: u32,
}

fn pair_mask(c: &Ctx, a: usize, b: usize) -> u128 {
    c.clm[a] & c.clm[b]
}

/// lines closed by the treatment of column s (or nothing if s = 16)
fn s_mask(c: &Ctx, t: usize) -> u128 {
    let s = c.s;
    if t == s {
        c.clm[s] | c.clm[s + 32]
    } else {
        let mut m = c.clm[s];
        for z in 0..3 {
            m |= pair_mask(c, s + 16 * (z + 1), t + 16 * z);
        }
        m
    }
}

fn col_mask(c: &Ctx, a: usize, b: usize) -> u128 {
    if a == b {
        c.clm[a + 16] | c.clm[a + 48]
    } else {
        (0..4).fold(0, |m, z| m | pair_mask(c, a + 16 * z, b + 16 * z))
    }
}

fn upd(b: &mut (u32, u64, Option<[u8; 16]>), n: u32, p: &[u8; 16]) {
    if n < b.0 {
        *b = (n, 0, Some(*p));
    }
    if n == b.0 {
        b.1 += 1;
    }
}

fn leaf(c: &mut Ctx, p: &[u8; 16], closed: u128) {
    c.leaves += 1;
    let open = c.all & !closed;
    let n = open.count_ones();
    if c.s < 16 && c.nfix == 0 {
        upd(&mut c.pure, n, p);
    }
    if c.s < 16 && p[c.s] as usize != c.s {
        upd(&mut c.shift, n, p);
    }
    if n < c.best {
        c.mins.clear();
    }
    if n <= c.best {
        c.mins.push(*p);
    }
    if n < c.best {
        c.best = n;
        c.best_n = 0;
        c.best_ex = Some(*p);
    }
    if n == c.best {
        c.best_n += 1;
    }
    if n < c.best_free + 7 {
        let f = n - (0..64).map(|i| (open & c.clm[i]).count_ones()).max().unwrap();
        if f < c.best_free {
            c.best_free = f;
            c.best_free_ex = Some(*p);
        }
    }
    if (0..16).all(|x| p[15 - x] as usize == 15 - p[x] as usize) {
        if n < c.sym_best {
            c.sym_best = n;
            c.sym_n = 0;
            c.sym_ex = Some(*p);
        }
        if n == c.sym_best {
            c.sym_n += 1;
        }
    }
}

fn rec(c: &mut Ctx, p: &mut [u8; 16], used: u16, closed: u128) {
    if used == 0xFFFF {
        leaf(c, p, closed);
        return;
    }
    let a = (!used).trailing_zeros() as usize;
    p[a] = a as u8;
    c.nfix += 1;
    rec(c, p, used | 1 << a, closed | col_mask(c, a, a));
    c.nfix -= 1;
    for b in a + 1..16 {
        if used >> b & 1 == 0 {
            p[a] = b as u8;
            p[b] = a as u8;
            rec(c, p, used | 1 << a | 1 << b, closed | col_mask(c, a, b));
        }
    }
}

fn kinds(open: u128) -> String {
    let g = geo();
    let (mut v, mut f, mut r) = (0, 0, 0);
    for i in 0..76 {
        if open >> i & 1 == 1 {
            let cells: Vec<usize> = (0..64).filter(|&k| g.lines[i] >> k & 1 == 1).collect();
            if cells.iter().all(|&k| k & 15 == cells[0] & 15) {
                v += 1;
            } else if cells.iter().all(|&k| k >> 4 == cells[0] >> 4) {
                f += 1;
            } else {
                r += 1;
            }
        }
    }
    format!("flat {f}, rising {r}, vertical {v}")
}

fn closed_of(c: &Ctx, p: &[u8; 16]) -> u128 {
    let mut m = if c.s < 16 { s_mask(c, p[c.s] as usize) } else { 0 };
    for a in 0..16 {
        let b = p[a] as usize;
        if a != c.s && b != c.s && b >= a {
            m |= col_mask(c, a, b);
        }
    }
    m
}

fn show(c: &Ctx, p: &[u8; 16]) -> String {
    let mut out = String::new();
    for a in 0..16 {
        let b = p[a] as usize;
        if a == c.s {
            out += &if b == a { format!("{a:x}=X0,2 ") } else { format!("{a:x}~{b:x}(shift) ") };
        } else if b == c.s {
        } else if b == a {
            out += &format!("{a:x}=top ");
        } else if b > a {
            out += &format!("{a:x}{b:x} ");
        }
    }
    let open = c.all & !closed_of(c, p);
    let g = geo();
    let lines: Vec<String> = (0..76)
        .filter(|&i| open >> i & 1 == 1)
        .map(|i| (0..64).filter(|&k| g.lines[i] >> k & 1 == 1).map(|k| format!("{:x}{}", k & 15, k >> 4)).collect::<Vec<_>>().join("-"))
        .collect();
    format!("{out}\n    open ({}): {}\n    {}", open.count_ones(), kinds(open), lines.join(" "))
}

fn run(s: usize) -> Ctx {
    let g = geo();
    let mut c = Ctx { clm: [0; 64], all: (1u128 << 76) - 1, s, leaves: 0, best: 99, best_n: 0, best_ex: None, best_free: 99, best_free_ex: None, sym_best: 99, sym_ex: None, sym_n: 0, pure: (99, 0, None), shift: (99, 0, None), mins: Vec::new(), nfix: 0 };
    for i in 0..64 {
        c.clm[i] = g.cell_line_mask[i];
    }
    let mut p = [0u8; 16];
    if s == 16 {
        rec(&mut c, &mut p, 0, 0);
        return c;
    }
    for t in 0..16 {
        p[s] = t as u8;
        p[t] = s as u8;
        let m = s_mask(&c, t);
        rec(&mut c, &mut p, 1 << s | 1 << t, m);
    }
    c
}

fn main() {
    let t0 = std::time::Instant::now();
    for (name, s) in [("no first stone (idea 31 check, O's view)", 16), ("corner (0,0)", 0), ("edge (1,0)", 1), ("centre (1,1)", 5)] {
        let c = run(s);
        println!("== {name}: {} pairings, min open {} ({} pairings), with one ideal free stone {}; point-symmetric min {} ({} pairings)  [{:.1} s]", c.leaves, c.best, c.best_n, c.best_free, c.sym_best, c.sym_n, t0.elapsed().as_secs_f64());
        if s < 16 {
            println!("  best:      {}", show(&c, &c.best_ex.unwrap()));
                        println!("  only same-height pairs besides s: min {} ({} pairings): {}", c.pure.0, c.pure.1, show(&c, &c.pure.2.unwrap()));
            println!("  s shifted with a partner column: min {} ({} pairings): {}", c.shift.0, c.shift.1, show(&c, &c.shift.2.unwrap()));
            let mut pm = [0u8; 16];
            for a in 0..16 {
                pm[a] = 15 - a as u8;
            }
            println!("  pure point mirror (s shifted with its mirror column): {}", show(&c, &pm));
            let mut kinds = std::collections::BTreeMap::new();
            for m in &c.mins {
                let top = (0..16).filter(|&a| a != s && m[a] as usize == a).count();
                *kinds.entry((m[s] as usize == s, top)).or_insert(0) += 1;
            }
            println!("  minimisers by (s self-paired, number of other top columns): {kinds:?}");
        }
    }
}
