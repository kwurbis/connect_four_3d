//! Boolean minimax solver ("can the attacker force a win?") following Romen's
//! write-up: no alpha-beta window, the search only distinguishes "attacker
//! wins" from "attacker does not win" (draw and loss are merged).

use crate::board::{bit, geo, has_line, lines_within, rep, Pos};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::time::Instant;

/// State shared between the threads of a parallel search (ABDADA style).
pub struct Shared {
    /// Approximate set of nodes currently being searched (hash per slot).
    busy: Vec<AtomicU64>,
    /// Set once the root is solved (or on abort): all threads stop.
    pub stop: AtomicBool,
}

impl Shared {
    pub fn new(bits: u32) -> Self {
        Shared { busy: crate::tt::zeroed_atomics(1 << bits), stop: AtomicBool::new(false) }
    }
    #[inline(always)]
    fn hash(pos: &Pos) -> u64 {
        let h = (pos.stones[0] ^ pos.stones[1].rotate_left(32)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        (h ^ pos.stones[1].wrapping_mul(0xD6E8_FEB8_6659_FD93)) | 1
    }
    #[inline(always)]
    fn slot(&self, h: u64) -> &AtomicU64 {
        &self.busy[(h >> 20) as usize & (self.busy.len() - 1)]
    }
}

/// A transposition table keyed by position. Results are for a fixed attacker.
pub trait Table: Sync {
    /// Canonical key of a position (computed once per node).
    fn key(&self, pos: &Pos) -> u128;
    fn get(&self, key: u128) -> Option<bool>;
    fn put(&self, key: u128, result: bool, work: u32);
}

/// Romen's canonical compact 80-bit key (min over the 8 symmetries).
#[inline(always)]
pub fn compact_key(pos: &Pos) -> (u64, u64) {
    let occ = pos.occ();
    let board = pos.stones[0] | pos.playable();
    let cover = occ >> 48;
    let mut best = ((cover as u128) << 64) | board as u128;
    for s in 1..8 {
        let k = ((crate::board::apply_sym(s, cover) as u128) << 64) | crate::board::apply_sym(s, board) as u128;
        if k < best {
            best = k;
        }
    }
    ((best >> 64) as u64, best as u64)
}

impl Table for crate::tt::PaperTT {
    #[inline(always)]
    fn key(&self, pos: &Pos) -> u128 {
        let (c, b) = compact_key(pos);
        (c as u128) << 64 | b as u128
    }
    #[inline(always)]
    fn get(&self, key: u128) -> Option<bool> {
        crate::tt::PaperTT::get(self, (key >> 64) as u64, key as u64)
    }
    #[inline(always)]
    fn put(&self, key: u128, result: bool, work: u32) {
        crate::tt::PaperTT::put(self, (key >> 64) as u64, key as u64, result, work)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Config {
    /// 0: prove a first-player win; 1: prove a second-player win.
    pub attacker: usize,
    /// Use the static claimeven rule (see `claimeven_refutes`).
    pub claimeven: bool,
    /// Use the generalised pairing rule (see `pairing_refutes`).
    pub pairing: bool,
    /// Use the odd-threat zugzwang rule (see `odd_threat_wins`).
    pub oddthreat: bool,
    /// Max. number of even-column zips in the pairing rule (0: plain rule).
    pub pairing2: u32,
    /// Parity-aware move ordering (see `move_score_parity`).
    pub parity_order: bool,
    /// Abort after this many nodes (0: unlimited).
    pub node_limit: u64,
    /// Do not probe/store the TT with this many stones or more.
    pub tt_max_moves: u32,
}

impl Default for Config {
    fn default() -> Self {
        Config { attacker: 0, claimeven: false, pairing: false, oddthreat: false, parity_order: false, pairing2: 0, node_limit: 0, tt_max_moves: 64 }
    }
}

#[derive(Default, Clone, Copy, Debug)]
pub struct Stats {
    pub nodes: u64,
    pub tt_queries: u64,
    pub tt_hits: u64,
    /// [attacker-to-move, defender-to-move]: expanded nodes, sum of (index of cutoff move + 1), nodes without cutoff
    pub expanded: [u64; 2],
    pub cut_index_sum: [u64; 2],
    pub no_cut: [u64; 2],
    /// attacker-to-move nodes refuted statically by the pairing rule
    pub pairing_hits: u64,
    pub oddthreat_hits: u64,
    /// subtree sizes (log2 histogram) of attacker-to-move nodes that failed
    pub fail_work: [u64; 32],
}

pub struct Solver<'a, T: Table + ?Sized> {
    pub tt: &'a T,
    pub cfg: Config,
    pub stats: Stats,
    pub deadline: Option<Instant>,
    pub aborted: bool,
    pub shared: Option<&'a Shared>,
    /// ABDADA deferral is applied to nodes with fewer stones than this.
    pub busy_moves: u32,
}

/// Parity-aware variant: a (non-immediate) threat on a layer of the mover's
/// zugzwang parity (X: z = 0, 2; O: z = 1, 3) scores 300 instead of 100, and
/// blocking an opponent threat directly above a reply is rewarded.
#[inline(always)]
pub fn move_score_parity(pos: &Pos, cell: usize, playable: u64) -> u32 {
    let g = geo();
    let me = pos.side();
    let own = pos.stones[me];
    let opp = pos.stones[me ^ 1];
    let after = (playable & !bit(cell)) | (bit(cell) << 16);
    const EVEN_LAYERS: u64 = 0x0000_FFFF_0000_FFFF;
    let good = if me == 0 { EVEN_LAYERS } else { !EVEN_LAYERS };
    let mut score = 0;
    for &l in &g.cell_lines[cell][..g.cell_nlines[cell] as usize] {
        if l & opp != 0 {
            continue;
        }
        score += match (l & own).count_ones() {
            0 => 1,
            1 => 10,
            _ => {
                let rest = l & !own & !bit(cell);
                if rest & after != 0 {
                    1000
                } else if rest & good != 0 {
                    300
                } else {
                    100
                }
            }
        };
    }
    // occupying a cell that is an opponent threat (not immediately winning) is valuable
    if pos.threats[me ^ 1] & bit(cell) != 0 {
        score += 200;
    }
    score
}

/// Move-order score of `cell` for the side to move (Romen's heuristic).
#[inline(always)]
pub fn move_score(pos: &Pos, cell: usize, playable: u64) -> u32 {
    let g = geo();
    let me = pos.side();
    let own = pos.stones[me];
    let opp = pos.stones[me ^ 1];
    let after = (playable & !bit(cell)) | (bit(cell) << 16);
    let mut score = 0;
    for &l in &g.cell_lines[cell][..g.cell_nlines[cell] as usize] {
        if l & opp != 0 {
            continue;
        }
        score += match (l & own).count_ones() {
            0 => 1,
            1 => 10,
            _ => {
                let rest = l & !own & !bit(cell);
                if rest & after != 0 { 1000 } else { 100 }
            }
        };
    }
    score
}

/// Static claimeven test, from the attacker's point of view: if the defender
/// is the second player of the remaining game (attacker to move) and every
/// column has an even number of empty cells, the defender can always reply in
/// the same column. The attacker then only gets empty cells on layers of the
/// same parity as the current layer of each column, i.e. z = 0 and z = 2. If
/// no line is completable with those cells, the attacker cannot win.
#[inline(always)]
pub fn claimeven_refutes(pos: &Pos, attacker: usize) -> bool {
    if pos.side() != attacker {
        return false;
    }
    let occ = pos.occ();
    // even number of empties in every column <=> every column height is even
    // <=> occupancy of layers (0,1) and (2,3) agree pairwise.
    let l0 = occ & 0xFFFF;
    let l1 = (occ >> 16) & 0xFFFF;
    let l2 = (occ >> 32) & 0xFFFF;
    let l3 = (occ >> 48) & 0xFFFF;
    if l0 != l1 || l2 != l3 {
        return false;
    }
    const EVEN_LAYERS: u64 = 0x0000_FFFF_0000_FFFF;
    !has_line(pos.stones[attacker] | (!occ & EVEN_LAYERS))
}

/// Zugzwang ("odd threat") win test for player 0 (X, the first player).
/// O to move. Column `c` holds exactly one stone and X threatens (c, z=2);
/// every other column has an even number of empty cells. X answers every O
/// move in the same column (follow-up) and never plays in column `c`; O
/// eventually has to play (c, z=1), after which X completes the threat. O
/// only ever gets its stones, the cells on layers 0/2 of the other columns
/// and (c, z=1); if no O line fits in there, X wins.
#[inline(always)]
pub fn odd_threat_wins(pos: &Pos) -> bool {
    if pos.side() != 1 {
        return false;
    }
    let occ = pos.occ();
    let odd = (occ ^ (occ >> 16) ^ (occ >> 32) ^ (occ >> 48)) & 0xFFFF;
    // exactly one odd column, of height 1
    if odd.count_ones() != 1 {
        return false;
    }
    let c = odd.trailing_zeros() as usize;
    if occ >> (c + 16) & 1 != 0 || pos.threats[0] >> (c + 32) & 1 == 0 {
        return false;
    }
    const EVEN_LAYERS: u64 = 0x0000_FFFF_0000_FFFF;
    let o_cells = pos.stones[1] | (!occ & EVEN_LAYERS & !rep(1 << c)) | bit(c + 16);
    !has_line(o_cells)
}

/// Generalised follow-up ("pairing") test. Attacker to move, even number of
/// empty cells. The defender answers every attacker move inside a fixed
/// pairing of all empty cells:
///  * columns with an even number of empties are split into vertical pairs
///    (claimeven: the defender gets the upper cell of each pair);
///  * columns with an odd number of empties are matched with each other and
///    "zipped": their current lowest cells form a horizontal pair (both are
///    playable together, and stay in lock-step), the rest of a column is
///    again either zipped or split into vertical pairs.
/// A horizontal pair gives the defender one cell of it (attacker's choice),
/// so it only blocks the (at most one) line through both of its cells.
/// Returns true if some such pairing blocks every line of the attacker.
pub fn pairing_refutes(pos: &Pos, attacker: usize) -> bool {
    if pos.side() != attacker || pos.moves & 1 != 0 {
        return false;
    }
    let occ = pos.occ();
    let empty = !occ;
    // columns with an odd height have an odd number of empties
    let odd = (occ ^ (occ >> 16) ^ (occ >> 32) ^ (occ >> 48)) & 0xFFFF;
    const ODD_LAYERS: u64 = 0xFFFF_0000_FFFF_0000;
    let guard = empty & ODD_LAYERS & rep(!odd & 0xFFFF);
    let reach = pos.stones[attacker] | (empty & !guard);
    if !has_line(reach) {
        return true;
    }
    if odd == 0 || odd.count_ones() > 8 {
        return false;
    }
    // lines avoiding the empty cells of odd columns cannot be blocked by zipping
    if has_line(reach & !(empty & rep(odd))) {
        return false;
    }
    let rem = lines_within(reach);
    zip_odd(occ, odd, rem)
}

/// Lowest empty cell of column `c` and the number of empties above it (incl.).
#[inline(always)]
fn col_low(occ: u64, c: usize) -> (usize, usize) {
    let h = ((occ >> c) & 0x0001_0001_0001_0001).count_ones() as usize;
    (c + 16 * h, 4 - h)
}

/// Matches the odd columns in `odd` pairwise (zipping k = 1 or 3 levels),
/// trying to block all lines in `rem`.
fn zip_odd(occ: u64, odd: u64, rem: u128) -> bool {
    if rem == 0 {
        return true;
    }
    if odd == 0 {
        return false;
    }
    let g = geo();
    // every remaining line must pass through an empty cell of an unmatched column
    let mut touch = 0u128;
    let mut m = odd;
    while m != 0 {
        let c = m.trailing_zeros() as usize;
        m &= m - 1;
        touch |= g.col_above_mask[c][((occ >> c) & 0x0001_0001_0001_0001).count_ones() as usize];
    }
    if rem & !touch != 0 {
        return false;
    }
    let a = odd.trailing_zeros() as usize;
    let rest = odd & (odd - 1);
    let (la, ea) = col_low(occ, a);
    let mut m = rest;
    while m != 0 {
        let b = m.trailing_zeros() as usize;
        m &= m - 1;
        let (lb, eb) = col_low(occ, b);
        let mut r = rem;
        // first horizontal pair
        let pl = g.pair_line[la * 64 + lb];
        if pl != 255 {
            r &= !(1u128 << pl);
        }
        // option k = 1: vertical pairs above (defender gets the top cell)
        let mut r1 = r;
        if ea == 3 {
            r1 &= !g.cell_line_mask[la + 32];
        }
        if eb == 3 {
            r1 &= !g.cell_line_mask[lb + 32];
        }
        if zip_odd(occ, rest & !(1 << b), r1) {
            return true;
        }
        // option k = 3: zip all three levels
        if ea == 3 && eb == 3 {
            let mut r3 = r;
            for t in 1..3 {
                let pl = g.pair_line[(la + 16 * t) * 64 + lb + 16 * t];
                if pl != 255 {
                    r3 &= !(1u128 << pl);
                }
            }
            if zip_odd(occ, rest & !(1 << b), r3) {
                return true;
            }
        }
    }
    false
}

/// Extended pairing test: like `pairing_refutes`, but additionally allows up
/// to `max_even` pairs of even columns to be zipped (k = 2 or 4 levels)
/// instead of being split into claimeven pairs.
pub fn pairing2_refutes(pos: &Pos, attacker: usize, max_even: u32) -> bool {
    if pos.side() != attacker || pos.moves & 1 != 0 {
        return false;
    }
    let occ = pos.occ();
    let empty = !occ;
    let odd = (occ ^ (occ >> 16) ^ (occ >> 32) ^ (occ >> 48)) & 0xFFFF;
    const ODD_LAYERS: u64 = 0xFFFF_0000_FFFF_0000;
    let even_full = !odd & 0xFFFF;
    // even columns that still have empty cells
    let even = even_full & !(occ >> 48);
    let guard = empty & ODD_LAYERS & rep(even_full);
    let reach = pos.stones[attacker] | (empty & !guard);
    if !has_line(reach) {
        return true;
    }
    if odd.count_ones() > 8 {
        return false;
    }
    // lines avoiding odd-column empties can only be blocked by even zips
    let fixed = lines_within(reach & !(empty & rep(odd)));
    if fixed.count_ones() > 4 * max_even {
        return false;
    }
    zip_general(pos, attacker, occ, odd, even, guard, 0, max_even)
}

#[allow(clippy::too_many_arguments)]
fn zip_general(pos: &Pos, attacker: usize, occ: u64, odd: u64, even: u64, guard: u64, blocked: u128, even_left: u32) -> bool {
    let g = geo();
    let reach = pos.stones[attacker] | (!occ & !guard);
    let rem = lines_within(reach) & !blocked;
    if rem == 0 {
        return true;
    }
    if odd != 0 {
        if even_left == 0 {
            let mut touch = 0u128;
            let mut m = odd;
            while m != 0 {
                let c = m.trailing_zeros() as usize;
                m &= m - 1;
                touch |= g.col_above_mask[c][((occ >> c) & 0x0001_0001_0001_0001).count_ones() as usize];
            }
            if rem & !touch != 0 {
                return false;
            }
        }
        let a = odd.trailing_zeros() as usize;
        let rest = odd & (odd - 1);
        let (la, ea) = col_low(occ, a);
        let mut m = rest;
        while m != 0 {
            let b = m.trailing_zeros() as usize;
            m &= m - 1;
            let (lb, eb) = col_low(occ, b);
            for k in [1usize, 3] {
                if k > ea.min(eb) {
                    break;
                }
                let mut bl = blocked;
                for t in 0..k {
                    let pl = g.pair_line[(la + 16 * t) * 64 + lb + 16 * t];
                    if pl != 255 {
                        bl |= 1u128 << pl;
                    }
                }
                let mut gd = guard;
                if ea > k {
                    gd |= bit(la + 16 * (k + 1));
                }
                if eb > k {
                    gd |= bit(lb + 16 * (k + 1));
                }
                if zip_general(pos, attacker, occ, rest & !(1 << b), even, gd, bl, even_left) {
                    return true;
                }
            }
        }
        return false;
    }
    if even_left == 0 {
        return false;
    }
    // pick one remaining line and try to block it by zipping two even columns
    let li = rem.trailing_zeros() as usize;
    let l = g.lines[li];
    let mut cells = l & !occ;
    while cells != 0 {
        let p = cells.trailing_zeros() as usize;
        cells &= cells - 1;
        let a = p & 15;
        if even >> a & 1 == 0 {
            continue;
        }
        let (la, ea) = col_low(occ, a);
        let t = (p - la) / 16;
        let mut rest = cells;
        while rest != 0 {
            let q = rest.trailing_zeros() as usize;
            rest &= rest - 1;
            let b = q & 15;
            if b == a || even >> b & 1 == 0 {
                continue;
            }
            let (lb, eb) = col_low(occ, b);
            if q < lb || (q - lb) / 16 != t {
                continue;
            }
            for k in [2usize, 4] {
                if k <= t || k > ea.min(eb) {
                    continue;
                }
                let mut bl = blocked;
                for u in 0..k {
                    let pl = g.pair_line[(la + 16 * u) * 64 + lb + 16 * u];
                    if pl != 255 {
                        bl |= 1u128 << pl;
                    }
                }
                // replace the claimeven guards of a and b by those above the zip
                let mut gd = guard & !rep((1 << a) | (1 << b));
                for u in (k + 1..ea).step_by(2) {
                    gd |= bit(la + 16 * u);
                }
                for u in (k + 1..eb).step_by(2) {
                    gd |= bit(lb + 16 * u);
                }
                if zip_general(pos, attacker, occ, 0, even & !(1 << a) & !(1 << b), gd, bl, even_left - 1) {
                    return true;
                }
            }
        }
    }
    false
}

impl<'a, T: Table + ?Sized> Solver<'a, T> {
    pub fn new(tt: &'a T, cfg: Config) -> Self {
        Solver { tt, cfg, stats: Stats::default(), deadline: None, aborted: false, shared: None, busy_moves: 0 }
    }

