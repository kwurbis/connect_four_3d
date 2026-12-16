//! Boolean minimax solver ("can the attacker force a win?") following Romen's
//! write-up: no alpha-beta window, the search only distinguishes "attacker
//! wins" from "attacker does not win" (draw and loss are merged).

use crate::board::{bit, geo, has_line, lines_within, rep, threat_cells, Pos};
use crate::ptt::{cover, line_stones, rule_stones, witnesses};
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
    /// Hint that `key` will be looked up soon (no-op by default).
    #[inline(always)]
    fn prefetch(&self, _key: u128) {}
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

/// Minimum subtree size for the node dump of `Solver::search` (0 = off).
static DUMP_MIN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Turn the node dump of `Solver::search` on (n > 0) or off (0).
pub fn set_dump_min(n: u64) {
    DUMP_MIN.store(n, Relaxed);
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
    /// Allis-style rule evaluation (src/allis.rs) at attacker nodes with fewer
    /// stones than this (0: off).
    pub allis_max_moves: u32,
    /// enhanced transposition cutoff at nodes with fewer stones
    pub etc_max_moves: u32,
    /// knowledge rules only at nodes with fewer stones
    pub rules_max_moves: u32,
    /// order the attacker's moves by the learned policy (`policy_score`)
    pub policy: bool,
    /// prefetch the table bucket of the next child while searching the
    /// current one (the child gets its key from the parent)
    pub prefetch: bool,
    /// UNSOUND relaxation for proof skeletons: the defender may only play its
    /// `defender_limit` best moves (0 = all)
    pub defender_limit: u32,
    /// knowledge rules only at positions with at least this many stones
    pub rules_min_moves: u32,
    /// killer-move ordering (last cut move per stone count first)
    pub killer: bool,
    /// Iterative widening at attacker nodes with fewer stones than this.
    pub probe_moves: u32,
    /// Initial node budget per move for iterative widening.
    pub probe_budget: u64,
    /// Use the two-odd-threats rule (see `two_odd_threats_wins`).
    pub twothreats: bool,
    /// Search only one of several equivalent pass moves.
    pub pass_prune: bool,
    /// Use the generalised odd-threat rule (see `odd_threat2_wins`).
    pub oddthreat2: bool,
    /// ... with aftereven for X.
    pub xae: bool,
    /// Maker–Breaker relaxation: ignore the defender's lines. "Attacker cannot
    /// win the relaxed game" implies "attacker cannot win the real game".
    pub maker_breaker: bool,
    /// Use the sound flat Erdős–Selfridge test (see `es_flat_refutes`).
    pub es: bool,
    /// Extend the pairing rule by aftereven refutations.
    pub aftereven: bool,
    /// Max. number of even-column zips in the pairing rule (0: plain rule).
    pub pairing2: u32,
    /// Parity-aware move ordering (see `move_score_parity`).
    pub parity_order: bool,
    /// Abort after this many nodes (0: unlimited).
    pub node_limit: u64,
    /// Null-move forcing sequences at defender nodes: depth in attacker
    /// moves (0: off), applied with at least `vcf_min` stones.
    pub vcf: u32,
    pub vcf_min: u32,
    /// also try the forcing-sequence search at attacker nodes (depth, 0: off)
    pub vcf_or: u32,
    /// at defender nodes, replay the forcing sequence that refuted the
    /// previous move against the next one before searching it
    pub vcf_sib: bool,
    /// pattern table: also store the results of the static rules
    pub pat_leaves: bool,
    /// zugzwang law as move ordering (idea 26): a move after which the law
    /// predicts the mover to win gets this bonus (0: off), at positions with
    /// at least `zlaw_min` stones
    pub zlaw_order: u32,
    pub zlaw_min: u32,
    /// Depth limit: a position with at least this many stones that the static
    /// checks do not settle is left open (0: no limit). Results that depend
    /// on an open position are "unknown": `search` returns false with
    /// `Solver::unknown` set, and nothing is stored for them.
    pub depth_limit: u32,
    /// pattern table: positions with this many stones or more are neither
    /// looked up nor stored (their stone sets are still computed)
    pub pat_max: u32,
    /// pattern table: a rule result keeps all stones of the winner instead
    /// of a reduced set confirmed by a second rule call
    pub pat_rules_all: bool,
    /// Do not probe/store the TT with this many stones or more.
    pub tt_max_moves: u32,
    /// Use the column-pair rule for O wins (idea 28, see `pairs_o_wins`).
    pub pairs_o: bool,
    /// Allis cover with an Aftereven of O (`allis::controller_wins`) at
    /// X-to-move nodes with fewer stones than this (0: off; idea 28).
    pub allis_o_max: u32,
    /// Late Allis rules (idea 29): once a node has spent this many nodes on
    /// its children without a result, try Allis' rules on it before the
    /// next child (0: off). The work before a call bounds its overhead.
    pub late_allis: u64,
    /// Static endgame rule (idea 30, `zstatic::rule`) at nodes with at
    /// least this many stones (0: off).
    pub static_min: u32,
    /// Node budget of one static-game solve (`zstatic::Static::value`).
    pub static_budget: u64,
    /// Only when a side is frozen (the static game of idea 26); otherwise
    /// the half-static game at every such node.
    pub static_strict: bool,
    /// Idea 44: two-part attacker strategy. Every second attacker move
    /// (counted from the attacker's first move after `rule_root` stones) is
    /// fixed by a rule (1: on top of the defender's last stone, else greedy;
    /// 2: greedy). Sound for proving attacker wins; failures are not
    /// disproofs and are never stored. 3 / 4: the same rule moves only as
    /// move ordering (tried first, nothing left out; complete).
    pub rule_half: u8,
    /// idea 45 (mode 8, limited discrepancy search): attacker child i costs
    /// i discrepancies; at most this many per path
    pub rule_disc: u32,
    /// idea 45: discrepancies only within this many attacker moves of the
    /// attempt's root (depth-bounded discrepancy search), 0 = anywhere
    pub rule_ddepth: u32,
    /// idea 45/47: no discrepancies within the first this many attacker
    /// moves of the attempt (the reverse of rule_ddepth), 0 = off
    pub rule_dfrom: u32,
    /// idea 49: discrepancy cost by score gap instead of rank: child i costs
    /// the number of earlier children whose move score is more than this
    /// many percent above its own (ties are free); u32::MAX = rank
    pub rule_gap: u32,
    /// idea 45: restrict the defender instead (disproof attempts, e.g. a draw
    /// for X against attacker O); only defender wins are then valid
    pub rule_def: bool,
    pub rule_root: u32,
    /// restrict every `rule_period`-th attacker move (1 = every one, 2 =
    /// every second, ...), only at positions with at least `rule_min` stones.
    /// Modes 5 / 6 / 7: keep the solver's own best 1 / 2 / 3 moves instead of a rule.
    pub rule_period: u32,
    pub rule_min: u32,
    /// idea 48: bonus W x (16 - defender replies left) for attacker moves,
    /// so moves that leave the defender few replies come first (0 = off)
    pub narrow: u32,
    /// idea 49: attacker move order by class. 1 = interleaved (best quiet
    /// move, best forcing move, second quiet, ...), 2 = quiet moves first.
    /// A forcing move leaves the attacker a threat on a playable cell. Meant
    /// for use with vcf_or: forcing wins are found by the forcing search
    /// before the ordering is used. 0 = off
    pub interleave: u32,
    /// idea 51: at nodes with at most this many free cells, refute the
    /// attacker when `win_distance` exceeds them (0 = off)
    pub windist: u32,
    /// idea 51: weight each line in the move score by how many plies it is
    /// still from completion (0 = plain `move_score`)
    pub dist_order: u32,
    /// idea 53: at defender nodes add this many 16ths of what the cell is
    /// worth to the attacker, so that a reply which blocks the attacker's
    /// cheapest line is tried early (0 = off)
    pub def_block: u32,
    /// idea 56: apply the costly ordering terms (`dist_order`, `narrow`)
    /// only in the first this many plies below the root, where the order
    /// still matters; deeper nodes keep the plain `move_score`
    /// (`u32::MAX` = everywhere)
    pub order_plies: u32,
}

impl Default for Config {
    fn default() -> Self {
        Config { attacker: 0, claimeven: false, pairing: false, oddthreat: false, parity_order: false, pairing2: 0, aftereven: false, es: false, maker_breaker: false, oddthreat2: false, xae: false, pass_prune: false, twothreats: false, probe_moves: 0, probe_budget: 4096, allis_max_moves: 0, etc_max_moves: 0, rules_max_moves: 64, rules_min_moves: 0, policy: false, defender_limit: 0, prefetch: false, killer: false, node_limit: 0, tt_max_moves: 64, vcf: 0, vcf_min: 0, vcf_or: 0, vcf_sib: false, pat_leaves: false, pat_rules_all: false, pat_max: 64, depth_limit: 0, zlaw_order: 0, zlaw_min: 0, pairs_o: false, allis_o_max: 0, late_allis: 0, static_min: 0, static_budget: 2000, static_strict: true, rule_half: 0, rule_disc: 0, rule_ddepth: 0, rule_dfrom: 0, rule_gap: u32::MAX, rule_def: false, rule_root: 0, rule_period: 2, rule_min: 0, narrow: 0, interleave: 0, windist: 0, dist_order: 0, def_block: 0, order_plies: u32::MAX }
    }
}

#[derive(Clone, Copy, Debug)]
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
    /// nodes settled by the column-pair rule for O (idea 28)
    pub pairs_o_hits: u64,
    /// nodes settled by `allis::controller_wins` (idea 28)
    pub allis_o_hits: u64,
    /// late Allis rules (idea 29): calls, nodes settled
    pub late_calls: u64,
    pub late_hits: u64,
    /// static endgame rule (idea 30): calls (a side frozen), nodes settled,
    /// nodes of the static solves
    pub static_calls: u64,
    pub static_hits: u64,
    pub static_nodes: u64,
    pub allis_hits: u64,
    pub etc_hits: u64,
    /// idea 51: probe leaves refuted by the win-distance bound, and the free
    /// cells there
    pub windist_hits: u64,
    /// nodes per number of stones on the board
    pub by_moves: [u64; 65],
    /// expanded attacker / defender nodes per number of stones
    pub exp_by_moves: [[u64; 65]; 2],
    pub es_hits: u64,
    /// subtree sizes (log2 histogram) of attacker-to-move nodes that failed
    pub fail_work: [u64; 32],
    /// per number of stones: rule checks, pairing refutations, odd-threat wins
    pub rule_by_moves: [[u64; 3]; 65],
    /// null-move forcing sequences: searches, sequences found, defender moves refuted
    pub vcf: [u64; 3],
    /// pattern table: hits, stores, stones kept and stones of the colour at rule results
    pub pat: [u64; 4],
    /// idea 49: attacker children searched, by class (quiet first child,
    /// quiet later child, forcing first, forcing later): tries, wins, nodes
    pub xcls: [[u64; 3]; 4],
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
    /// stones at the root of the current `solve` (for `Config::order_plies`)
    pub root_moves: u32,
    /// Node count at which the innermost probing window aborts.
    local_limit: u64,
    local_abort: bool,
    /// sampled searched positions with exactly `sample_moves` stones:
    /// (position, result, nodes of the subtree)
    pub samples: Vec<(Pos, bool, u64)>,
    pub sample_moves: u32,
    /// killer moves: last cell that produced a cut, per stone count
    killer: [u8; 64],
    /// hinted attacker moves (X stones, O stones) -> cell, tried first
    pub hints: Option<std::sync::Arc<std::collections::HashMap<(u64, u64), u8>>>,
    /// if set, records the winning move of every attacker node that wins
    pub record: Option<std::collections::HashMap<(u64, u64), u8>>,
    /// key of the next position to search, computed by its parent (see
    /// `Config::prefetch`)
    pending_key: Option<u128>,
    /// the last forcing sequence found at an attacker node
    last_seq: Seq,
    /// Pattern table (idea 22). When set, every result of `search` comes
    /// with the stones its proof used (`expl`), and results are also stored
    /// and looked up as patterns. Single-threaded searches only.
    pub ptt: Option<&'a crate::ptt::PatternTT>,
    /// stones used by the proof of the last `search` result: attacker stones
    /// for a win, defender stones otherwise (only with `ptt`)
    pub expl: u64,
    /// the last `search` result (false) is not a proof: it depends on a
    /// position left open by `Config::depth_limit`
    pub unknown: bool,
    /// solver of the static game (idea 30)
    zst: crate::zstatic::Static,
    /// the defender's last stone (for `Config::rule_half`), 255 = none
    last_def: u8,
    /// discrepancies left on this path (idea 45)
    disc_left: u32,
}

