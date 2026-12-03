//! Bitboard representation of Connect Four 3D (4x4x4 with gravity).
//!
//! Cell index `i = x + 4*y + 16*z`; column `c = x + 4*y = i & 15`; layer `z = i >> 4`.
//! Bits 0..15 are the bottom layer, 48..63 the top layer (same layout as Romen/Deutrich).

use std::sync::OnceLock;

pub const LAYER0: u64 = 0xFFFF;
pub const ALL: u64 = !0;

#[inline(always)]
pub const fn bit(i: usize) -> u64 {
    1u64 << i
}

/// Geometry tables: the 76 winning lines and the lines through each cell.
pub struct Geometry {
    pub lines: Vec<u64>,
    /// For each cell, the lines containing it (4 or 7 of them).
    pub cell_lines: [[u64; 7]; 64],
    pub cell_nlines: [u8; 64],
    /// For each cell, the line indices containing it.
    pub cell_line_idx: [[u8; 7]; 64],
    /// Line through two distinct cells (index into `lines`), or 255.
    pub pair_line: Vec<u8>,
    /// Bitmask (over line indices) of the lines through each cell.
    pub cell_line_mask: [u128; 64],
    /// col_above_mask[c][h]: lines through some cell of column c at height >= h.
    pub col_above_mask: [[u128; 5]; 16],
}

fn build_geometry() -> Geometry {
    let mut lines = Vec::new();
    let dirs: Vec<(i32, i32, i32)> = {
        let mut v = Vec::new();
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    if (dx, dy, dz) == (0, 0, 0) {
                        continue;
                    }
                    // keep one of each opposite pair
                    let first_nonzero = if dz != 0 { dz } else if dy != 0 { dy } else { dx };
                    if first_nonzero > 0 {
                        v.push((dx, dy, dz));
                    }
                }
            }
        }
        v
    };
    assert_eq!(dirs.len(), 13);
    let inb = |v: i32| (0..4).contains(&v);
    for z in 0..4 {
        for y in 0..4 {
            for x in 0..4 {
                for &(dx, dy, dz) in &dirs {
                    // start cell: previous cell must be out of bounds
                    if inb(x - dx) && inb(y - dy) && inb(z - dz) {
                        continue;
                    }
                    let mut m = 0u64;
                    let mut ok = true;
                    for k in 0..4 {
                        let (a, b, c) = (x + k * dx, y + k * dy, z + k * dz);
                        if !(inb(a) && inb(b) && inb(c)) {
                            ok = false;
                            break;
                        }
                        m |= bit((a + 4 * b + 16 * c) as usize);
                    }
                    if ok {
                        lines.push(m);
                    }
                }
            }
        }
    }
    lines.sort();
    lines.dedup();
    assert_eq!(lines.len(), 76);
    // Re-order the lines group by group (see GROUPS) so that `lines_within`
    // can extract line bits with pext.
    let mut ordered = Vec::new();
    for &(base, s) in &GROUPS {
        let mut b = base;
        while b != 0 {
            let i = b.trailing_zeros();
            b &= b - 1;
            let l = (0..4).fold(0u64, |acc, k| acc | 1u64 << (i + k * s));
            assert!(lines.contains(&l));
            ordered.push(l);
        }
    }
    assert_eq!(ordered.len(), 76);
    let lines = ordered;
    // the per-cell tables hold only the active lines (`set_active_lines`)
    let act = active_mask();
    let mut cell_lines = [[0u64; 7]; 64];
    let mut cell_nlines = [0u8; 64];
    let mut cell_line_idx = [[0u8; 7]; 64];
    for (li, &l) in lines.iter().enumerate().filter(|&(li, _)| act >> li & 1 == 1) {
        for c in 0..64 {
            if l & bit(c) != 0 {
                let n = cell_nlines[c] as usize;
                cell_lines[c][n] = l;
                cell_line_idx[c][n] = li as u8;
                cell_nlines[c] += 1;
            }
        }
    }
    let mut pair_line = vec![255u8; 64 * 64];
    for (li, &l) in lines.iter().enumerate().filter(|&(li, _)| act >> li & 1 == 1) {
        for a in 0..64 {
            for b in 0..64 {
                if a != b && l & bit(a) != 0 && l & bit(b) != 0 {
                    pair_line[a * 64 + b] = li as u8;
                }
            }
        }
    }
    let mut cell_line_mask = [0u128; 64];
    for (li, &l) in lines.iter().enumerate().filter(|&(li, _)| act >> li & 1 == 1) {
        for c in 0..64 {
            if l & bit(c) != 0 {
                cell_line_mask[c] |= 1u128 << li;
            }
        }
    }
    let mut col_above_mask = [[0u128; 5]; 16];
    for c in 0..16 {
        for h in 0..4 {
            for z in h..4 {
                col_above_mask[c][h] |= cell_line_mask[c + 16 * z];
            }
        }
    }
    Geometry { lines, cell_lines, cell_nlines, cell_line_idx, pair_line, cell_line_mask, col_above_mask }
}