    /// Does `cfg.attacker` win `pos` with best play? `None` if aborted.
    pub fn solve(&mut self, pos: &Pos) -> Option<bool> {
        // A finished game: whoever just moved may have won.
        let r = self.search(pos);
        if self.aborted { None } else { Some(r) }
    }

    pub fn search(&mut self, pos: &Pos) -> bool {
        self.stats.nodes += 1;
        if self.stats.nodes & 0x3FF == 0 {
            if let Some(sh) = self.shared {
                if sh.stop.load(Relaxed) {
                    self.aborted = true;
                }
            }
            if self.cfg.node_limit != 0 && self.stats.nodes > self.cfg.node_limit {
                self.aborted = true;
            }
            if self.stats.nodes & 0xFFFFF == 0 {
                if let Some(d) = self.deadline {
                    if Instant::now() > d {
                        self.aborted = true;
                    }
                }
            }
        }
        if self.aborted {
            return false;
        }
        let a = self.cfg.attacker;
        let me = pos.side();
        let opp = me ^ 1;
        let playable = pos.playable();
        // 1. the player to move has an opening
        if pos.threats[me] & playable != 0 {
            return me == a;
        }
        if pos.moves >= 63 {
            return false; // last stone cannot win (checked above) => draw
        }
        // 2./3. the opponent has openings
        let opp_open = pos.threats[opp] & playable;
        if opp_open != 0 {
            if opp_open & (opp_open - 1) != 0 {
                return opp == a;
            }
            if (opp_open << 16) & pos.threats[opp] != 0 {
                return opp == a; // blocking creates an opening above
            }
            return self.search(&pos.play(opp_open.trailing_zeros() as usize));
        }
        // moves not directly below an opponent threat
        let cand = playable & !(pos.threats[opp] >> 16);
        if cand == 0 {
            return opp == a;
        }
        // 5. attacker has no line left
        if !has_line(pos.stones[a] | !pos.occ()) {
            return false;
        }
        if self.cfg.claimeven && claimeven_refutes(pos, a) {
            return false;
        }
        let use_tt = pos.moves < self.cfg.tt_max_moves;
        let key = if use_tt { self.tt.key(pos) } else { 0 };
        if use_tt {
            self.stats.tt_queries += 1;
            if let Some(r) = self.tt.get(key) {
                self.stats.tt_hits += 1;
                return r;
            }
        }
        if self.cfg.pairing && (if self.cfg.pairing2 > 0 { pairing2_refutes(pos, a, self.cfg.pairing2) } else { pairing_refutes(pos, a) }) {
            self.stats.pairing_hits += 1;
            return false;
        }
        if self.cfg.oddthreat && odd_threat_wins(pos) {
            self.stats.oddthreat_hits += 1;
            return a == 0;
        }
        let start = self.stats.nodes;

        // move ordering
        let mut moves = [(0u32, 0u8); 16];
        let mut n = 0;
        let mut c = cand;
        while c != 0 {
            let cell = c.trailing_zeros() as usize;
            c &= c - 1;
            let s = if self.cfg.parity_order { move_score_parity(pos, cell, playable) } else { move_score(pos, cell, playable) };
            // insertion sort, best first
            let mut j = n;
            while j > 0 && moves[j - 1].0 < s {
                moves[j] = moves[j - 1];
                j -= 1;
            }
            moves[j] = (s, cell as u8);
            n += 1;
        }

        let want = me == a; // attacker to move: OR node; defender: AND node
        let mut result = !want;
        let kind = (!want) as usize;
        self.stats.expanded[kind] += 1;
        let parallel = self.shared.is_some() && pos.moves < self.busy_moves;
        if parallel {
            result = self.expand_abdada(pos, &moves[..n], want);
            if self.aborted {
                return false;
            }
        } else {
            for (i, &(_, cell)) in moves[..n].iter().enumerate() {
                let r = self.search(&pos.play(cell as usize));
                if self.aborted {
                    return false;
                }
                if r == want {
                    result = want;
                    self.stats.cut_index_sum[kind] += i as u64 + 1;
                    break;
                }
            }
        }
        if result != want {
            self.stats.no_cut[kind] += 1;
            if kind == 0 {
                let w = 64 - (self.stats.nodes - start).leading_zeros();
                self.stats.fail_work[w.min(31) as usize] += 1;
            }
        }
        if use_tt {
            let work = 64 - (self.stats.nodes - start).leading_zeros();
            self.tt.put(key, result, work);
        }
        result
    }
}

impl<'a, T: Table + ?Sized> Solver<'a, T> {
    /// Expansion with ABDADA deferral: children currently searched by another
    /// thread are postponed to a second pass (by then often in the TT).
    fn expand_abdada(&mut self, pos: &Pos, moves: &[(u32, u8)], want: bool) -> bool {
        let sh = self.shared.unwrap();
        let h = Shared::hash(pos);
        sh.slot(h).store(h, Relaxed);
        let mut deferred = [0u8; 16];
        let mut nd = 0;
        let mut result = !want;
        for (i, &(_, cell)) in moves.iter().enumerate() {
            let child = pos.play(cell as usize);
            let ch = Shared::hash(&child);
            // the eldest brother is always searched (ABDADA)
            if i > 0 && sh.slot(ch).load(Relaxed) == ch {
                deferred[nd] = cell;
                nd += 1;
                continue;
            }
            let r = self.search(&child);
            if self.aborted {
                break;
            }
            if r == want {
                result = want;
                break;
            }
        }
        if result != want && !self.aborted {
            for &cell in &deferred[..nd] {
                let r = self.search(&pos.play(cell as usize));
                if self.aborted {
                    break;
                }
                if r == want {
                    result = want;
                    break;
                }
            }
        }
        let _ = sh.slot(h).compare_exchange(h, 0, Relaxed, Relaxed);
        result
    }
}

/// Parallel solve with `threads` threads sharing the table.
pub fn solve_parallel<T: Table + ?Sized>(
    tt: &T,
    cfg: Config,
    pos: &Pos,
    threads: usize,
    busy_depth: u32,
    deadline: Option<Instant>,
) -> (Option<bool>, Stats) {
    let shared = Shared::new(20);
    let result = std::sync::Mutex::new(None);
    let total = std::sync::Mutex::new(Stats::default());
    std::thread::scope(|sc| {
        for _ in 0..threads {
            sc.spawn(|| {
                let mut s = Solver::new(tt, cfg);
                s.shared = Some(&shared);
                s.busy_moves = pos.moves + busy_depth;
                s.deadline = deadline;
                let r = s.solve(pos);
                if let Some(r) = r {
                    *result.lock().unwrap() = Some(r);
                }
                shared.stop.store(true, Relaxed);
                let mut t = total.lock().unwrap();
                t.nodes += s.stats.nodes;
                t.tt_queries += s.stats.tt_queries;
                t.tt_hits += s.stats.tt_hits;
            });
        }
    });
    (result.into_inner().unwrap(), total.into_inner().unwrap())
}

/// Exact game value by plain minimax without any pruning tricks or tables.
/// Returns +1 if player 0 wins, 0 draw, -1 if player 1 wins. Only for small
/// remaining games (testing).
pub fn brute_force(pos: &Pos) -> i32 {
    let me = pos.side();
    let playable = pos.playable();
    if playable == 0 {
        return 0;
    }
    let sign = if me == 0 { 1 } else { -1 };
    if pos.threats[me] & playable != 0 {
        return sign;
    }
    let mut best = -2;
    let mut c = playable;
    while c != 0 {
        let cell = c.trailing_zeros() as usize;
        c &= c - 1;
        let v = sign * brute_force(&pos.play(cell));
        if v > best {
            best = v;
            if best == 1 {
                break;
            }
        }
    }
    sign * best
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::positions::random_position;
    use crate::tt::{PaperTT, Replace};

    #[test]
    fn matches_brute_force() {
        let tt0 = PaperTT::new(1 << 29, Replace::TwoBig);
        let tt1 = PaperTT::new(1 << 29, Replace::TwoBig);
        use crate::ntt::{KeyMode, NormTT};
        let nt = [NormTT::new(1 << 26, KeyMode::Normalized), NormTT::new(1 << 26, KeyMode::Normalized)];
        let tt_tempo = [NormTT::new(1 << 26, KeyMode::Tempo), NormTT::new(1 << 26, KeyMode::Tempo)];
        let mut rng = crate::rng::Rng::new(3);
        let mut counts = [0; 3];
        for i in 0..600 {
            let d = 50 + (i % 10) as u32;
            let pos = random_position(&mut rng, d);
            let exact = brute_force(&pos);
            counts[(exact + 1) as usize] += 1;
            for (claimeven, pairing, oddthreat, pairing2) in [(false, false, false, 0), (true, false, false, 0), (false, true, true, 0), (false, true, false, 2)] {
                let mut s0 = Solver::new(&tt0, Config { attacker: 0, claimeven, pairing, oddthreat, pairing2, ..Default::default() });
                let mut s1 = Solver::new(&tt1, Config { attacker: 1, claimeven, pairing, oddthreat, pairing2, ..Default::default() });
                assert_eq!(s0.solve(&pos).unwrap(), exact == 1, "X {}", pos.to_string_board());
                assert_eq!(s1.solve(&pos).unwrap(), exact == -1, "O {}", pos.to_string_board());
                let mut n0 = Solver::new(&nt[0], Config { attacker: 0, claimeven, pairing, oddthreat, ..Default::default() });
                let mut n1 = Solver::new(&nt[1], Config { attacker: 1, claimeven, pairing, oddthreat, ..Default::default() });
                assert_eq!(n0.solve(&pos).unwrap(), exact == 1);
                assert_eq!(n1.solve(&pos).unwrap(), exact == -1);
                let mut t0 = Solver::new(&tt_tempo[0], Config { attacker: 0, claimeven, pairing, oddthreat, pairing2, ..Default::default() });
                let mut t1 = Solver::new(&tt_tempo[1], Config { attacker: 1, claimeven, pairing, oddthreat, pairing2, ..Default::default() });
                assert_eq!(t0.solve(&pos).unwrap(), exact == 1, "tempo X");
                assert_eq!(t1.solve(&pos).unwrap(), exact == -1, "tempo O");
            }
        }
        eprintln!("value distribution (O win, draw, X win): {counts:?}");
        assert!(counts.iter().all(|&c| c > 0));
    }
}