/// Greedy rule move (idea 44): most open lines for the mover, blocking the
/// opponent's counted double.
fn rule_greedy(pos: &Pos, me: usize, moves: &[(u32, u8)]) -> u8 {
    let g = geo();
    let mut best = (-1i64, moves[0].1);
    for &(_, cell) in moves {
        let c = cell as usize;
        let mut sc = 0i64;
        for &l in &g.cell_lines[c][..g.cell_nlines[c] as usize] {
            if l & pos.stones[me ^ 1] == 0 {
                sc += 1 << (2 * (l & pos.stones[me]).count_ones());
            }
            if l & pos.stones[me] == 0 {
                sc += 2 << (2 * (l & pos.stones[me ^ 1]).count_ones());
            }
        }
        if sc > best.0 {
            best = (sc, cell);
        }
    }
    best.1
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

impl Default for Stats {
    fn default() -> Self {
        // SAFETY: all fields are plain integers / arrays of integers.
        unsafe { std::mem::zeroed() }
    }
}

/// Replays the attacker moves `seq` from `pos` (attacker to move): every move
/// must create exactly one playable opening that the defender is forced to
/// block, or a double threat. True when the sequence wins by force. All
/// checks are made on the actual positions, so this is sound for any `pos`.
pub fn replay_forcing(pos: &Pos, a: usize, seq: &[u8]) -> bool {
    let mut p = *pos;
    for &m in seq {
        let pl = p.playable();
        if p.threats[a] & pl != 0 {
            return true;
        }
        if p.threats[a ^ 1] & pl != 0 || pl & bit(m as usize) == 0 {
            return false;
        }
        p = p.play(m as usize);
        let pl = p.playable();
        if p.threats[a ^ 1] & pl != 0 {
            return false;
        }
        let open = p.threats[a] & pl;
        if open == 0 {
            return false;
        }
        if open & (open - 1) != 0 || (open << 16) & p.threats[a] != 0 {
            return true;
        }
        p = p.play(open.trailing_zeros() as usize);
    }
    p.threats[a] & p.playable() != 0
}

/// The attacker stones of `pos` that the forcing sequence `seq` uses (for
/// the pattern table); `replay_forcing(pos, a, seq)` must hold.
pub fn forcing_stones(pos: &Pos, a: usize, seq: &[u8]) -> u64 {
    let own = pos.stones[a];
    let mut p = *pos;
    let mut e = 0u64;
    for &m in seq {
        let open = p.threats[a] & p.playable();
        if open != 0 {
            break;
        }
        p = p.play(m as usize);
        // the defender cannot win at once, and must answer the opening
        e = witnesses(&p, a, e);
        let open = p.threats[a] & p.playable();
        let t = open.trailing_zeros() as usize;
        e |= line_stones(&p, a, t);
        let two = open & (open - 1);
        if two != 0 {
            return (e | line_stones(&p, a, two.trailing_zeros() as usize)) & own;
        }
        if (open << 16) & p.threats[a] != 0 {
            return (e | line_stones(&p, a, t + 16)) & own;
        }
        p = p.play(t);
    }
    let open = p.threats[a] & p.playable();
    (e | line_stones(&p, a, open.trailing_zeros() as usize)) & own
}

/// Stones of `winner` showing that every move of the other player fails:
/// `acc` (the stones the refutations of its moves used), the lines of the
/// threats that exclude the moves below them, and blockers of its immediate
/// wins (for the pattern table).
fn fail_stones(pos: &Pos, winner: usize, acc: u64) -> u64 {
    let mut e = acc & pos.stones[winner];
    let mut ex = pos.playable() & (pos.threats[winner] >> 16);
    while ex != 0 {
        let c = ex.trailing_zeros() as usize;
        ex &= ex - 1;
        e |= line_stones(pos, winner, c + 16);
    }
    witnesses(pos, winner, e)
}

/// A short move sequence.
#[derive(Clone, Copy, Default)]
pub struct Seq {
    pub m: [u8; 16],
    pub n: usize,
}

impl Seq {
    pub fn moves(&self) -> &[u8] {
        &self.m[..self.n]
    }
}

/// Searches a winning sequence of forcing attacker moves (see
/// `replay_forcing`) of at most `depth` (≤ 16) moves; the moves are left in `seq`.
pub fn find_forcing(p: &Pos, a: usize, depth: u32, seq: &mut Seq) -> bool {
    let pl = p.playable();
    if p.threats[a] & pl != 0 {
        return true;
    }
    if p.threats[a ^ 1] & pl != 0 || depth == 0 || seq.n == 16 {
        return false;
    }
    // A forcing move lies on a line with two attacker stones whose two
    // empty cells are playable or directly above a playable cell ...
    let e = !p.occ();
    let mut ls = lines_within(p.stones[a] | (e & (pl | (pl << 16))));
    let lines = &geo().lines;
    let mut c = 0;
    while ls != 0 {
        let l = lines[ls.trailing_zeros() as usize];
        ls &= ls - 1;
        if (l & p.stones[a]).count_ones() == 2 {
            c |= l & pl;
        }
    }
    // ... or below an attacker threat, which the move makes playable
    c |= pl & (p.threats[a] >> 16);
    c &= !(p.threats[a ^ 1] >> 16);
    while c != 0 {
        let m = c.trailing_zeros() as usize;
        c &= c - 1;
        let q = p.play(m);
        let open = q.threats[a] & q.playable();
        if open == 0 {
            continue;
        }
        seq.m[seq.n] = m as u8;
        seq.n += 1;
        if open & (open - 1) != 0 || (open << 16) & q.threats[a] != 0 {
            return true;
        }
        if find_forcing(&q.play(open.trailing_zeros() as usize), a, depth - 1, seq) {
            return true;
        }
        seq.n -= 1;
    }
    false
}

/// Move-order score of `cell` for the side to move (Romen's heuristic).
#[inline(always)]
/// Defender replies that need a proof after an attacker move (idea 48):
/// none if the attacker has two open threats, the forced block if one,
/// else every playable cell except those directly below an attacker threat.
pub fn defender_replies(q: &Pos, a: usize) -> u32 {
    let pl = q.playable();
    let at = q.threats[a] & pl;
    if at.count_ones() >= 2 {
        0
    } else if at != 0 {
        1
    } else {
        (pl & !(q.threats[a] >> 16)).count_ones()
    }
}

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

/// Learned move policy for the attacker (idea 15): a conditional-logit
/// model fitted to the moves X chose in df-pn proofs. Forcing moves (a new
/// playable threat, or a move directly below the mover's own threat) weigh
/// most. Returns a score, higher is better.
pub fn policy_score(pos: &Pos, cell: usize, playable: u64) -> f32 {
    const W: [f32; 13] = [0.330790, -0.166704, 0.114866, -0.008939, 0.058376, 0.613093, 0.0, 0.920781, 0.868290, 2.514084, 2.955957, 0.094263, 0.191247];
    let g = geo();
    let me = pos.side();
    let own = pos.stones[me];
    let opp = pos.stones[me ^ 1];
    let occ = own | opp;
    let z = cell >> 4;
    let good_rows: u64 = if me == 0 { 0x0000_FFFF_0000_FFFF } else { 0xFFFF_0000_FFFF_0000 };
    let mut f = [0f32; 13];
    f[0] = z as f32;
    f[1] = (good_rows >> cell & 1) as f32;
    for &l in &g.cell_lines[cell][..g.cell_nlines[cell] as usize] {
        let (a, b) = ((l & own).count_ones(), (l & opp).count_ones());
        if b == 0 && (a == 1 || a == 2) {
            f[1 + a as usize] += 1.0;
        }
        if a == 0 && (1..=3).contains(&b) {
            f[3 + b as usize] += 1.0;
        }
    }
    let after = (playable & !bit(cell)) | if cell < 48 { bit(cell + 16) } else { 0 };
    let empty_after = !(occ | bit(cell));
    let new = threat_cells(own | bit(cell)) & empty_after & !pos.threats[me];
    f[7] = (new & good_rows).count_ones() as f32;
    f[8] = (new & !good_rows).count_ones() as f32;
    f[9] = (new & after).count_ones() as f32;
    f[10] = (cell < 48 && pos.threats[me] >> (cell + 16) & 1 != 0) as u32 as f32;
    f[11] = (after & !(pos.threats[me ^ 1] >> 16)).count_ones() as f32;
    f[12] = (1.0 + move_score(pos, cell, playable) as f32).ln();
    f.iter().zip(&W).map(|(a, b)| a * b).sum()
}

/// `policy_score` as a sortable integer.
#[inline]
pub fn policy_key(pos: &Pos, cell: usize, playable: u64) -> u32 {
    ((policy_score(pos, cell, playable) + 100.0).max(0.0) * 1000.0) as u32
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

/// Column-pair rule for O wins (idea 28). X to move; the 2k columns of odd
/// height are paired up by O. O answers X in an even column directly above
/// (follow-up), and X in an odd column A in the next cell of A's partner B;
/// afterwards both have even height. So X gets the empty cells on z = 0, 2
/// plus one of the two next cells of each pair, O all other empty cells
/// (z = 1, 3). If for some pairing no X line fits in X's cells, whatever X
/// chooses, and O has a complete line in its cells, whatever X chooses, then
/// O wins: X never completes a line and O's line fills up with the board.
/// At most 8 odd columns (105 pairings).
pub fn pairs_o_wins(pos: &Pos) -> bool {
    const LOW: u64 = 0x0000_FFFF_0000_FFFF;
    const HIGH: u64 = !LOW;
    if pos.side() != 0 {
        return false;
    }
    let occ = pos.occ();
    let empty = !occ;
    let bo = pos.stones[1] | (empty & HIGH);
    let bx = pos.stones[0] | (empty & LOW);
    if !has_line(bo) || has_line(bx) {
        return false;
    }
    let odd = (occ ^ (occ >> 16) ^ (occ >> 32) ^ (occ >> 48)) & 0xFFFF;
    let k2 = odd.count_ones();
    if k2 > 8 {
        return false;
    }
    // next free cells of the odd columns (on z = 1 or 3, inside bo)
    let next = pos.playable() & rep(odd);
    // X lines that some choice could complete: the part outside bx lies in
    // `next`; O lines inside bo: only their part in `next` can be taken away
    let mut xneed = [0u64; 76];
    let mut nx = 0;
    let mut oneed = [0u64; 76];
    let mut no = 0;
    // O has a line that X can never touch: only X must be shut out
    let mut o_always = false;
    let act = crate::board::active_mask();
    for (li, &l) in geo().lines.iter().enumerate() {
        if act >> li & 1 == 0 {
            continue;
        }
        if l & !(bx | next) == 0 {
            xneed[nx] = l & next;
            nx += 1;
        }
        if l & !bo == 0 {
            o_always |= l & next == 0;
            oneed[no] = l & next;
            no += 1;
        }
    }
    let mut pairs = [(0u64, 0u64); 4];
    pairs_rec(next, &mut pairs, 0, &xneed[..nx], if o_always { &[] } else { &oneed[..no] })
}

fn pairs_rec(rem: u64, pairs: &mut [(u64, u64); 4], k: usize, xneed: &[u64], oneed: &[u64]) -> bool {
    if rem == 0 {
        let m = &pairs[..k];
        // every X line needs both cells of some pair
        if !xneed.iter().all(|&n| m.iter().any(|&(a, b)| n & a != 0 && n & b != 0)) {
            return false;
        }
        if oneed.is_empty() {
            return true;
        }
        return (0..1u32 << k).all(|c| {
            let xc = m.iter().enumerate().fold(0, |acc, (i, &(a, b))| acc | if c >> i & 1 == 0 { a } else { b });
            oneed.iter().any(|&n| n & xc == 0)
        });
    }
    let a = rem & rem.wrapping_neg();
    let mut r = rem & !a;
    while r != 0 {
        let b = r & r.wrapping_neg();
        r &= r - 1;
        pairs[k] = (a, b);
        if pairs_rec(rem & !a & !b, pairs, k + 1, xneed, oneed) {
            return true;
        }
    }
    false
}

/// Sound Erdős–Selfridge test under gravity ("flat" case). Let R be the
/// empty cells of the attacker's live lines (lines without defender stones).
/// If every cell of R is playable now, no move can ever unlock a cell of R,
/// so on the live lines the game is gravity-free and the classical
/// Maker–Breaker potential argument applies: with
/// Phi = sum_L 2^-(empty cells of L), the defender (ignoring its own wins)
/// blocks every attacker line if Phi < 1/2 (attacker to move) or Phi < 1
/// (defender to move). Blocking all lines means the attacker cannot win.
#[inline]
pub fn es_flat_refutes(pos: &Pos, attacker: usize) -> bool {
    let empty = !pos.occ();
    let opp = pos.stones[attacker ^ 1];
    let mut relevant = 0u64;
    let mut phi16 = 0u32; // 16 * Phi
    for &l in &geo().lines {
        if l & opp == 0 {
            let e = l & empty;
            relevant |= e;
            phi16 += 16 >> e.count_ones();
        }
    }
    if relevant & !pos.playable() != 0 {
        return false;
    }
    phi16 < if pos.side() == attacker { 8 } else { 16 }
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

/// Generalised odd-threat rule: like `odd_threat_wins`, but the other
/// columns with an odd number of empties may exist; X matches them pairwise
/// and zips them (horizontal pairs: O chooses one cell, X takes the other),
/// exactly as the defender does in `pairing_refutes`, with the roles of the
/// players swapped. X is the follow-up player everywhere except in the
/// zugzwang column `c`. X wins if O cannot complete a line with its stones,
/// the lower cells of the vertical pairs, one cell of each horizontal pair
/// and (c, z=1).
pub fn odd_threat2_wins(pos: &Pos, xae: bool) -> bool {
    if pos.side() != 1 {
        return false;
    }
    let occ = pos.occ();
    let empty = !occ;
    let odd = (occ ^ (occ >> 16) ^ (occ >> 32) ^ (occ >> 48)) & 0xFFFF;
    if odd.count_ones() > 9 {
        return false;
    }
    const ODD_LAYERS: u64 = 0xFFFF_0000_FFFF_0000;
    // candidate zugzwang columns: height exactly 1 and an X threat at z = 2
    let cands = odd & occ & !(occ >> 16) & (pos.threats[0] >> 32);
    let mut m = cands;
    while m != 0 {
        let c = m.trailing_zeros() as usize;
        m &= m - 1;
        let guard = (empty & ODD_LAYERS & rep(!odd & 0xFFFF)) | bit(c + 32) | bit(c + 48);
        let reach = pos.stones[1] | (empty & !guard);
        if !has_line(reach) {
            return true;
        }
        let others = odd & !(1 << c);
        let max_guard = guard | (empty & 0xFFFF_0000_0000_0000 & rep(others) & (occ << 48) & !(occ << 32));
        if xae && has_line(pos.stones[0] | (empty & max_guard)) {
            // aftereven for X: O lines that need cells above all empty cells
            // of an X line made of X stones and X-guaranteed cells are too late
            let fixed = lines_within(reach & !(empty & rep(others)));
            let max_cover = aftereven_refuted(pos, 1, max_guard);
            if fixed & !max_cover != 0 {
                continue;
            }
            let rem = lines_within(reach);
            if !zip_feasible(occ, others, rem & !max_cover) {
                continue;
            }
            if zip_ae(pos, 1, occ, others, rem, guard, max_cover) {
                return true;
            }
            continue;
        }
        if others == 0 {
            continue;
        }
        if has_line(reach & !(empty & rep(others))) {
            continue;
        }
        let rem = lines_within(reach);
        if zip_feasible(occ, others, rem) && zip_odd(occ, others, rem) {
            return true;
        }
    }
    false
}

/// Two odd threats (zugzwang with a spare column). O to move; columns `c`
/// and `d` hold exactly one stone and X threatens `(c, 2)` and `(d, 2)`.
/// The other columns with an odd number of empties: one of them, `u`, is a
/// spare column, the rest are matched and zipped. X answers every O move
/// inside the pairing (in `u`: O's `(u, 1)` is answered by `(u, 2)`). When O
/// takes the last, unpaired cell of `u`, X spends column `c`: X `(c, 1)`, O
/// must block `(c, 2)`, X `(c, 3)`; now O is in the single-column zugzwang of
/// `d`. Whenever O enters `c` or `d` itself, X completes the threat at once.
/// O only gets its stones, the lower cells of vertical pairs, one cell of
/// every horizontal pair, `(c, 1)` or `(c, 2)`, `(d, 1)` and the cells of `u`
/// except `(u, 2)`; if no O line fits in there, X wins.
pub fn two_odd_threats_wins(pos: &Pos) -> bool {
    if pos.side() != 1 {
        return false;
    }
    let occ = pos.occ();
    let empty = !occ;
    let odd = (occ ^ (occ >> 16) ^ (occ >> 32) ^ (occ >> 48)) & 0xFFFF;
    let cands = odd & occ & !(occ >> 16) & (pos.threats[0] >> 32) & 0xFFFF;
    if cands.count_ones() < 2 || odd.count_ones() > 9 {
        return false;
    }
    const ODD_LAYERS: u64 = 0xFFFF_0000_FFFF_0000;
    let base_guard = empty & ODD_LAYERS & rep(!odd & 0xFFFF);
    let mut m1 = cands;
    while m1 != 0 {
        let c = m1.trailing_zeros() as usize;
        m1 &= m1 - 1;
        let mut m2 = cands & !(1 << c);
        while m2 != 0 {
            // c: column X spends, d: final zugzwang column
            let d = m2.trailing_zeros() as usize;
            m2 &= m2 - 1;
            let others = odd & !(1u64 << c) & !(1u64 << d);
            if others.count_ones() % 2 == 0 {
                continue;
            }
            let mut mu = others;
            while mu != 0 {
                let u = mu.trailing_zeros() as usize;
                mu &= mu - 1;
                let u_height1 = occ >> u & 1 == 1 && occ >> (u + 16) & 1 == 0;
                // (c, 1) stays available to O: O may enter c itself at any time
                let guard = base_guard
                    | bit(c + 48)
                    | bit(d + 32)
                    | bit(d + 48)
                    | if u_height1 { bit(u + 32) } else { 0 };
                let reach = pos.stones[1] | (empty & !guard);
                if !has_line(reach) {
                    return true;
                }
                let rest = others & !(1u64 << u);
                if rest == 0 || has_line(reach & !(empty & rep(rest))) {
                    continue;
                }
                let rem = lines_within(reach);
                if zip_feasible(occ, rest, rem) && zip_odd(occ, rest, rem) {
                    return true;
                }
            }
        }
    }
    false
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
    zip_feasible(occ, odd, rem) && zip_odd(occ, odd, rem)
}

/// Aftereven (Allis): under the defender's follow-up the defender gets all
/// cells in `guard`. A defender line consisting of its stones and guard cells
/// is completed as soon as all of its empty cells are filled. An attacker line
/// that needs, for every empty cell g of such a defender line, some cell
/// above g, can only be completed after the defender has already won.
/// Returns true if every line in `lines` is refuted that way.
fn aftereven_covers(pos: &Pos, attacker: usize, guard: u64, lines: u128) -> bool {
    lines == 0 || lines & !aftereven_refuted(pos, attacker, guard) == 0
}

/// Mask of attacker lines refuted by aftereven (see `aftereven_covers`).
fn aftereven_refuted(pos: &Pos, attacker: usize, guard: u64) -> u128 {
    let g = geo();
    let tab = aftereven_table();
    let empty = !pos.occ();
    let mut dl = lines_within(pos.stones[attacker ^ 1] | (empty & guard));
    let mut all = 0u128;
    while dl != 0 {
        let li = dl.trailing_zeros() as usize;
        dl &= dl - 1;
        // attacker lines with a cell above every empty cell of the defender
        // line (a full defender line, subset 0, refutes nothing here)
        let sub = crate::board::pext(empty, g.lines[li]) as usize;
        if sub != 0 {
            all |= tab[li][sub];
        }
    }
    all
}

/// For every line and every subset of its 4 cells (in the order of the
/// line's bits): the attacker lines that have a cell above each cell of the
/// subset.
fn aftereven_table() -> &'static Vec<[u128; 16]> {
    static T: std::sync::OnceLock<Vec<[u128; 16]>> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        let g = geo();
        g.lines
            .iter()
            .map(|&l| {
                let cells: Vec<usize> = (0..64).filter(|&c| l >> c & 1 != 0).collect();
                let mut t = [!0u128; 16];
                for (sub, e) in t.iter_mut().enumerate() {
                    for (i, &c) in cells.iter().enumerate() {
                        if sub >> i & 1 != 0 {
                            *e &= g.col_above_mask[c & 15][(c >> 4) + 1];
                        }
                    }
                }
                t
            })
            .collect()
    })
}