static GEO: OnceLock<Geometry> = OnceLock::new();

pub fn geo() -> &'static Geometry {
    GEO.get_or_init(build_geometry)
}

// ---------------------------------------------------------------------------
// Bit-parallel line detection. Every line spans the board completely, so each
// direction group is "base mask B, stride s": line = {b, b+s, b+2s, b+3s}.
// ---------------------------------------------------------------------------

pub const GROUPS: [(u64, u32); 13] = [
    (0x1111_1111_1111_1111, 1),  // x
    (0x000F_000F_000F_000F, 4),  // y
    (0x0000_0000_0000_FFFF, 16), // z
    (0x0001_0001_0001_0001, 5),  // xy diag
    (0x0008_0008_0008_0008, 3),  // xy anti
    (0x0000_0000_0000_1111, 17), // xz diag
    (0x0000_0000_0000_8888, 15), // xz anti
    (0x0000_0000_0000_000F, 20), // yz diag
    (0x0000_0000_0000_F000, 12), // yz anti
    (0x0000_0000_0000_0001, 21), // space diagonals
    (0x0000_0000_0000_0008, 19),
    (0x0000_0000_0000_1000, 13),
    (0x0000_0000_0000_8000, 11),
];

/// The 13 direction groups padded to 16 lanes (base 0, stride 1), so that
/// loops over them vectorize (AVX2 / AVX-512 variable shifts).
pub const LANES: ([u64; 16], [u64; 16]) = {
    let mut b = [0u64; 16];
    let mut s = [1u64; 16];
    let mut i = 0;
    while i < 13 {
        b[i] = GROUPS[i].0;
        s[i] = GROUPS[i].1 as u64;
        i += 1;
    }
    (b, s)
};

// ---------------------------------------------------------------------------
// Active lines (idea 32): the game may be played with only some direction
// groups counting as wins. Default: all 76 lines. Set once, before the first
// use of `geo()`, with `set_active_lines`.
// ---------------------------------------------------------------------------

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

macro_rules! act_bases {
    ($($i:literal)*) => { [$(AtomicU64::new(LANES.0[$i])),*] };
}
static ACT_BASES: [AtomicU64; 16] = act_bases!(0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15);
static ACT_MASK: [AtomicU64; 2] = [AtomicU64::new(!0), AtomicU64::new((1 << 12) - 1)];

/// Direction groups of a class letter: 'x', 'y' flat rows, 'v' vertical,
/// 'f' floor diagonals, 's' slanted diagonals of the vertical planes, 'd'
/// space diagonals; 'h' = x, y, f; 'r' = s, d.
fn class_groups(c: char) -> &'static [usize] {
    match c {
        'x' => &[0],
        'y' => &[1],
        'v' => &[2],
        'f' => &[3, 4],
        's' => &[5, 6, 7, 8],
        'd' => &[9, 10, 11, 12],
        'h' => &[0, 1, 3, 4],
        'r' => &[5, 6, 7, 8, 9, 10, 11, 12],
        _ => panic!("unknown line class {c}"),
    }
}

/// Lets only the lines of the given classes count (see `class_groups`).
/// Must be called before the first use of `geo()`.
pub fn set_active_lines(classes: &str) {
    assert!(GEO.get().is_none(), "set_active_lines after geo()");
    let mut on = [false; 13];
    for c in classes.chars() {
        for &g in class_groups(c) {
            on[g] = true;
        }
    }
    let mut mask = 0u128;
    let mut off = 0;
    for (g, &(base, _)) in GROUPS.iter().enumerate() {
        let n = base.count_ones();
        if on[g] {
            mask |= ((1u128 << n) - 1) << off;
        }
        ACT_BASES[g].store(if on[g] { base } else { 0 }, Relaxed);
        off += n;
    }
    ACT_MASK[0].store(mask as u64, Relaxed);
    ACT_MASK[1].store((mask >> 64) as u64, Relaxed);
}

