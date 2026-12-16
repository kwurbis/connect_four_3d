//! Transposition table with exact 128-bit keys and *normalised* positions.
//!
//! Normalisation (dead-stone erasure): a line containing stones of both
//! players is dead forever. A stone whose lines are all dead can never matter
//! again except for gravity (it fills its cell). The value of a position only
//! depends on the occupancy and on the contents of the live lines, so we key
//! the table on (occupancy, colours of the stones in live lines, which other
//! stones are "neutral"). Two positions with the same key have the same live
//! lines with the same contents (a line through a neutral stone is dead in
//! both), hence the same game value.
//!
//! Keys are canonicalised over the 8 symmetries, encoded per column into
//! 7 bits (121 states: height 0..4 and one of {X, O, neutral} per stone),
//! mixed with a bijection on 128 bits; the top bits index the table and the
//! rest is stored as a tag, so lookups are exact (no hash collisions).

use crate::board::{apply_sym, Pos};
use crate::solver::Table;

#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::{__m128i, _mm_load_si128, _mm_store_si128};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyMode {
    /// Plain canonical position (same information as Romen's compact key).
    Plain,
    /// Dead stones erased.
    Normalized,
    /// Dead stones erased, and the dead cells at the top of every column
    /// (pure tempo moves) pooled: only their number matters.
    Tempo,
}

/// Union of all live lines (lines that do not contain stones of both players).
#[inline(always)]
pub fn live_cells(x: u64, o: u64) -> u64 {
    // 16 lanes (13 groups + padding with base 0) so that this vectorizes
    let (shifts, bases) = (crate::board::LANES.1, crate::board::active_bases());
    let mut r = [0u64; 16];
    for i in 0..16 {
        let (base, s) = (bases[i], shifts[i]);
        let hx = (x | (x >> s) | (x >> (2 * s)) | (x >> (3 * s))) & base;
        let ho = (o | (o >> s) | (o >> (2 * s)) | (o >> (3 * s))) & base;
        let alive = base & !(hx & ho);
        r[i] = alive | (alive << s) | (alive << (2 * s)) | (alive << (3 * s));
    }
    r.iter().fold(0, |a, &v| a | v)
}

/// Normalised (occupancy, X stones, neutral stones, pooled tempo moves).
///
/// Tempo pooling: a cell is dead if no live line passes through it. The
/// maximal run of dead cells at the top of a column can never influence a
/// line, and filling it never enables a live cell, so its empty cells are
/// just "pass" moves. They are marked occupied+neutral and only their total
/// number `t` is kept (the side to move is then (stones - t) mod 2, still
/// derivable from the key).
#[inline(always)]
pub fn normalized(pos: &Pos, mode: KeyMode) -> (u64, u64, u64, u32) {
    let (x, o) = (pos.stones[0], pos.stones[1]);
    let occ = x | o;
    match mode {
        KeyMode::Plain => (occ, x, 0, 0),
        KeyMode::Normalized => {
            let live = live_cells(x, o);
            (occ, x & live, occ & !live, 0)
        }
        KeyMode::Tempo => {
            let live = live_cells(x, o);
            let d = !live;
            let t3 = d & 0xFFFF_0000_0000_0000;
            let t2 = d & (t3 >> 16);
            let t1 = d & (t2 >> 16);
            let t0 = d & (t1 >> 16);
            let td = t3 | t2 | t1 | t0;
            // Only columns whose cells below the dead top run are all filled
            // ("open" columns) are pooled. In the other columns the run is
            // entirely empty and stays as it is: marking it occupied would
            // leave a gap below it, and the gravity-based encodings of the
            // key are not injective on occupancies with gaps.
            let e = !td & !occ;
            let closed = (e | (e >> 16) | (e >> 32) | (e >> 48)) & 0xFFFF;
            let open_t = td & !(closed * 0x0001_0001_0001_0001);
            let t = (open_t & !occ).count_ones();
            (occ | open_t, x & live, (occ & !live) | open_t, t)
        }
    }
}