/// Loop version of `aftereven_refuted` (reference for the test).
#[cfg(test)]
fn aftereven_refuted_loop(pos: &Pos, attacker: usize, guard: u64) -> u128 {
    let g = geo();
    let empty = !pos.occ();
    let mut dl = lines_within(pos.stones[attacker ^ 1] | (empty & guard));
    let mut all = 0u128;
    while dl != 0 {
        let li = dl.trailing_zeros() as usize;
        dl &= dl - 1;
        let mut gs = g.lines[li] & empty;
        if gs == 0 {
            continue;
        }
        let mut refuted = !0u128;
        while gs != 0 {
            let c = gs.trailing_zeros() as usize;
            gs &= gs - 1;
            refuted &= g.col_above_mask[c & 15][(c >> 4) + 1];
        }
        all |= refuted;
    }
    all
}

#[cfg(test)]
#[test]
fn aftereven_table_matches_loop() {
    let mut rng = crate::rng::Rng::new(6);
    for i in 0..100_000 {
        let p = crate::positions::random_position(&mut rng, 20 + (i % 40) as u32);
        let guard = rng.next() & !p.occ();
        for a in 0..2 {
            assert_eq!(aftereven_refuted(&p, a, guard), aftereven_refuted_loop(&p, a, guard));
        }
    }
}

/// Pairing test extended with aftereven refutations.
pub fn pairing_ae_refutes(pos: &Pos, attacker: usize) -> bool {
    if pos.side() != attacker || pos.moves & 1 != 0 {
        return false;
    }
    let occ = pos.occ();
    let empty = !occ;
    let odd = (occ ^ (occ >> 16) ^ (occ >> 32) ^ (occ >> 48)) & 0xFFFF;
    const ODD_LAYERS: u64 = 0xFFFF_0000_FFFF_0000;
    let guard = empty & ODD_LAYERS & rep(!odd & 0xFFFF);
    let reach = pos.stones[attacker] | (empty & !guard);
    if !has_line(reach) {
        return true;
    }
    if odd.count_ones() > 8 {
        return false;
    }
    // upper bound of the guard cells zipping can add (top cell of 3-empty odd columns)
    let max_guard = guard | (empty & 0xFFFF_0000_0000_0000 & rep(odd) & (occ << 48) & !(occ << 32));
    // aftereven needs a defender line of stones and guaranteed cells
    if !has_line(pos.stones[attacker ^ 1] | (empty & max_guard)) {
        return pairing_refutes(pos, attacker);
    }
    let fixed = lines_within(reach & !(empty & rep(odd)));
    let max_cover = aftereven_refuted(pos, attacker, max_guard);
    if fixed & !max_cover != 0 {
        return false;
    }
    let rem = lines_within(reach);
    if !zip_feasible(occ, odd, rem & !max_cover) {
        return false;
    }
    zip_ae(pos, attacker, occ, odd, rem, guard, max_cover)
}