/// Bitmask over line indices of the active lines.
#[inline(always)]
pub fn active_mask() -> u128 {
    ACT_MASK[0].load(Relaxed) as u128 | (ACT_MASK[1].load(Relaxed) as u128) << 64
}

/// Bases of the 16 lanes, 0 for inactive groups.
#[inline(always)]
pub fn active_bases() -> [u64; 16] {
    std::array::from_fn(|i| ACT_BASES[i].load(Relaxed))
}

/// Bitmask over line indices of the lines fully contained in `b`.
#[inline]
pub fn lines_within(b: u64) -> u128 {
    // the shifts in 16 vectorizable lanes, then one pext per group
    let (shifts, bases) = (LANES.1, active_bases());
    let mut full = [0u64; 16];
    for i in 0..16 {
        let s = shifts[i];
        full[i] = b & (b >> s) & (b >> (2 * s)) & (b >> (3 * s)) & bases[i];
    }
    // groups 0..2 hold 16 lines each, 3..8 four, 9..12 one
    let lo = pext(full[0], GROUPS[0].0) | pext(full[1], GROUPS[1].0) << 16 | pext(full[2], GROUPS[2].0) << 32 | pext(full[3], GROUPS[3].0) << 48 | pext(full[4], GROUPS[4].0) << 52 | pext(full[5], GROUPS[5].0) << 56 | pext(full[6], GROUPS[6].0) << 60;
    let hi = pext(full[7], GROUPS[7].0) | pext(full[8], GROUPS[8].0) << 4 | ((full[9] != 0) as u64) << 8 | ((full[10] != 0) as u64) << 9 | ((full[11] != 0) as u64) << 10 | ((full[12] != 0) as u64) << 11;
    (lo as u128 | (hi as u128) << 64) & active_mask()
}

/// Scalar version of `lines_within` (reference for tests and benchmarks).
pub fn lines_within_scalar(b: u64) -> u128 {
    let mut m = 0u128;
    let mut off = 0;
    for &(base, s) in &GROUPS {
        let full = b & (b >> s) & (b >> (2 * s)) & (b >> (3 * s)) & base;
        m |= (pext(full, base) as u128) << off;
        off += base.count_ones();
    }
    m
}

#[inline(always)]
pub fn pext(v: u64, mask: u64) -> u64 {
    #[cfg(target_feature = "bmi2")]
    {
        // SAFETY: guarded by the target feature.
        unsafe { std::arch::x86_64::_pext_u64(v, mask) }
    }
    #[cfg(not(target_feature = "bmi2"))]
    {
        let (mut r, mut m, mut k) = (0u64, mask, 0);
        while m != 0 {
            let i = m.trailing_zeros();
            r |= (v >> i & 1) << k;
            k += 1;
            m &= m - 1;
        }
        r
    }
}

/// Replicates a 16-bit column mask to all four layers.
#[inline(always)]
pub const fn rep(cols: u64) -> u64 {
    cols * 0x0001_0001_0001_0001
}

/// True if `b` contains four in a line.
#[inline]
pub fn has_line(b: u64) -> bool {
    let mut acc = 0u64;
    for (i, &(_, s)) in GROUPS.iter().enumerate() {
        acc |= b & (b >> s) & (b >> (2 * s)) & (b >> (3 * s)) & ACT_BASES[i].load(Relaxed);
    }
    acc != 0
}

/// Cells `t` such that `t` together with three cells of `p` forms a line
/// (the returned set may contain occupied cells; callers mask with empty).
#[inline]
pub fn threat_cells(p: u64) -> u64 {
    // 16 lanes so that this vectorizes (see `LANES`)
    let (shifts, bases) = (LANES.1, active_bases());
    let mut t = [0u64; 16];
    for i in 0..16 {
        let (base, s) = (bases[i], shifts[i]);
        let q0 = p & base;
        let q1 = (p >> s) & base;
        let q2 = (p >> (2 * s)) & base;
        let q3 = (p >> (3 * s)) & base;
        t[i] = (q1 & q2 & q3) | (q0 & q2 & q3) << s | (q0 & q1 & q3) << (2 * s) | (q0 & q1 & q2) << (3 * s);
    }
    t.iter().fold(0, |a, &v| a | v)
}

/// Scalar version of `threat_cells` (reference for tests and benchmarks).
pub fn threat_cells_scalar(p: u64) -> u64 {
    let mut t = 0u64;
    for &(base, s) in &GROUPS {
        let q0 = p & base;
        let q1 = (p >> s) & base;
        let q2 = (p >> (2 * s)) & base;
        let q3 = (p >> (3 * s)) & base;
        t |= q1 & q2 & q3;
        t |= (q0 & q2 & q3) << s;
        t |= (q0 & q1 & q3) << (2 * s);
        t |= (q0 & q1 & q2) << (3 * s);
    }
    t
}