/// Canonical 128-bit key of a position.
///
/// Up to 40 (normalised) stones: low 80 bits are Romen's compact board of
/// (occupancy, live X stones), bits 80.. are the neutral flags of the stones
/// (pext over the occupancy, one bit per stone), bits 120..126 the pooled
/// tempo count, bit 127 clear. With more stones (and some neutral ones):
/// per-column base-3 encoding (7 bits per column, 112 bits), tempo count in
/// bits 112..118, bit 127 set.
#[inline(always)]
pub fn key(pos: &Pos, mode: KeyMode) -> u128 {
    key_sym(pos, mode, true)
}

/// As `key`; without symmetry canonicalisation when `syms` is false (keys
/// stay exact, only symmetric positions are no longer merged).
#[inline(always)]
pub fn key_sym(pos: &Pos, mode: KeyMode, syms: bool) -> u128 {
    let (occ, x, n, t) = normalized(pos, mode);
    let small = occ.count_ones() <= 40;
    let (os, xs) = if syms { (all_syms(occ), all_syms(x)) } else { ([occ; 8], [x; 8]) };
    let nsym = if syms { 8 } else { 1 };
    let compact = |s: usize| -> u128 {
        let o = os[s];
        let board = xs[s] | (!o & ((o << 16) | 0xFFFF));
        ((o >> 48) as u128) << 64 | board as u128
    };
    let mut best = compact(0);
    let mut best_s = 0;
    let mut tie = false;
    for s in 1..nsym {
        let k = compact(s);
        if k < best {
            best = k;
            best_s = s;
            tie = false;
        } else if k == best {
            tie = true;
        }
    }
    if n == 0 {
        return best | (t as u128) << 120;
    }
    if !small {
        let enc = |s: usize| key_columns(os[s], xs[s], apply_sym(s, n));
        let mut k = enc(best_s);
        if tie {
            for s in 0..nsym {
                if s != best_s && compact(s) == best {
                    k = k.min(enc(s));
                }
            }
        }
        return k | (t as u128) << 112 | 1u128 << 127;
    }
    let nflags = |s: usize| pext(apply_sym(s, n), os[s]);
    let mut nf = nflags(best_s);
    if tie {
        for s in 0..nsym {
            if s != best_s && compact(s) == best {
                nf = nf.min(nflags(s));
            }
        }
    }
    best | (nf as u128) << 80 | (t as u128) << 120
}

/// The 8 symmetric images, indexed like `apply_sym`.
#[inline(always)]
fn all_syms(b: u64) -> [u64; 8] {
    use crate::board::{flip_lr, flip_ud, transpose};
    let l = flip_lr(b);
    let u = flip_ud(b);
    let lu = flip_ud(l);
    [b, l, u, lu, transpose(b), transpose(l), transpose(u), transpose(lu)]
}

fn code_table() -> &'static [u8; 4096] {
    static T: std::sync::OnceLock<[u8; 4096]> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        let mut t = [0u8; 4096];
        let offset = [0u32, 1, 4, 13, 40];
        for h in 0..=4usize {
            let o = (1u32 << h) - 1;
            for xn in 0..16u32 {
                for nn in 0..16u32 {
                    if xn & !o != 0 || nn & !o != 0 || xn & nn != 0 {
                        continue;
                    }
                    let mut v = 0;
                    for z in (0..h).rev() {
                        let d = if nn >> z & 1 == 1 { 2 } else { xn >> z & 1 };
                        v = v * 3 + d;
                    }
                    t[((o << 8) | (xn << 4) | nn) as usize] = (offset[h] + v) as u8;
                }
            }
        }
        t
    })
}