#[cfg(test)]
#[test]
fn patterns_are_sound() {
    use crate::ntt::{KeyMode, NormTT};
    use crate::ptt::PatternTT;
    let mut rng = crate::rng::Rng::new(21);
    let (mut hits, mut checked, mut kept, mut of) = (0, 0, 0, 0);
    for i in 0..400 {
        let p = crate::positions::random_position(&mut rng, 30 + (i % 20) as u32);
        for attacker in 0..2 {
            let full = Config { attacker, pairing: true, oddthreat: true, oddthreat2: true, xae: true, aftereven: true, twothreats: true, ..Default::default() };
            let expected = {
                let tt = NormTT::new(1 << 22, KeyMode::Tempo);
                Solver::new(&tt, full).solve(&p)
            };
            // 0: with the key table; 1: patterns only, rule results stored;
            // 2: forcing sequences; 3: no rules; 4: plain pairing and odd-threat rules
            for variant in 0..5 {
                let cfg = match variant {
                    0 => full,
                    1 => Config { tt_max_moves: 0, pat_leaves: true, ..full },
                    2 => Config { vcf_or: 3, vcf_sib: true, vcf: 2, ..full },
                    3 => Config { attacker, ..Default::default() },
                    _ => Config { attacker, pairing: true, oddthreat: true, pat_leaves: true, ..Default::default() },
                };
                let tt = NormTT::new(1 << 22, KeyMode::Tempo);
                let pt = PatternTT::new(1 << 18, 1 + variant % 3);
                let mut s = Solver::new(&tt, cfg);
                s.ptt = Some(&pt);
                assert_eq!(s.solve(&p), expected, "variant {variant} attacker {attacker}\n{}", p.to_string_board());
                hits += s.stats.pat[0];
                kept += s.stats.pat[2];
                of += s.stats.pat[3];
                // every stored pattern must hold on its weakened position:
                // the kept stones for the winner, all others for the opponent
                // (plain search without rules, exact keys)
                for (occ, win, mask) in pt.entries().into_iter().filter(|e| e.0.count_ones() >= 48).take(40) {
                    let winner = if win { attacker } else { attacker ^ 1 };
                    let rest = occ & !mask;
                    let q = if winner == 0 { Pos::from_stones(mask, rest) } else { Pos::from_stones(rest, mask) };
                    let mut t2 = NormTT::new(1 << 20, KeyMode::Plain);
                    t2.sym_max = 0;
                    let mut c = Solver::new(&t2, Config { attacker, ..Default::default() });
                    assert_eq!(c.search(&q), win, "unsound pattern, variant {variant} attacker {attacker}\n{}", q.to_string_board());
                    checked += 1;
                }
            }
        }
    }
    eprintln!("pattern hits {hits}, patterns checked {checked}, rule results keep {:.0}% of the stones", 100.0 * kept as f64 / of as f64);
    assert!(hits > 10_000 && checked > 10_000);
}

#[cfg(test)]
#[test]
fn vcf_is_sound() {
    use crate::ntt::{KeyMode, NormTT};
    let mut rng = crate::rng::Rng::new(11);
    let mut refuted = 0;
    for i in 0..600 {
        let p = crate::positions::random_position(&mut rng, 30 + (i % 20) as u32);
        for attacker in 0..2 {
            let cfg = Config { attacker, pairing: true, oddthreat: true, oddthreat2: true, xae: true, aftereven: true, twothreats: true, ..Default::default() };
            let run = |vcf: u32, rules: bool| {
                let vcf_or = if vcf == 3 { 2 } else { 0 };
                let vcf_sib = vcf == 3;
                let tt = NormTT::new(1 << 22, KeyMode::Tempo);
                let c = if rules { cfg } else { Config { attacker, ..Default::default() } };
                let mut s = Solver::new(&tt, Config { vcf, vcf_or, vcf_sib, ..c });
                (s.solve(&p), s.stats.vcf[2])
            };
            let r = run(0, true).0;
            for vcf in [1, 3] {
                let (v, n) = run(vcf, true);
                assert_eq!(v, r, "vcf {vcf} attacker {attacker}\n{}", p.to_string_board());
                refuted += n;
            }
            if p.moves >= 44 {
                assert_eq!(run(2, false).0, r, "plain vcf attacker {attacker}\n{}", p.to_string_board());
            }
        }
    }
    assert!(refuted > 1000, "{refuted}");
}

#[cfg(test)]
#[test]
fn prefetch_changes_nothing() {
    use crate::ntt::{KeyMode, NormTT};
    let mut rng = crate::rng::Rng::new(8);
    for i in 0..400 {
        let p = crate::positions::random_position(&mut rng, 34 + (i % 14) as u32);
        for attacker in 0..2 {
            let cfg = Config { attacker, pairing: true, oddthreat: true, oddthreat2: true, xae: true, aftereven: true, twothreats: true, ..Default::default() };
            let run = |prefetch: bool| {
                let tt = NormTT::new(1 << 22, KeyMode::Tempo);
                let mut s = Solver::new(&tt, Config { prefetch, ..cfg });
                (s.solve(&p), s.stats.nodes)
            };
            assert_eq!(run(false), run(true));
        }
    }
}