// ---------------------------------------------------------------------------
// Symmetries (dihedral group of the horizontal 4x4 square, applied per layer)
// ---------------------------------------------------------------------------

#[inline(always)]
pub fn flip_lr(b: u64) -> u64 {
    ((b & 0x8888_8888_8888_8888) >> 3)
        | ((b & 0x4444_4444_4444_4444) >> 1)
        | ((b & 0x2222_2222_2222_2222) << 1)
        | ((b & 0x1111_1111_1111_1111) << 3)
}

#[inline(always)]
pub fn flip_ud(b: u64) -> u64 {
    ((b & 0xF000_F000_F000_F000) >> 12)
        | ((b & 0x0F00_0F00_0F00_0F00) >> 4)
        | ((b & 0x00F0_00F0_00F0_00F0) << 4)
        | ((b & 0x000F_000F_000F_000F) << 12)
}

/// Transpose x <-> y in every layer (delta swaps).
#[inline(always)]
pub fn transpose(mut b: u64) -> u64 {
    let t = (b ^ (b >> 3)) & 0x0A0A_0A0A_0A0A_0A0A;
    b ^= t ^ (t << 3);
    let t = (b ^ (b >> 6)) & 0x00CC_00CC_00CC_00CC;
    b ^= t ^ (t << 6);
    b
}

#[inline(always)]
pub fn apply_sym(s: usize, mut b: u64) -> u64 {
    if s & 1 != 0 {
        b = flip_lr(b);
    }
    if s & 2 != 0 {
        b = flip_ud(b);
    }
    if s & 4 != 0 {
        b = transpose(b);
    }
    b
}

// ---------------------------------------------------------------------------
// Position
// ---------------------------------------------------------------------------

/// A position. Player 0 ("X", white) moves first.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Pos {
    pub stones: [u64; 2],
    /// Threat cells (empty cells completing a line of 3) for each player.
    pub threats: [u64; 2],
    pub moves: u32,
}

impl Pos {
    pub fn new() -> Self {
        Self::default()
    }

    #[inline(always)]
    pub fn side(&self) -> usize {
        (self.moves & 1) as usize
    }
    #[inline(always)]
    pub fn occ(&self) -> u64 {
        self.stones[0] | self.stones[1]
    }
    /// Empty cells whose cell below is occupied (or on the bottom layer).
    #[inline(always)]
    pub fn playable(&self) -> u64 {
        let o = self.occ();
        !o & ((o << 16) | LAYER0)
    }
    /// Cell index of the next free cell in column `c`, if any.
    pub fn cell_in_column(&self, c: usize) -> Option<usize> {
        let p = self.playable();
        (0..4).map(|z| c + 16 * z).find(|&i| p & bit(i) != 0)
    }
    #[inline(always)]
    pub fn is_winning_cell(&self, cell: usize) -> bool {
        self.threats[self.side()] & bit(cell) != 0
    }

    /// Plays the side to move on `cell` (which must be playable). Does not check wins.
    #[inline(always)]
    pub fn play(&self, cell: usize) -> Pos {
        let g = geo();
        let p = self.side();
        let b = bit(cell);
        let mut n = *self;
        n.stones[p] |= b;
        let own = n.stones[p];
        let occ = n.occ();
        let ls = &g.cell_lines[cell];
        for &l in &ls[..g.cell_nlines[cell] as usize] {
            let o = own & l;
            if o.count_ones() == 3 {
                let rest = l & !o;
                if rest & occ == 0 {
                    n.threats[p] |= rest;
                }
            }
        }
        n.threats[0] &= !b;
        n.threats[1] &= !b;
        n.moves += 1;
        n
    }

    /// Recomputes threats from scratch (for validation).
    pub fn recompute_threats(&self) -> [u64; 2] {
        let e = !self.occ();
        [threat_cells(self.stones[0]) & e, threat_cells(self.stones[1]) & e]
    }

    /// Parses a move sequence of hex column digits ("0".."f"), e.g. "0fc348".
    /// Position from the two stone sets (side to move from the stone count).
    pub fn from_stones(x: u64, o: u64) -> Pos {
        let mut p = Pos { stones: [x, o], threats: [0, 0], moves: (x | o).count_ones() };
        p.threats = p.recompute_threats();
        p
    }