/// Column-major reordering: bit (column c, layer z) -> bit 4c + z.
#[inline(always)]
fn column_major(b: u64) -> u64 {
    #[cfg(target_feature = "bmi2")]
    unsafe {
        use std::arch::x86_64::_pdep_u64;
        let m = 0x1111_1111_1111_1111u64;
        _pdep_u64(b & 0xFFFF, m)
            | _pdep_u64((b >> 16) & 0xFFFF, m << 1)
            | _pdep_u64((b >> 32) & 0xFFFF, m << 2)
            | _pdep_u64(b >> 48, m << 3)
    }
    #[cfg(not(target_feature = "bmi2"))]
    {
        let mut r = 0;
        for i in 0..64 {
            if b >> i & 1 == 1 {
                r |= 1 << (4 * (i & 15) + (i >> 4));
            }
        }
        r
    }
}

/// Exact per-column encoding (121 states per column) of (occupancy, X,
/// neutral): column c gets the code sum_z 3^z (occ_z + x_z + 2 n_z) in bits
/// 7c..7c+6 (equal to the table code of `key_columns_table`, see the test).
/// All 16 columns are computed at once in byte lanes.
#[inline(always)]
fn key_columns(occ: u64, x: u64, n: u64) -> u128 {
    #[cfg(target_feature = "bmi2")]
    {
        use std::arch::x86_64::{_pdep_u64, _pext_u64};
        const B: u64 = 0x0101_0101_0101_0101;
        // digit per cell: empty 0, O 1, X 2, neutral 3 = b0 + 2 b1
        let b0 = occ & !x;
        let b1 = x | n;
        let (mut lo, mut hi) = (0u64, 0u64);
        let mut w = 1u64;
        for z in 0..4 {
            let (p0, p1) = ((b0 >> (16 * z)) & 0xFFFF, (b1 >> (16 * z)) & 0xFFFF);
            // SAFETY: guarded by the target feature
            unsafe {
                lo += w * (_pdep_u64(p0 & 0xFF, B) + 2 * _pdep_u64(p1 & 0xFF, B));
                hi += w * (_pdep_u64(p0 >> 8, B) + 2 * _pdep_u64(p1 >> 8, B));
            }
            w *= 3;
        }
        // SAFETY: guarded by the target feature
        let (l, h) = unsafe { (_pext_u64(lo, 0x7F7F_7F7F_7F7F_7F7F), _pext_u64(hi, 0x7F7F_7F7F_7F7F_7F7F)) };
        l as u128 | (h as u128) << 56
    }
    #[cfg(not(target_feature = "bmi2"))]
    key_columns_table(occ, x, n)
}

/// Table version of `key_columns`.
#[cfg_attr(target_feature = "bmi2", allow(dead_code))]
fn key_columns_table(occ: u64, x: u64, n: u64) -> u128 {
    let (o, x, n) = (column_major(occ), column_major(x), column_major(n));
    let tab = code_table();
    let mut k = 0u128;
    for c in 0..16 {
        let idx = ((o >> (4 * c) & 15) << 8) | ((x >> (4 * c) & 15) << 4) | (n >> (4 * c) & 15);
        k |= (tab[idx as usize] as u128) << (7 * c);
    }
    k
}