#[cfg(test)]
thread_local! {
    static NO_ZIP_FILTER: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
#[test]
fn zip_filter_is_exact() {
    let mut rng = crate::rng::Rng::new(5);
    let mut hits = [0usize; 2];
    for i in 0..60_000 {
        let p = crate::positions::random_position(&mut rng, 28 + (i % 32) as u32);
        let run = || [pairing_ae_refutes(&p, 0), pairing_ae_refutes(&p, 1), odd_threat2_wins(&p, true), odd_threat2_wins(&p, false), two_odd_threats_wins(&p), pairing_refutes(&p, 0), pairing_refutes(&p, 1)];
        let with = run();
        NO_ZIP_FILTER.with(|f| f.set(true));
        let without = run();
        NO_ZIP_FILTER.with(|f| f.set(false));
        assert_eq!(with, without, "{}", p.to_string_board());
        hits[0] += with[0] as usize + with[1] as usize;
        hits[1] += with[2] as usize + with[4] as usize;
    }
    // the rules must actually fire on this sample
    assert!(hits[0] > 100 && hits[1] > 100, "{hits:?}");
}

/// Necessary condition for `zip_odd` / `zip_ae` to block all lines in
/// `lines` (lines not covered otherwise): a line meeting the empty cells of
/// exactly one odd column `c` can only be blocked by `c`'s vertical pair,
/// i.e. `c` has 3 empties and the line contains the cell two above `c`'s
/// lowest empty cell (horizontal pairs only block lines meeting two odd
/// columns).
#[inline]
fn zip_feasible(occ: u64, odd: u64, mut lines: u128) -> bool {
    #[cfg(test)]
    if NO_ZIP_FILTER.with(|f| f.get()) {
        return true;
    }
    let g = geo();
    let in_odd = !occ & rep(odd);
    let mut partner = [255u8; 16];
    while lines != 0 {
        let li = lines.trailing_zeros() as usize;
        lines &= lines - 1;
        let m = g.lines[li] & in_odd;
        let cols = (m | m >> 16 | m >> 32 | m >> 48) & 0xFFFF;
        let l = g.lines[li];
        // blockable by the vertical pair above a zipped 3-empty column
        let vert = |c: usize| {
            let (lc, ec) = col_low(occ, c);
            ec == 3 && l >> (lc + 32) & 1 != 0
        };
        if cols & (cols - 1) == 0 {
            if !vert(cols.trailing_zeros() as usize) {
                return false;
            }
        } else if cols.count_ones() == 2 {
            let c = cols.trailing_zeros() as usize;
            let d = (cols & (cols - 1)).trailing_zeros() as usize;
            if vert(c) || vert(d) {
                continue;
            }
            // only a horizontal pair of c and d can block it
            let (lc, ec) = col_low(occ, c);
            let (ld, ed) = col_low(occ, d);
            let levels = if ec == 3 && ed == 3 { 3 } else { 1 };
            if !(0..levels).any(|t| g.pair_line[(lc + 16 * t) * 64 + ld + 16 * t] as usize == li) {
                return false;
            }
            if partner[c] != 255 && partner[c] as usize != d || partner[d] != 255 && partner[d] as usize != c {
                return false;
            }
            partner[c] = d as u8;
            partner[d] = c as u8;
        }
    }
    true
}

fn zip_ae(pos: &Pos, attacker: usize, occ: u64, odd: u64, rem: u128, guard: u64, max_cover: u128) -> bool {
    if rem == 0 {
        return true;
    }
    if odd == 0 {
        // cheap necessary test with the maximal guard set first
        return rem & !max_cover == 0 && aftereven_covers(pos, attacker, guard, rem);
    }
    let g = geo();
    let mut touch = 0u128;
    let mut m = odd;
    while m != 0 {
        let c = m.trailing_zeros() as usize;
        m &= m - 1;
        touch |= g.col_above_mask[c][((occ >> c) & 0x0001_0001_0001_0001).count_ones() as usize];
    }
    if rem & !touch & !max_cover != 0 {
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
        let pl = g.pair_line[la * 64 + lb];
        if pl != 255 {
            r &= !(1u128 << pl);
        }
        let mut r1 = r;
        let mut g1 = guard;
        if ea == 3 {
            r1 &= !g.cell_line_mask[la + 32];
            g1 |= bit(la + 32);
        }
        if eb == 3 {
            r1 &= !g.cell_line_mask[lb + 32];
            g1 |= bit(lb + 32);
        }
        if zip_ae(pos, attacker, occ, rest & !(1 << b), r1, g1, max_cover) {
            return true;
        }
        if ea == 3 && eb == 3 {
            let mut r3 = r;
            for t in 1..3 {
                let pl = g.pair_line[(la + 16 * t) * 64 + lb + 16 * t];
                if pl != 255 {
                    r3 &= !(1u128 << pl);
                }
            }
            if zip_ae(pos, attacker, occ, rest & !(1 << b), r3, guard, max_cover) {
                return true;
            }
        }
    }
    false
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
        Solver { tt, cfg, stats: Stats::default(), deadline: None, aborted: false, shared: None, busy_moves: 0, root_moves: 0, local_limit: u64::MAX, local_abort: false, samples: Vec::new(), sample_moves: 0, killer: [255; 64], hints: None, record: None, pending_key: None, last_seq: Seq::default(), ptt: None, expl: 0, unknown: false, zst: crate::zstatic::Static::new(), last_def: 255, disc_left: 0 }
    }

    /// Does `cfg.attacker` win `pos` with best play? `None` if aborted.
    pub fn solve(&mut self, pos: &Pos) -> Option<bool> {
        // A finished game: whoever just moved may have won.
        let last = pos.side() ^ 1;
        if crate::board::has_line(pos.stones[last]) {
            return Some(last == self.cfg.attacker);
        }
        self.unknown = false;
        self.root_moves = pos.moves;
        self.disc_left = self.cfg.rule_disc;
        let r = self.search(pos);
        if self.aborted || std::mem::take(&mut self.unknown) { None } else { Some(r) }
    }

    /// Late Allis rules (idea 29): the value for the attacker if one of
    /// Allis' rules settles `pos` (X to move: "X cannot win" or "O wins";
    /// O to move: "X wins" by an odd threat).
    fn late_rule(&mut self, pos: &Pos) -> Option<bool> {
        self.stats.late_calls += 1;
        let a = self.cfg.attacker;
        let r = if pos.side() == 0 {
            if a == 0 {
                crate::allis::defender_holds(pos).then_some(false)
            } else {
                crate::allis::controller_wins(pos).then_some(true)
            }
        } else {
            crate::allis::odd_threat_holds(pos).then_some(a == 0)
        };
        if r.is_some() {
            self.stats.late_hits += 1;
        }
        r
    }

    /// Search with an optional dump of expensive refuted nodes (idea 33):
    /// with `set_dump_min(n)`, every node where the attacker X is to move
    /// (even move count) and fails after at least n nodes is printed to
    /// stderr as `DUMP x o moves start end` (node counter interval).
    #[inline(always)]
    pub fn search(&mut self, pos: &Pos) -> bool {
        let dm = DUMP_MIN.load(Relaxed);
        if dm == 0 {
            return self.search_body(pos);
        }
        let start = self.stats.nodes;
        let r = self.search_body(pos);
        let n = self.stats.nodes - start;
        if !r && !self.aborted && n >= dm && self.cfg.attacker == 0 && pos.moves & 1 == 0 {
            eprintln!("DUMP {:x} {:x} {} {} {}", pos.stones[0], pos.stones[1], pos.moves, start, self.stats.nodes);
        }
        r
    }

    fn search_body(&mut self, pos: &Pos) -> bool {
        // a key computed by the parent for exactly this position
        let pending = self.pending_key.take();
        self.stats.nodes += 1;
        self.stats.by_moves[pos.moves as usize] += 1;
        if self.stats.nodes > self.local_limit {
            self.aborted = true;
            self.local_abort = true;
        }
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
        // restricted attempts (idea 44) honour small node limits exactly
        // (the check above runs only every 1,024 nodes)
        if self.cfg.node_limit != 0 && self.stats.nodes > self.cfg.node_limit && matches!(self.cfg.rule_half, 1 | 2 | 5 | 6 | 7 | 8) {
            self.aborted = true;
        }
        if self.aborted {
            return false;
        }
        let a = self.cfg.attacker;
        let me = pos.side();
        let opp = me ^ 1;
        let last_def = self.last_def;
        let playable = pos.playable();
        // Maker–Breaker relaxation: the defender's lines do not count
        let mut thr = pos.threats;
        if self.cfg.maker_breaker {
            thr[a ^ 1] = 0;
        }
        // Pattern table: every return below sets `self.expl` to the stones of
        // the winner's colour (attacker for true) that the result rests on.
        // Not with searches that leave moves out or run in several threads.
        let restricted = matches!(self.cfg.rule_half, 1 | 2 | 5 | 6 | 7 | 8);
        let pt = if self.cfg.maker_breaker || self.cfg.pass_prune || self.cfg.defender_limit > 0 || restricted || self.shared.is_some() { None } else { self.ptt };
        let px = pt.is_some();
        // the table itself is used only above the deep, cheap positions
        let ptab = pt.filter(|_| pos.moves < self.cfg.pat_max);
        // 1. the player to move has an opening
        if thr[me] & playable != 0 {
            if px {
                self.expl = line_stones(pos, me, (thr[me] & playable).trailing_zeros() as usize);
            }
            return me == a;
        }
        if pos.moves >= 63 {
            if px {
                // the attacker cannot complete a line with the last stone
                self.expl = if me == a { witnesses(pos, a ^ 1, 0) } else { 0 };
            }
            return false; // last stone cannot win (checked above) => draw
        }
        // 2./3. the opponent has openings
        let opp_open = thr[opp] & playable;
        if opp_open != 0 {
            let t = opp_open.trailing_zeros() as usize;
            let two = opp_open & (opp_open - 1);
            // two openings, or blocking creates an opening above
            if two != 0 || (opp_open << 16) & thr[opp] != 0 {
                if px {
                    let t2 = if two != 0 { two.trailing_zeros() as usize } else { t + 16 };
                    self.expl = witnesses(pos, opp, line_stones(pos, opp, t) | line_stones(pos, opp, t2));
                }
                return opp == a;
            }
            if me != a {
                self.last_def = t as u8;
            }
            let r = self.search(&pos.play(t));
            if px && !self.aborted {
                let winner = if r { a } else { a ^ 1 };
                self.expl = if winner == me {
                    self.expl & pos.stones[me]
                } else {
                    // the block was forced and does not help
                    witnesses(pos, opp, (self.expl & pos.stones[opp]) | line_stones(pos, opp, t))
                };
            }
            return r;
        }
        // moves not directly below an opponent threat
        let mut cand = playable & !(thr[opp] >> 16);
        if cand == 0 {
            if px {
                self.expl = fail_stones(pos, opp, 0);
            }
            return opp == a;
        }
        // Pass-move pruning: playable cells in the dead top run of a column are
        // pure tempo moves; all of them lead to equivalent positions
        // (tempo pooling theorem), so only one needs to be searched.
        if self.cfg.pass_prune && pos.moves >= 24 {
            let live = crate::ntt::live_cells(pos.stones[0], pos.stones[1]);
            let d = !live;
            let t3 = d & 0xFFFF_0000_0000_0000;
            let t2 = d & (t3 >> 16);
            let t1 = d & (t2 >> 16);
            let t0 = d & (t1 >> 16);
            let passes = cand & (t3 | t2 | t1 | t0);
            if passes & (passes - 1) != 0 {
                cand &= !passes | (passes & passes.wrapping_neg());
            }
        }
        // 5b. idea 51: a live line is left, but none the attacker could still
        // complete in the free cells that remain (not in pattern-recording
        // mode: the bound reads column heights, not just one side.s stones,
        // so it has no witness set of the usual shape)
        if self.cfg.windist > 0 && !px {
            let free = 64 - pos.moves;
            if free <= self.cfg.windist && win_distance(pos, a) > free {
                self.stats.windist_hits += 1;
                return false;
            }
        }
        // 5. attacker has no line left
        if !has_line(pos.stones[a] | !pos.occ()) {
            if px {
                // every line holds a defender stone
                self.expl = cover(pos.stones[a ^ 1], (1u128 << geo().lines.len()) - 1);
            }
            return false;
        }
        if self.cfg.claimeven && claimeven_refutes(pos, a) {
            self.expl = pos.stones[a ^ 1];
            return false;
        }
        if let Some(pt) = ptab {
            if let Some((r, m)) = pt.get(pos.occ(), pos.stones[a], pos.stones[a ^ 1]) {
                self.stats.pat[0] += 1;
                self.expl = m;
                return r;
            }
        }
        let use_tt = pos.moves < self.cfg.tt_max_moves;
        let key = if use_tt { pending.unwrap_or_else(|| self.tt.key(pos)) } else { 0 };
        if use_tt {
            self.stats.tt_queries += 1;
            if let Some(r) = self.tt.get(key) {
                self.stats.tt_hits += 1;
                // an exact hit: all stones of the winner
                self.expl = pos.stones[if r { a } else { a ^ 1 }];
                return r;
            }
        }
        let rules = pos.moves < self.cfg.rules_max_moves && pos.moves >= self.cfg.rules_min_moves;
        if rules {
            self.stats.rule_by_moves[pos.moves as usize][0] += 1;
        }
        if rules
            && self.cfg.pairing
            && (if self.cfg.aftereven {
                pairing_ae_refutes(pos, a)
            } else if self.cfg.pairing2 > 0 {
                pairing2_refutes(pos, a, self.cfg.pairing2)
            } else {
                pairing_refutes(pos, a)
            })
        {
            self.stats.pairing_hits += 1;
            self.stats.rule_by_moves[pos.moves as usize][1] += 1;
            if px {
                let cfg = self.cfg;
                self.expl = if cfg.pat_rules_all { pos.stones[a ^ 1] } else { rule_stones(pos, a ^ 1, |q| {
                    if cfg.aftereven {
                        pairing_ae_refutes(q, a)
                    } else if cfg.pairing2 > 0 {
                        pairing2_refutes(q, a, cfg.pairing2)
                    } else {
                        pairing_refutes(q, a)
                    }
                }) };
                self.stats.pat[2] += self.expl.count_ones() as u64;
                self.stats.pat[3] += pos.stones[a ^ 1].count_ones() as u64;
                if let Some(pt) = ptab.filter(|_| cfg.pat_leaves) {
                    pt.put(pos.occ(), false, self.expl);
                }
            }
            return false;
        }
        if self.cfg.allis_max_moves > pos.moves && a == 0 && me == 0 && crate::allis::defender_holds(pos) {
            self.stats.allis_hits += 1;
            self.expl = pos.stones[a ^ 1];
            return false;
        }
        if self.cfg.es && es_flat_refutes(pos, a) {
            self.stats.es_hits += 1;
            self.expl = pos.stones[a ^ 1];
            return false;
        }
        if rules
            && self.cfg.oddthreat
            && !(self.cfg.maker_breaker && a == 1)
            && (if self.cfg.oddthreat2 { odd_threat2_wins(pos, self.cfg.xae) } else { odd_threat_wins(pos) }
                || (self.cfg.twothreats && two_odd_threats_wins(pos)))
        {
            self.stats.oddthreat_hits += 1;
            self.stats.rule_by_moves[pos.moves as usize][2] += 1;
            if px {
                // X wins: X stones, whichever side is the attacker
                let cfg = self.cfg;
                self.expl = if cfg.pat_rules_all {
                    pos.stones[0]
                } else {
                    rule_stones(pos, 0, |q| (if cfg.oddthreat2 { odd_threat2_wins(q, cfg.xae) } else { odd_threat_wins(q) }) || (cfg.twothreats && two_odd_threats_wins(q)))
                };
                self.stats.pat[2] += self.expl.count_ones() as u64;
                self.stats.pat[3] += pos.stones[0].count_ones() as u64;
                if let Some(pt) = ptab.filter(|_| cfg.pat_leaves) {
                    pt.put(pos.occ(), a == 0, self.expl);
                }
            }
            return a == 0;
        }
        if rules && self.cfg.pairs_o && me == 0 && pairs_o_wins(pos) {
            self.stats.pairs_o_hits += 1;
            // O wins; the rule reads the occupancy and the O stones
            self.expl = pos.stones[1];
            if let Some(pt) = ptab.filter(|_| self.cfg.pat_leaves) {
                pt.put(pos.occ(), a == 1, self.expl);
            }
            return a == 1;
        }
        if self.cfg.allis_o_max > pos.moves && me == 0 && crate::allis::controller_wins(pos) {
            self.stats.allis_o_hits += 1;
            self.expl = pos.stones[1];
            return a == 1;
        }
        if self.cfg.static_min > 0 && pos.moves >= self.cfg.static_min {
            let (c0, n0) = (self.zst.calls, self.zst.total);
            let r = crate::zstatic::rule(&mut self.zst, pos, a, self.cfg.static_budget, self.cfg.static_strict);
            self.stats.static_calls += self.zst.calls - c0;
            self.stats.static_nodes += self.zst.total - n0;
            if let Some(r) = r {
                self.stats.static_hits += 1;
                // rests on the stones of both colours: keep all of the winner's
                self.expl = pos.stones[if r { a } else { a ^ 1 }];
                return r;
            }
        }
        if self.cfg.allis_max_moves > pos.moves && me == 1 && crate::allis::odd_threat_holds(pos) {
            self.stats.allis_hits += 1;
            self.expl = pos.stones[0];
            return a == 0;
        }
        let start = self.stats.nodes;

        // move ordering
        let rich = pos.moves < self.root_moves.saturating_add(self.cfg.order_plies);
        let hts = if rich && (self.cfg.dist_order > 0 || self.cfg.def_block > 0) { heights(pos.occ()) } else { [0; 16] };
        let mut moves = [(0u32, 0u8); 16];
        let mut n = 0;
        let mut c = cand;
        while c != 0 {
            let cell = c.trailing_zeros() as usize;
            c &= c - 1;
            let mut s = if self.cfg.policy && me == a {
                policy_key(pos, cell, playable)
            } else if self.cfg.parity_order {
                move_score_parity(pos, cell, playable)
            } else if self.cfg.dist_order > 0 && rich {
                move_score_dist(pos, cell, playable, &hts, self.cfg.dist_order)
            } else {
                move_score(pos, cell, playable)
            };
            if self.cfg.def_block > 0 && rich && me != a {
                s += cell_value(pos, cell, playable, &hts, self.cfg.dist_order, a) * self.cfg.def_block / 16;
            }
            if self.cfg.zlaw_order > 0 && pos.moves >= self.cfg.zlaw_min {
                if crate::zlaw::predict_x_wins(&pos.play(cell)) == Some(me == 0) {
                    s += self.cfg.zlaw_order;
                }
            }
            if self.cfg.narrow > 0 && rich && me == a {
                s += self.cfg.narrow * (16 - defender_replies(&pos.play(cell), a));
            }
            // insertion sort, best first
            let mut j = n;
            while j > 0 && moves[j - 1].0 < s {
                moves[j] = moves[j - 1];
                j -= 1;
            }
            moves[j] = (s, cell as u8);
            n += 1;
        }
        if self.cfg.interleave > 0 && me == a && n > 1 {
            let mut q = [(0u32, 0u8); 16];
            let mut f = [(0u32, 0u8); 16];
            let (mut nq, mut nf) = (0, 0);
            for &m in &moves[..n] {
                let r = pos.play(m.1 as usize);
                if r.threats[a] & r.playable() != 0 {
                    f[nf] = m;
                    nf += 1;
                } else {
                    q[nq] = m;
                    nq += 1;
                }
            }
            let mut k = 0;
            if self.cfg.interleave == 2 {
                for &m in q[..nq].iter().chain(f[..nf].iter()) {
                    moves[k] = m;
                    k += 1;
                }
            } else {
                for t in 0..nq.max(nf) {
                    if t < nq {
                        moves[k] = q[t];
                        k += 1;
                    }
                    if t < nf {
                        moves[k] = f[t];
                        k += 1;
                    }
                }
            }
        }
        if self.cfg.killer {
            let k = self.killer[pos.moves as usize];
            if let Some(i) = moves[..n].iter().position(|m| m.1 == k) {
                moves[..=i].rotate_right(1);
            }
        }

        if me == a {
            if let Some(h) = self.hints.as_ref().and_then(|h| h.get(&(pos.stones[0], pos.stones[1]))) {
                if let Some(i) = moves[..n].iter().position(|m| m.1 == *h) {
                    moves[..=i].rotate_right(1);
                }
            }
        }
        if self.cfg.defender_limit > 0 && me != a {
            n = n.min(self.cfg.defender_limit as usize);
        }
        // idea 45: limited discrepancy search over the solver's own order
        if self.cfg.rule_half == 8 && !self.cfg.rule_def && me == a && pos.moves >= self.cfg.rule_min {
            let deep = self.cfg.rule_ddepth > 0 && pos.moves >= self.cfg.rule_root + 2 * self.cfg.rule_ddepth;
            let early = self.cfg.rule_dfrom > 0 && pos.moves < self.cfg.rule_root + 2 * self.cfg.rule_dfrom;
            n = n.min(if deep || early { 1 } else { self.lds_width(&moves[..n]) });
        }
        // idea 44: every second attacker move is fixed by the rule
        if matches!(self.cfg.rule_half, 1..=7) && me == a && n > 1 && pos.moves >= self.cfg.rule_root && pos.moves >= self.cfg.rule_min {
            let off = ((self.cfg.rule_root & 1) as usize != a) as u32;
            let p = self.cfg.rule_period.max(1);
            if pos.moves >= self.cfg.rule_root + off && ((pos.moves - self.cfg.rule_root - off) / 2) % p == p - 1 {
                let up = last_def as usize + 16;
                let follow = matches!(self.cfg.rule_half, 1 | 3);
                let keep_best = match self.cfg.rule_half {
                    5 => 1,
                    6 => 2,
                    7 => 3,
                    _ => 0,
                };
                let cell = if keep_best > 0 {
                    moves[0].1
                } else if follow && last_def != 255 && up < 64 && moves[..n].iter().any(|m| m.1 as usize == up) {
                    up as u8
                } else {
                    rule_greedy(pos, me, &moves[..n])
                };
                if keep_best > 0 {
                    n = n.min(keep_best);
                } else if restricted {
                    moves[0] = (0, cell);
                    n = 1;
                } else if let Some(i) = moves[..n].iter().position(|m| m.1 == cell) {
                    moves[..=i].rotate_right(1);
                }
            }
        }
        // Null move: if the attacker, moving twice, wins by a forcing
        // sequence, every defender move that does not disturb the sequence
        // loses to it (checked by replaying it).
        if self.cfg.vcf_or > 0 && me == a && pos.moves >= self.cfg.vcf_min {
            let mut seq = Seq::default();
            if find_forcing(pos, a, self.cfg.vcf_or, &mut seq) {
                self.stats.vcf[1] += 1;
                self.last_seq = seq;
                if use_tt {
                    self.tt.put(key, true, 1);
                }
                if px {
                    self.expl = forcing_stones(pos, a, seq.moves());
                }
                if let Some(pt) = ptab {
                    pt.put(pos.occ(), true, self.expl);
                    self.stats.pat[1] += 1;
                }
                return true;
            }
        }
        // stones used by the refutations of the mover's failed moves
        let mut acc = 0u64;
        if self.cfg.vcf > 0 && me != a && pos.moves >= self.cfg.vcf_min {
            self.stats.vcf[0] += 1;
            let mut pass = *pos;
            pass.moves += 1;
            let mut seq = Seq::default();
            if find_forcing(&pass, a, self.cfg.vcf, &mut seq) {
                self.stats.vcf[1] += 1;
                let mut k = 0;
                for i in 0..n {
                    let child = pos.play(moves[i].1 as usize);
                    if replay_forcing(&child, a, seq.moves()) {
                        self.stats.vcf[2] += 1;
                        if px {
                            acc |= forcing_stones(&child, a, seq.moves());
                        }
                    } else {
                        moves[k] = moves[i];
                        k += 1;
                    }
                }
                n = k;
                if n == 0 {
                    if use_tt {
                        self.tt.put(key, true, 1);
                    }
                    if px {
                        self.expl = fail_stones(pos, a, acc);
                    }
                    if let Some(pt) = ptab {
                        pt.put(pos.occ(), true, self.expl);
                        self.stats.pat[1] += 1;
                    }
                    return true;
                }
            }
        }
        if self.cfg.depth_limit != 0 && pos.moves >= self.cfg.depth_limit {
            self.unknown = true;
            return false;
        }
        // idea 45, defender side: placed after the null-move pruning above,
        // whose attacker wins would otherwise rest on the cut moves
        if self.cfg.rule_half == 8 && self.cfg.rule_def && me != a && pos.moves >= self.cfg.rule_min {
            let deep = self.cfg.rule_ddepth > 0 && pos.moves >= self.cfg.rule_root + 2 * self.cfg.rule_ddepth;
            let early = self.cfg.rule_dfrom > 0 && pos.moves < self.cfg.rule_root + 2 * self.cfg.rule_dfrom;
            n = n.min(if deep || early { 1 } else { self.lds_width(&moves[..n]) });
        }
        let want = me == a; // attacker to move: OR node; defender: AND node
        // Enhanced transposition cutoff: a child already known to give the
        // cut decides this node without searching.
        if pos.moves < self.cfg.etc_max_moves && pos.moves + 1 < self.cfg.tt_max_moves {
            for &(_, cell) in &moves[..n] {
                let child = pos.play(cell as usize);
                if self.tt.get(self.tt.key(&child)) == Some(want) {
                    self.stats.etc_hits += 1;
                    if use_tt {
                        self.tt.put(key, want, 1);
                    }
                    self.expl = pos.stones[me];
                    return want;
                }
            }
        }
        let mut result = !want;
        let kind = (!want) as usize;
        self.stats.expanded[kind] += 1;
        self.stats.exp_by_moves[kind][pos.moves as usize] += 1;
        let parallel = self.shared.is_some() && pos.moves < self.busy_moves;
        // stones of the move that gave the cut
        let mut cut = 0u64;
        // some child was left open by the depth limit
        let mut open = false;
        // late Allis rules: not with the pattern table (its stones would be wrong)
        let mut late_on = self.cfg.late_allis > 0 && !px;
        if want && n > 1 && pos.moves < self.cfg.probe_moves && !px {
            result = self.expand_probing(pos, &moves[..n]);
            if self.aborted {
                return false;
            }
        } else if parallel {
            result = self.expand_abdada(pos, &moves[..n], want);
            if self.aborted {
                return false;
            }
        } else if self.cfg.prefetch && use_tt && pos.moves + 1 < self.cfg.tt_max_moves {
            let sib_on = self.cfg.vcf_sib && !want;
            let mut sib = Seq::default();
            // pipelined: the next child's bucket is fetched while this one is searched
            let mut next = pos.play(moves[0].1 as usize);
            let mut next_key = self.tt.key(&next);
            self.tt.prefetch(next_key);
            if let Some(pt) = ptab.filter(|_| pos.moves + 1 < self.cfg.pat_max) {
                pt.prefetch(next.occ());
            }
            for i in 0..n {
                let child = next;
                let child_key = next_key;
                if i + 1 < n {
                    next = pos.play(moves[i + 1].1 as usize);
                    next_key = self.tt.key(&next);
                    self.tt.prefetch(next_key);
                    if let Some(pt) = ptab.filter(|_| pos.moves + 1 < self.cfg.pat_max) {
                        pt.prefetch(next.occ());
                    }
                }
                let r = if sib.n > 0 && replay_forcing(&child, a, sib.moves()) {
                    self.stats.vcf[2] += 1;
                    if px {
                        self.expl = forcing_stones(&child, a, sib.moves());
                    }
                    true
                } else {
                    self.pending_key = Some(child_key);
                    self.last_seq.n = 0;
                    if !want {
                        self.last_def = moves[i].1;
                    }
                    let d = if want != self.cfg.rule_def && self.cfg.rule_half == 8 { self.lds_cost(&moves[..n], i) } else { 0 };
                    self.disc_left -= d;
                    let n0 = self.stats.nodes;
                    let r = self.search(&child);
                    self.disc_left += d;
                    if want && !self.aborted {
                        let c = 2 * (child.threats[a] & child.playable() != 0) as usize + (i > 0) as usize;
                        self.stats.xcls[c][0] += 1;
                        self.stats.xcls[c][1] += r as u64;
                        self.stats.xcls[c][2] += self.stats.nodes - n0;
                    }
                    if r && sib_on && self.last_seq.n > 0 {
                        sib = self.last_seq;
                    }
                    r
                };
                if self.aborted {
                    return false;
                }
                if std::mem::take(&mut self.unknown) {
                    // an open child: the attacker may still find another win;
                    // the defender node cannot be proven either way here
                    open = true;
                    if want {
                        continue;
                    }
                    break;
                }
                if r == want {
                    cut = self.expl;
                } else {
                    acc |= self.expl;
                }
                if r == want {
                    result = want;
                    self.stats.cut_index_sum[kind] += i as u64 + 1;
                    self.killer[pos.moves as usize] = moves[i].1;
                    if want {
                        if let Some(rec) = self.record.as_mut() {
                            rec.insert((pos.stones[0], pos.stones[1]), moves[i].1);
                        }
                    }
                    break;
                }
                if late_on && i + 1 < n && self.stats.nodes - start > self.cfg.late_allis {
                    late_on = false;
                    if let Some(v) = self.late_rule(pos) {
                        result = v;
                        break;
                    }
                }
            }
        } else {
            let sib_on = self.cfg.vcf_sib && !want;
            let mut sib = Seq::default();
            for (i, &(_, cell)) in moves[..n].iter().enumerate() {
                let child = pos.play(cell as usize);
                let r = if sib.n > 0 && replay_forcing(&child, a, sib.moves()) {
                    self.stats.vcf[2] += 1;
                    if px {
                        self.expl = forcing_stones(&child, a, sib.moves());
                    }
                    true
                } else {
                    self.last_seq.n = 0;
                    if !want {
                        self.last_def = cell;
                    }
                    let d = if want != self.cfg.rule_def && self.cfg.rule_half == 8 { self.lds_cost(&moves[..n], i) } else { 0 };
                    self.disc_left -= d;
                    let n0 = self.stats.nodes;
                    let r = self.search(&child);
                    self.disc_left += d;
                    if want && !self.aborted {
                        let c = 2 * (child.threats[a] & child.playable() != 0) as usize + (i > 0) as usize;
                        self.stats.xcls[c][0] += 1;
                        self.stats.xcls[c][1] += r as u64;
                        self.stats.xcls[c][2] += self.stats.nodes - n0;
                    }
                    if r && sib_on && self.last_seq.n > 0 {
                        sib = self.last_seq;
                    }
                    r
                };
                if self.aborted {
                    return false;
                }
                if std::mem::take(&mut self.unknown) {
                    // an open child: the attacker may still find another win;
                    // the defender node cannot be proven either way here
                    open = true;
                    if want {
                        continue;
                    }
                    break;
                }
                if r == want {
                    cut = self.expl;
                } else {
                    acc |= self.expl;
                }
                if r == want {
                    result = want;
                    self.stats.cut_index_sum[kind] += i as u64 + 1;
                    self.killer[pos.moves as usize] = cell;
                    if want {
                        if let Some(rec) = self.record.as_mut() {
                            rec.insert((pos.stones[0], pos.stones[1]), cell);
                        }
                    }
                    break;
                }
                if late_on && i + 1 < n && self.stats.nodes - start > self.cfg.late_allis {
                    late_on = false;
                    if let Some(v) = self.late_rule(pos) {
                        result = v;
                        break;
                    }
                }
            }
        }
        if open && !(want && result) {
            // no proof either way
            self.unknown = true;
            return false;
        }
        if result != want {
            self.stats.no_cut[kind] += 1;
            if kind == 0 {
                let w = 64 - (self.stats.nodes - start).leading_zeros();
                self.stats.fail_work[w.min(31) as usize] += 1;
            }
        }
        // with the rule (idea 44) a failure is no disproof: keep only wins
        if use_tt && (result != self.cfg.rule_def || !restricted) {
            let work = 64 - (self.stats.nodes - start).leading_zeros();
            self.tt.put(key, result, work);
        }
        if px {
            // the mover's good move, or the stones that refute all its moves
            self.expl = if result == want { cut & pos.stones[me] } else { fail_stones(pos, opp, acc) };
        }
        if let Some(pt) = ptab {
            pt.put(pos.occ(), result, self.expl);
            self.stats.pat[1] += 1;
        }
        if pos.moves == self.sample_moves && self.samples.len() < 200_000 {
            self.samples.push((*pos, result, self.stats.nodes - start));
        }
        result
    }
}