    pub fn from_moves(s: &str) -> Result<Pos, String> {
        let mut p = Pos::new();
        for ch in s.chars().filter(|c| !c.is_whitespace()) {
            let c = ch.to_digit(16).ok_or_else(|| format!("bad column {ch}"))? as usize;
            let cell = p.cell_in_column(c).ok_or_else(|| format!("column {ch} full"))?;
            if p.is_winning_cell(cell) {
                return Err(format!("move {ch} wins the game"));
            }
            p = p.play(cell);
        }
        Ok(p)
    }

    pub fn to_string_board(&self) -> String {
        let mut s = String::new();
        for z in (0..4).rev() {
            s += &format!("z={z}\n");
            for y in 0..4 {
                for x in 0..4 {
                    let i = x + 4 * y + 16 * z;
                    let ch = if self.stones[0] & bit(i) != 0 {
                        'X'
                    } else if self.stones[1] & bit(i) != 0 {
                        'O'
                    } else {
                        '.'
                    };
                    s.push(ch);
                    s.push(' ');
                }
                s.push('\n');
            }
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_count_and_incidence() {
        let g = geo();
        assert_eq!(g.lines.len(), 76);
        let corners = [0usize, 3, 12, 15, 48, 51, 60, 63];
        for c in 0..64 {
            let expect = if corners.contains(&c) || [21, 22, 25, 26, 37, 38, 41, 42].contains(&c) { 7 } else { 4 };
            assert_eq!(g.cell_nlines[c] as usize, expect, "cell {c}");
        }
    }

    #[test]
    fn bitparallel_matches_lines() {
        let g = geo();
        for &l in &g.lines {
            assert!(has_line(l));
            for c in 0..64 {
                if l & bit(c) != 0 {
                    assert!(!has_line(l & !bit(c)));
                    assert!(threat_cells(l & !bit(c)) & bit(c) != 0);
                }
            }
        }
        // random check
        let mut r = crate::rng::Rng::new(1);
        for _ in 0..20000 {
            let b = r.next() & r.next();
            let slow_has = g.lines.iter().any(|&l| b & l == l);
            assert_eq!(slow_has, has_line(b));
            let mut slow_t = 0;
            for &l in &g.lines {
                if (b & l).count_ones() == 3 {
                    slow_t |= l & !b;
                }
            }
            assert_eq!(slow_t & !b, threat_cells(b) & !b);
            let slow_w: u128 = g.lines.iter().enumerate().map(|(i, &l)| ((l & b == l) as u128) << i).sum();
            assert_eq!(slow_w, lines_within(b));
        }
    }

    #[test]
    fn symmetries_preserve_lines() {
        let g = geo();
        for s in 0..8 {
            let mut img: Vec<u64> = g.lines.iter().map(|&l| apply_sym(s, l)).collect();
            img.sort();
            let mut sorted = g.lines.clone();
            sorted.sort();
            assert_eq!(img, sorted);
        }
        let mut seen: Vec<u64> = (0..8).map(|s| apply_sym(s, 0b10 | (1 << 20) | (1 << 39))).collect();
        seen.sort();
        seen.dedup();
        assert_eq!(seen.len(), 8);
    }

    #[test]
    fn incremental_threats() {
        let mut r = crate::rng::Rng::new(7);
        for _ in 0..2000 {
            let mut p = Pos::new();
            loop {
                let pl = p.playable();
                if pl == 0 {
                    break;
                }
                let cells: Vec<usize> = (0..64).filter(|&i| pl & bit(i) != 0).collect();
                let c = cells[r.below(cells.len() as u64) as usize];
                if p.is_winning_cell(c) {
                    break;
                }
                p = p.play(c);
                assert_eq!(p.threats, p.recompute_threats());
            }
        }
    }
}

#[cfg(test)]
mod lane_tests {
    use super::*;

    #[test]
    fn vectorized_kernels_match_scalar() {
        let mut rng = crate::rng::Rng::new(9);
        for _ in 0..200_000 {
            let (a, b) = (rng.next(), rng.next());
            let (x, o) = (a & !b, b & !a);
            assert_eq!(threat_cells(x), threat_cells_scalar(x));
            assert_eq!(lines_within(x), lines_within_scalar(x));
            assert_eq!(lines_within(!o), lines_within_scalar(!o));
            // live cells: union of the lines that do not hold both colours
            let mut live = 0u64;
            for &l in &geo().lines {
                if l & x == 0 || l & o == 0 {
                    live |= l;
                }
            }
            assert_eq!(crate::ntt::live_cells(x, o), live);
        }
    }
}