#[inline(always)]
fn pext(v: u64, mask: u64) -> u64 {
    #[cfg(target_feature = "bmi2")]
    unsafe {
        std::arch::x86_64::_pext_u64(v, mask)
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

#[cfg(test)]
#[test]
fn key_columns_matches_table() {
    let mut rng = crate::rng::Rng::new(4);
    for i in 0..300_000 {
        let p = crate::positions::random_position(&mut rng, (i % 61) as u32);
        for mode in [KeyMode::Plain, KeyMode::Normalized, KeyMode::Tempo] {
            let (occ, x, n, _) = normalized(&p, mode);
            for s in 0..8 {
                let (o, xx, nn) = (apply_sym(s, occ), apply_sym(s, x), apply_sym(s, n));
                assert_eq!(key_columns(o, xx, nn), key_columns_table(o, xx, nn));
            }
        }
    }
}

const M1: u128 = 0x9E37_79B9_7F4A_7C15_F39C_C060_5CED_C835;
const M2: u128 = 0xD6E8_FEB8_6659_FD93_3C6E_F372_FE94_F82B;

/// Bijective mixing of 128-bit values (odd multipliers and xor-shifts).
#[inline(always)]
fn mix(mut k: u128) -> u128 {
    k = k.wrapping_mul(M1);
    k ^= k >> 64;
    k = k.wrapping_mul(M2);
    k ^= k >> 59;
    k
}

pub struct NormTT {
    /// Two 16-byte entries per bucket; `off` aligns buckets to 32 bytes.
    data: Vec<u128>,
    off: usize,
    bits: u32,
    pub mode: KeyMode,
    /// symmetry canonicalisation only for positions with fewer stones
    pub sym_max: u32,
    /// positions with at least this many stones use the cheap plain key
    /// (no normalisation). Plain and tempo keys can share one table: equal
    /// keys of the two kinds imply identical positions.
    pub plain_from: u32,
    /// idea 59: do not store results whose work exponent is below this, i.e.
    /// positions settled in fewer than `2^min_work` nodes. They are nearly
    /// free to recompute, and every store costs a write into a cold cache
    /// line and can evict a valuable entry (idea 58: the table store is 48 %
    /// of `search_body`). 0 stores everything, as before.
    pub min_work: u32,
}

// entry layout: [tag: 128-bits-of-index ... low part] | valid | result | work(6)
const META_BITS: u32 = 8;

impl NormTT {
    pub fn new(bytes: usize, mode: KeyMode) -> Self {
        let n = (bytes / 32).max(2);
        let bits = 63 - (n as u64).leading_zeros();
        let len = 1usize << bits;
        // vec! of zeros goes through calloc: pages are mapped lazily
        let v = vec![0u128; 2 * len + 2];
        crate::tt::advise_huge_pages(&v[..]);
        let off = if (v.as_ptr() as usize) % 32 == 0 { 0 } else { 1 };
        assert!(bits >= META_BITS, "table too small");
        NormTT { data: v, off, bits, mode, sym_max: 24, plain_from: 65, min_work: 0 }
    }

    /// Writes the table contents to `path` (atomically: temp file + rename).
    pub fn save_file(&self, path: &std::path::Path) -> std::io::Result<()> {
        use std::io::Write;
        let len = 2usize << self.bits;
        let t = &self.data[self.off..self.off + len];
        let bytes = unsafe { std::slice::from_raw_parts(t.as_ptr() as *const u8, len * 16) };
        let tmp = path.with_extension("tmp");
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        std::fs::rename(&tmp, path)
    }

    /// Reads a table written by `save_file` (same size); false if there is no file.
    pub fn load_file(&mut self, path: &std::path::Path) -> std::io::Result<bool> {
        use std::io::Read;
        let Ok(mut f) = std::fs::File::open(path) else { return Ok(false) };
        let len = 2usize << self.bits;
        let off = self.off;
        let t = &mut self.data[off..off + len];
        let bytes = unsafe { std::slice::from_raw_parts_mut(t.as_mut_ptr() as *mut u8, len * 16) };
        f.read_exact(bytes)?;
        Ok(true)
    }

    #[inline(always)]
    fn slot(&self, key: u128) -> (usize, u128) {
        let m = mix(key);
        let idx = (m >> (128 - self.bits)) as usize;
        let tag = m & ((1u128 << (128 - self.bits)) - 1);
        // store tag in the upper part, metadata in the low 8 bits
        (idx, (tag << META_BITS) | 0x80)
    }

    #[inline(always)]
    fn load(&self, i: usize, j: usize) -> u128 {
        // 16-byte aligned SSE loads/stores are atomic on AVX-capable CPUs.
        #[cfg(target_arch = "x86_64")]
        unsafe {
            let p = &self.data[self.off + 2 * i + j] as *const u128 as *const __m128i;
            std::mem::transmute::<__m128i, u128>(_mm_load_si128(p))
        }
        #[cfg(not(target_arch = "x86_64"))]
        self.data[self.off + 2 * i + j]
    }

    #[inline(always)]
    fn store(&self, i: usize, j: usize, v: u128) {
        #[cfg(target_arch = "x86_64")]
        unsafe {
            let p = &self.data[self.off + 2 * i + j] as *const u128 as *mut __m128i;
            _mm_store_si128(p, std::mem::transmute::<u128, __m128i>(v));
        }
        // Elsewhere (e.g. ARM) a 16-byte store is not guaranteed to be atomic:
        // use the table from one thread only (as the df-pn jobs do).
        #[cfg(not(target_arch = "x86_64"))]
        unsafe {
            let k = self.off + 2 * i + j;
            assert!(k < self.data.len());
            std::ptr::write_volatile(self.data.as_ptr().add(k) as *mut u128, v);
        }
    }
}

const TAGMASK: u128 = !0xFFu128 | 0x80;

impl Table for NormTT {
    #[inline(always)]
    fn prefetch(&self, key: u128) {
        let (_i, _) = self.slot(key);
        #[cfg(target_arch = "x86_64")]
        // SAFETY: prefetching never faults; the index is within the table
        unsafe {
            use std::arch::x86_64::{_mm_prefetch, _MM_HINT_T0};
            _mm_prefetch(self.data.as_ptr().add(self.off + 2 * _i) as *const i8, _MM_HINT_T0);
        }
    }

    #[inline(always)]
    fn key(&self, pos: &Pos) -> u128 {
        if pos.moves >= self.plain_from {
            return key_sym(pos, KeyMode::Plain, false);
        }
        key_sym(pos, self.mode, pos.moves < self.sym_max)
    }
    #[inline(always)]
    fn get(&self, key: u128) -> Option<bool> {
        let (i, t) = self.slot(key);
        for j in 0..2 {
            let e = self.load(i, j);
            if e & TAGMASK == t {
                return Some(e & 0x40 != 0);
            }
        }
        None
    }

    /// TWOBIG replacement.
    #[inline(always)]
    fn put(&self, key: u128, result: bool, work: u32) {
        if work < self.min_work {
            return;
        }
        let (i, t) = self.slot(key);
        let e = t | if result { 0x40 } else { 0 } | work.min(63) as u128;
        let old = self.load(i, 0);
        if old & TAGMASK == t || old & 0x80 == 0 {
            self.store(i, 0, e);
        } else if (e & 63) >= (old & 63) {
            self.store(i, 0, e);
            self.store(i, 1, old);
        } else {
            self.store(i, 1, e);
        }
    }
}

// SAFETY: concurrent access goes through atomic 16-byte loads/stores.
unsafe impl Sync for NormTT {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rng;

    #[test]
    fn plain_key_is_injective_up_to_symmetry() {
        let mut rng = Rng::new(5);
        let mut seen = std::collections::HashMap::new();
        for _ in 0..20000 {
            let d = 10 + rng.below(40) as u32;
            let p = crate::positions::random_position(&mut rng, d);
            let k = key(&p, KeyMode::Plain);
            let canon = (0..8)
                .map(|s| (apply_sym(s, p.stones[0]), apply_sym(s, p.stones[1])))
                .min()
                .unwrap();
            if let Some(&c) = seen.get(&k) {
                assert_eq!(c, canon);
            }
            seen.insert(k, canon);
        }
    }

    #[test]
    fn normalized_positions_have_equal_values() {
        // Flip the colour of neutral stones and check the value is unchanged.
        let mut rng = Rng::new(9);
        let mut checked = 0;
        let tts = [
            crate::tt::PaperTT::new(1 << 29, crate::tt::Replace::TwoBig),
            crate::tt::PaperTT::new(1 << 29, crate::tt::Replace::TwoBig),
        ];
        fn value(tts: &[crate::tt::PaperTT; 2], p: &Pos) -> (bool, bool) {
            let r = |a| {
                let cfg = crate::solver::Config { attacker: a, ..Default::default() };
                crate::solver::Solver::new(&tts[a], cfg).solve(p).unwrap()
            };
            (r(0), r(1))
        }
        for _ in 0..20000 {
            let d = 44 + rng.below(10) as u32;
            let p = crate::positions::random_position(&mut rng, d);
            let (occ, _, n, _) = normalized(&p, KeyMode::Normalized);
            if n == 0 {
                continue;
            }
            let mut q = p;
            let cells: Vec<u64> = (0..64).filter(|&i| n >> i & 1 == 1).collect();
            let flip = 1u64 << cells[rng.below(cells.len() as u64) as usize];
            q.stones[0] ^= flip;
            q.stones[1] ^= flip;
            if crate::board::has_line(q.stones[0]) || crate::board::has_line(q.stones[1]) {
                continue;
            }
            q.threats = q.recompute_threats();
            assert_eq!(q.occ(), occ);
            if key(&q, KeyMode::Normalized) != key(&p, KeyMode::Normalized) {
                continue;
            }
            assert_eq!(value(&tts, &p), value(&tts, &q));
            checked += 1;
        }
        eprintln!("checked {checked}");
        assert!(checked > 50, "{checked}");
    }
}

#[cfg(test)]
mod tempo_tests {
    use super::*;
    use crate::solver::{Config, Solver};

    #[test]
    fn tempo_matches_plain() {
        let mut rng = crate::rng::Rng::new(77);
        let plain = [crate::tt::PaperTT::new(1 << 29, crate::tt::Replace::TwoBig), crate::tt::PaperTT::new(1 << 29, crate::tt::Replace::TwoBig)];
        let tempo = [NormTT::new(1 << 24, KeyMode::Tempo), NormTT::new(1 << 24, KeyMode::Tempo)];
        let mut pooled = 0;
        for _ in 0..3000 {
            let d = 34 + rng.below(24) as u32;
            let p = crate::positions::random_position(&mut rng, d);
            if normalized(&p, KeyMode::Tempo).3 > 0 {
                pooled += 1;
            }
            for a in 0..2 {
                let cfg = Config { attacker: a, ..Default::default() };
                let r1 = Solver::new(&plain[a], cfg).solve(&p).unwrap();
                let r2 = Solver::new(&tempo[a], cfg).solve(&p).unwrap();
                assert_eq!(r1, r2, "{}", p.to_string_board());
            }
        }
        assert!(pooled > 50, "{pooled}");
    }

    /// Regression: a column with an empty live cell below its dead top run
    /// used to be encoded with an occupancy gap, colliding with another
    /// position (found by the differential stress test).
    #[test]
    fn tempo_gap_regression() {
        let p = Pos::from_stones(0xc100ad002ea3ec4, 0x2e034263c14413a);
        for a in 0..2 {
            let cfg = Config { attacker: a, ..Default::default() };
            let tp = NormTT::new(1 << 26, KeyMode::Plain);
            let tt = NormTT::new(1 << 26, KeyMode::Tempo);
            assert_eq!(Solver::new(&tp, cfg).solve(&p), Solver::new(&tt, cfg).solve(&p));
        }
    }

    /// Equal keys must mean equal normalised positions (up to symmetry).
    #[test]
    fn tempo_key_injective() {
        let mut rng = crate::rng::Rng::new(5);
        let mut seen: [std::collections::HashMap<u128, (u64, u64, u64, u32)>; 2] = Default::default();
        let mut pooled = 0;
        for i in 0..400_000 {
            let d = 24 + (i % 40) as u32;
            let p = crate::positions::random_position(&mut rng, d);
            let (occ, x, n, t) = normalized(&p, KeyMode::Tempo);
            if t > 0 {
                pooled += 1;
            }
            let canon = (0..8).map(|s| (apply_sym(s, occ), apply_sym(s, x), apply_sym(s, n), t)).min().unwrap();
            for (m, k, c) in [(0, key(&p, KeyMode::Tempo), canon), (1, key_sym(&p, KeyMode::Tempo, false), (occ, x, n, t))] {
                if let Some(prev) = seen[m].insert(k, c) {
                    assert_eq!(prev, c, "key collision\n{}", p.to_string_board());
                }
            }
        }
        assert!(pooled > 1000, "{pooled}");
    }
}