impl<'a, T: Table + ?Sized> Solver<'a, T> {
    /// Iterative widening at attacker nodes: every unresolved move is searched
    /// with a node budget; budgets grow 4x per round. The first proven win is
    /// taken; work of aborted probes is kept in the transposition table.
    /// Discrepancies spent by taking child i (idea 45: its rank; idea 49:
    /// the earlier children with a clearly higher score).
    fn lds_cost(&self, moves: &[(u32, u8)], i: usize) -> u32 {
        match self.cfg.rule_gap {
            u32::MAX => i as u32,
            g => moves[..i].iter().filter(|m| m.0 as u64 * 100 > moves[i].0 as u64 * (100 + g as u64)).count() as u32,
        }
    }

    /// Number of leading children the discrepancies left allow.
    fn lds_width(&self, moves: &[(u32, u8)]) -> usize {
        if self.cfg.rule_gap == u32::MAX {
            return self.disc_left as usize + 1;
        }
        let mut k = 1;
        while k < moves.len() && self.lds_cost(moves, k) <= self.disc_left {
            k += 1;
        }
        k
    }

    fn expand_probing(&mut self, pos: &Pos, moves: &[(u32, u8)]) -> bool {
        let mut lost = [false; 16];
        let mut budget = self.cfg.probe_budget.max(16);
        loop {
            let mut open = false;
            for (i, &(_, cell)) in moves.iter().enumerate() {
                if lost[i] {
                    continue;
                }
                let old = self.local_limit;
                self.local_limit = self.stats.nodes.saturating_add(budget).min(old);
                let r = self.search(&pos.play(cell as usize));
                self.local_limit = old;
                if self.aborted {
                    if self.local_abort && self.stats.nodes <= old {
                        // our own window expired: try the other moves first
                        self.aborted = false;
                        self.local_abort = false;
                        open = true;
                        continue;
                    }
                    return false;
                }
                if r {
                    return true;
                }
                lost[i] = true;
            }
            if !open {
                return false;
            }
            budget = budget.saturating_mul(4);
        }
    }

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
                for d in 0..65 {
                    t.by_moves[d] += s.stats.by_moves[d];
                    t.exp_by_moves[0][d] += s.stats.exp_by_moves[0][d];
                    t.exp_by_moves[1][d] += s.stats.exp_by_moves[1][d];
                }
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
            for (claimeven, pairing, oddthreat, pairing2, aftereven) in [(false, false, false, 0, false), (true, false, false, 0, false), (false, true, true, 0, true), (false, true, false, 2, false)] {
                let es = pairing2 == 2;
                let oddthreat2 = aftereven;
                let pass_prune = aftereven || claimeven;
                let probe_moves = if pairing2 == 2 { 64 } else { 0 };
                let allis_max_moves = if aftereven { 64 } else { 0 };
                let mut s0 = Solver::new(&tt0, Config { attacker: 0, claimeven, pairing, oddthreat, pairing2, aftereven, es, oddthreat2, pass_prune, probe_moves, probe_budget: 8, allis_max_moves, ..Default::default() });
                let mut s1 = Solver::new(&tt1, Config { attacker: 1, claimeven, pairing, oddthreat, pairing2, aftereven, es, oddthreat2, pass_prune, probe_moves, probe_budget: 8, allis_max_moves, ..Default::default() });
                assert_eq!(s0.solve(&pos).unwrap(), exact == 1, "X {}", pos.to_string_board());
                assert_eq!(s1.solve(&pos).unwrap(), exact == -1, "O {}", pos.to_string_board());
                let mut n0 = Solver::new(&nt[0], Config { attacker: 0, claimeven, pairing, oddthreat, ..Default::default() });
                let mut n1 = Solver::new(&nt[1], Config { attacker: 1, claimeven, pairing, oddthreat, ..Default::default() });
                assert_eq!(n0.solve(&pos).unwrap(), exact == 1);
                assert_eq!(n1.solve(&pos).unwrap(), exact == -1);
                let mut t0 = Solver::new(&tt_tempo[0], Config { attacker: 0, claimeven, pairing, oddthreat, pairing2, aftereven, es, oddthreat2, pass_prune, probe_moves, probe_budget: 8, allis_max_moves, ..Default::default() });
                let mut t1 = Solver::new(&tt_tempo[1], Config { attacker: 1, claimeven, pairing, oddthreat, pairing2, aftereven, es, oddthreat2, pass_prune, probe_moves, probe_budget: 8, allis_max_moves, ..Default::default() });
                assert_eq!(t0.solve(&pos).unwrap(), exact == 1, "tempo X");
                assert_eq!(t1.solve(&pos).unwrap(), exact == -1, "tempo O");
            }
        }
        eprintln!("value distribution (O win, draw, X win): {counts:?}");
        assert!(counts.iter().all(|&c| c > 0));
    }
}

#[cfg(test)]
mod aftereven_tests {
    use super::*;
    use crate::board::Pos;

    /// Builds a position from explicit stone sets (threats recomputed).
    fn make(x: u64, o: u64) -> Pos {
        let mut p = Pos { stones: [x, o], threats: [0, 0], moves: (x | o).count_ones() };
        p.threats = p.recompute_threats();
        p
    }

    #[test]
    fn aftereven_fires() {
        // Layer 0 completely filled without a line for anyone; every column has
        // height 1, so... use height 2: fill layers 0 and 1 drawn-ish.
        // Layer 0: X O X O / O X O X / X O X O / O X O X  (checkerboard: no line? diagonals!)
        // Simpler: search random positions for a case where the plain pairing
        // test fails but the aftereven version succeeds.
        let mut rng = crate::rng::Rng::new(5);
        let mut fired = 0;
        let mut checked = 0;
        for _ in 0..200000 {
            let d = 2 * (6 + rng.below(16) as u32);
            let p = crate::positions::random_position(&mut rng, d);
            let _ = make(0, 0);
            if pairing_refutes(&p, 0) {
                assert!(pairing_ae_refutes(&p, 0));
                continue;
            }
            checked += 1;
            if pairing_ae_refutes(&p, 0) {
                fired += 1;
            }
        }
        eprintln!("checked {checked} aftereven fired {fired}");
        assert!(fired > 0);
    }
}

#[cfg(test)]
mod oddthreat2_tests {
    use super::*;
    use crate::tt::{PaperTT, Replace};

    #[test]
    fn oddthreat2_sound() {
        let tt = PaperTT::new(1 << 29, Replace::TwoBig);
        let mut rng = crate::rng::Rng::new(99);
        let (mut claims, mut new_claims) = (0, 0);
        for _ in 0..400_000 {
            let d = 2 * (12 + rng.below(13) as u32) + 1; // O to move
            let p = crate::positions::random_position(&mut rng, d);
            let with_ae = odd_threat2_wins(&p, true);
            assert!(!odd_threat2_wins(&p, false) || with_ae);
            if !with_ae {
                continue;
            }
            claims += 1;
            if !odd_threat2_wins(&p, false) {
                new_claims += 1;
            }
            let mut s = Solver::new(&tt, Config { attacker: 0, ..Default::default() });
            assert!(s.solve(&p).unwrap(), "{}", p.to_string_board());
        }
        eprintln!("odd-threat2+aftereven claims {claims}, beyond odd-threat2 {new_claims}");
        assert!(new_claims > 0);
    }
}

#[cfg(test)]
mod twothreat_probe {
    use super::*;
    use crate::ntt::{KeyMode, NormTT};

    #[test]
    #[ignore]
    fn probe_two_odd_threats() {
        let tt = NormTT::new(1 << 30, KeyMode::Tempo);
        let mut rng = crate::rng::Rng::new(12);
        let cfg = Config { attacker: 0, pairing: true, oddthreat: true, oddthreat2: true, xae: true, aftereven: true, ..Default::default() };
        let (mut xwins, mut caught, mut two, mut two_missed) = (0, 0, 0, 0);
        for i in 0..20000 {
            let d = 2 * (15 + (i % 10) as u32) + 1;
            let p = crate::positions::random_position(&mut rng, d);
            let mut s = Solver::new(&tt, cfg);
            if !s.solve(&p).unwrap() {
                continue;
            }
            xwins += 1;
            let c = odd_threat2_wins(&p, true);
            caught += c as u32;
            let occ = p.occ();
            let cols = occ & !(occ >> 16) & (p.threats[0] >> 32) & 0xFFFF;
            if cols.count_ones() >= 2 {
                two += 1;
                if !c {
                    two_missed += 1;
                }
            }
        }
        eprintln!("O to move, X wins: {xwins}; caught by rule 5: {caught}; with >=2 odd-threat columns: {two}, of which not caught: {two_missed}");
    }
}

#[cfg(test)]
mod twothreats_tests {
    use super::*;
    use crate::tt::{PaperTT, Replace};

    #[test]
    fn two_odd_threats_sound() {
        let tt = PaperTT::new(1 << 29, Replace::TwoBig);
        let mut rng = crate::rng::Rng::new(1234);
        let (mut claims, mut new_claims) = (0, 0);
        for _ in 0..1_500_000 {
            let d = 2 * (10 + rng.below(15) as u32) + 1; // O to move
            let p = crate::positions::random_position(&mut rng, d);
            if !two_odd_threats_wins(&p) {
                continue;
            }
            claims += 1;
            if !odd_threat2_wins(&p, true) {
                new_claims += 1;
            }
            let mut s = Solver::new(&tt, Config { attacker: 0, ..Default::default() });
            assert!(s.solve(&p).unwrap(), "{}", p.to_string_board());
        }
        eprintln!("two-odd-threats claims {claims}, not seen by rule 5 + aftereven: {new_claims}");
        assert!(claims > 0);
    }
}

#[cfg(test)]
#[test]
fn pairs_o_is_sound() {
    use crate::ntt::{KeyMode, NormTT};
    let mut rng = crate::rng::Rng::new(28);
    let (mut fired, mut hits) = (0, 0);
    // direct check: wherever the rule fires, a plain search confirms O's win
    for i in 0..20_000 {
        let p = crate::positions::random_position(&mut rng, 24 + 2 * (i % 14) as u32);
        if p.side() == 0 && pairs_o_wins(&p) {
            fired += 1;
            let tt = NormTT::new(1 << 22, KeyMode::Tempo);
            assert!(Solver::new(&tt, Config { attacker: 1, ..Default::default() }).solve(&p).unwrap(), "pairs-O wrong\n{}", p.to_string_board());
        }
    }
    // inside the search: values unchanged for both attackers
    for i in 0..400 {
        let p = crate::positions::random_position(&mut rng, 28 + 2 * (i % 11) as u32);
        for attacker in 0..2 {
            let cfg = Config { attacker, pairing: true, oddthreat: true, oddthreat2: true, xae: true, aftereven: true, twothreats: true, ..Default::default() };
            let run = |pairs_o: bool| {
                let tt = NormTT::new(1 << 22, KeyMode::Tempo);
                let mut s = Solver::new(&tt, Config { pairs_o, ..cfg });
                (s.solve(&p), s.stats.pairs_o_hits)
            };
            let (v, h) = run(true);
            assert_eq!(v, run(false).0, "attacker {attacker}\n{}", p.to_string_board());
            hits += h;
        }
    }
    eprintln!("pairs-O fired at {fired} roots, {hits} hits inside searches");
    assert!(fired > 50 && hits > 1000, "{fired} {hits}");
}

#[cfg(test)]
#[test]
fn allis_o_is_sound() {
    use crate::ntt::{KeyMode, NormTT};
    let mut rng = crate::rng::Rng::new(29);
    let (mut fired, mut hits) = (0, 0);
    // direct check: wherever the rule fires, a plain search confirms O's win
    for i in 0..6000 {
        let p = crate::positions::random_position(&mut rng, 24 + 2 * (i % 12) as u32);
        if p.side() == 0 && crate::allis::controller_wins(&p) {
            fired += 1;
            let tt = NormTT::new(1 << 22, KeyMode::Tempo);
            assert!(Solver::new(&tt, Config { attacker: 1, ..Default::default() }).solve(&p).unwrap(), "allis-O wrong\n{}", p.to_string_board());
        }
    }
    // inside the search: values unchanged for both attackers
    for i in 0..300 {
        let p = crate::positions::random_position(&mut rng, 30 + 2 * (i % 9) as u32);
        for attacker in 0..2 {
            let cfg = Config { attacker, pairing: true, oddthreat: true, oddthreat2: true, xae: true, aftereven: true, twothreats: true, ..Default::default() };
            let run = |allis_o_max: u32| {
                let tt = NormTT::new(1 << 22, KeyMode::Tempo);
                let mut s = Solver::new(&tt, Config { allis_o_max, ..cfg });
                (s.solve(&p), s.stats.allis_o_hits)
            };
            let (v, h) = run(64);
            assert_eq!(v, run(0).0, "attacker {attacker}\n{}", p.to_string_board());
            hits += h;
        }
    }
    eprintln!("allis-O fired at {fired} roots, {hits} hits inside searches");
    assert!(fired > 50 && hits > 1000, "{fired} {hits}");
}

#[cfg(test)]
#[test]
fn late_allis_changes_no_value() {
    use crate::ntt::{KeyMode, NormTT};
    let mut rng = crate::rng::Rng::new(30);
    let mut hits = 0;
    for i in 0..300 {
        let p = crate::positions::random_position(&mut rng, 26 + 2 * (i % 10) as u32);
        for attacker in 0..2 {
            let cfg = Config { attacker, pairing: true, oddthreat: true, oddthreat2: true, xae: true, aftereven: true, twothreats: true, pairs_o: true, ..Default::default() };
            let run = |late_allis: u64| {
                let tt = NormTT::new(1 << 22, KeyMode::Tempo);
                let mut s = Solver::new(&tt, Config { late_allis, ..cfg });
                (s.solve(&p), s.stats.late_hits)
            };
            let (v, h) = run(50);
            assert_eq!(v, run(0).0, "attacker {attacker}\n{}", p.to_string_board());
            hits += h;
        }
    }
    eprintln!("late Allis rules settled {hits} nodes");
    assert!(hits > 100, "{hits}");
}

#[test]
fn static_rule_is_sound() {
    use crate::ntt::{KeyMode, NormTT};
    let mut rng = crate::rng::Rng::new(31);
    let mut st = crate::zstatic::Static::new();
    let (mut fired, mut values) = ([[0u32; 2]; 2], 0);
    for i in 0..1500 {
        let p = crate::positions::random_position(&mut rng, 40 + (i % 21) as u32);
        let last = p.side() ^ 1;
        if crate::board::has_line(p.stones[last]) || p.threats[p.side()] & p.playable() != 0 {
            continue;
        }
        for attacker in 0..2 {
            let tt = NormTT::new(1 << 20, KeyMode::Tempo);
            let mut s = Solver::new(&tt, Config { attacker, ..Default::default() });
            let v = s.solve(&p);
            for strict in [true, false] {
                let Some(r) = crate::zstatic::rule(&mut st, &p, attacker, 1 << 16, strict) else { continue };
                assert_eq!(Some(r), v, "attacker {attacker} strict {strict}\n{}", p.to_string_board());
                fired[strict as usize][r as usize] += 1;
            }
        }
        // the whole search with the rule gives the same value
        if i % 5 == 0 {
            for attacker in 0..2 {
                let cfg = Config { attacker, pairing: true, oddthreat: true, oddthreat2: true, xae: true, aftereven: true, twothreats: true, pairs_o: true, ..Default::default() };
                let run = |static_min: u32, static_strict: bool| {
                    let tt = NormTT::new(1 << 20, KeyMode::Tempo);
                    let mut s = Solver::new(&tt, Config { static_min, static_strict, ..cfg });
                    s.solve(&p)
                };
                let v = run(0, true);
                assert_eq!(run(30, true), v, "attacker {attacker}\n{}", p.to_string_board());
                assert_eq!(run(30, false), v, "attacker {attacker}\n{}", p.to_string_board());
                values += 1;
            }
        }
    }
    eprintln!("static rule fired (strict / half-static; false, true): {fired:?}; {values} values compared");
    assert!(fired[0][0] > 100 && fired[0][1] > 100, "{fired:?}");
}

/// Idea 51: a lower bound on how many more stones must be placed before `a`
/// can complete a line, `u32::MAX` if `a` has no line free of the opponent's
/// stones. Two sound reasons a line takes time:
///
/// * **gravity**: every cell below a line cell must be filled first, by
///   either player (`fill`);
/// * **alternation**: of the next `d` stones only every second one is `a`'s,
///   so `a` needs `d >= 2k - 1` plies for its `k` missing line cells (`2k` if
///   the opponent moves now), and `d` has the parity of `a`'s own plies.
///
/// Every line is either vertical (4 cells in one column) or has its 4 cells
/// in 4 distinct columns, so `fill` costs 4 lookups per line.
/// Column heights of `occ` (gravity: a column is filled bottom-up).
#[inline]
pub fn heights(occ: u64) -> [u32; 16] {
    let mut h = [0u32; 16];
    for (c, hc) in h.iter_mut().enumerate() {
        *hc = (occ & (COLUMN << c)).count_ones();
    }
    h
}

const COLUMN: u64 = 0x0001_0001_0001_0001;

/// Plies until the owner of `own` can complete line `l`, assuming it is live
/// (`l & opp == 0`); `odd` iff the owner moves now. See `win_distance`.
#[inline]
pub fn line_distance(l: u64, own: u64, h: &[u32; 16], odd: bool) -> u32 {
    let k = 4 - (l & own).count_ones();
    if k == 0 {
        return 0;
    }
    let mut fill = 0;
    let mut m = l;
    while m != 0 {
        let cell = m.trailing_zeros() as usize;
        m &= m - 1;
        let (c, z) = (cell & 15, cell >> 4);
        // a vertical line has 4 cells in one column: only its top cell counts
        if m & (COLUMN << c) != 0 {
            continue;
        }
        fill += (z as u32 + 1).saturating_sub(h[c]);
    }
    // round `fill` up to the owner's ply parity, and at least 2k - 1 (or 2k)
    (fill + u32::from(fill % 2 != u32::from(odd))).max(2 * k - u32::from(odd))
}

pub fn win_distance(pos: &Pos, a: usize) -> u32 {
    let own = pos.stones[a];
    let opp = pos.stones[a ^ 1];
    let h = heights(own | opp);
    let odd = pos.side() == a;
    let mut best = u32::MAX;
    for &l in &geo().lines {
        if l & opp == 0 {
            best = best.min(line_distance(l, own, &h, odd));
            if best <= 1 {
                break;
            }
        }
    }
    best
}

/// Idea 51: `move_score` weighted by how far each line still is from being
/// completable. The base weights are unchanged; a line `d` plies away is
/// scaled by `16 / (16 + p * d)`, so with `p = 0` this is exactly
/// `move_score`. Gravity makes `d` large for lines whose support is still
/// missing, which the plain score cannot see.
pub fn move_score_dist(pos: &Pos, cell: usize, playable: u64, h: &[u32; 16], p: u32) -> u32 {
    cell_value(pos, cell, playable, h, p, pos.side())
}

/// Idea 53: what `cell` is worth *to `side`*, whoever is to move: the lines
/// through it that hold no stone of the other player, weighted as in
/// `move_score` and scaled by `256 / (16 + p * d)` with `d` the line's
/// distance (idea 51) after the cell is taken. With `side == pos.side()` and
/// `p == 0` this is exactly `move_score`.
///
/// For a *defender* move the interesting value is the attacker's: the plain
/// `move_score` ranks the defender's replies by how well they build the
/// defender's own lines and has no blocking term at all.
pub fn cell_value(pos: &Pos, cell: usize, playable: u64, h: &[u32; 16], p: u32, side: usize) -> u32 {
    let g = geo();
    let own = pos.stones[side];
    let opp = pos.stones[side ^ 1];
    let after = (playable & !bit(cell)) | (bit(cell) << 16);
    let mut hc = *h;
    hc[cell & 15] += 1;
    let mut score = 0;
    for &l in &g.cell_lines[cell][..g.cell_nlines[cell] as usize] {
        if l & opp != 0 {
            continue;
        }
        let base = match (l & own).count_ones() {
            0 => 1,
            1 => 10,
            _ => {
                let rest = l & !own & !bit(cell);
                if rest & after != 0 { 1000 } else { 100 }
            }
        };
        if p == 0 {
            score += base * 16;
        } else {
            // the cell counts as `side`'s, and after it the other player moves
            let d = line_distance(l, own | bit(cell), &hc, false);
            score += base * 256 / (16 + p * d);
        }
    }
    score
}

#[cfg(test)]
mod windist_tests {
    use super::*;
    use crate::positions::random_position;

    /// Shortest number of plies after which `a` has a line, over *all* play by
    /// both sides (the opponent cooperates): the quantity `win_distance` must
    /// not overestimate. `None` if there is none within `depth`.
    fn shortest(pos: &Pos, a: usize, depth: u32) -> Option<u32> {
        if has_line(pos.stones[a]) {
            return Some(0);
        }
        if depth == 0 {
            return None;
        }
        let mut m = pos.playable();
        let mut best = None;
        while m != 0 {
            let cell = m.trailing_zeros() as usize;
            m &= m - 1;
            if let Some(d) = shortest(&pos.play(cell), a, depth - 1) {
                best = Some(best.map_or(d + 1, |b: u32| b.min(d + 1)));
            }
        }
        best
    }

    #[test]
    fn win_distance_is_a_lower_bound() {
        let mut rng = crate::rng::Rng::new(7);
        let depth = 5;
        let (mut tight, mut loose, mut checked) = (0, 0, 0);
        let mut gap = [0u32; 8];
        for i in 0..4000 {
            let pos = random_position(&mut rng, 40 + i % 20);
            for a in 0..2 {
                if has_line(pos.stones[0]) || has_line(pos.stones[1]) {
                    continue;
                }
                let b = win_distance(&pos, a);
                if let Some(t) = shortest(&pos, a, depth) {
                    assert!(b <= t, "bound {b} > shortest {t} for attacker {a} in {pos:?}");
                    checked += 1;
                    gap[((t - b) as usize).min(7)] += 1;
                    if b == t {
                        tight += 1;
                    } else {
                        loose += 1;
                    }
                }
            }
        }
        println!("checked {checked} reachable wins: {tight} exact, {loose} below the truth; gap histogram {gap:?}");
        assert!(checked > 100, "too few positions with a win within {depth} plies");
    }
}
