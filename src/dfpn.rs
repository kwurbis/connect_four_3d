//! Depth-first proof-number search (df-pn, Nagai 2002) with the 1+ε trick
//! (Pawlewicz & Lew 2007).
//!
//! Alpha-beta style search commits to the first winning attacker move its
//! move ordering finds; the cheapest winning move can be orders of magnitude
//! cheaper (idea 10). Proof-number search instead always works on the child
//! with the smallest proof number, so it tends to find small proofs. df-pn
//! keeps the proof and disproof numbers in a transposition table instead of
//! an explicit tree.
//!
//! Static evaluation is the same as in `Solver::search` (immediate wins,
//! forced moves, the knowledge rules). Positions with at least `dfs_from`
//! stones are handed to the boolean depth-first solver (with its own table).

use crate::board::{has_line, Pos};
use crate::ntt::KeyMode;
#[cfg(test)]
use crate::ntt::NormTT;
use crate::solver::{
    claimeven_refutes, move_score, odd_threat2_wins, odd_threat_wins, pairing2_refutes, pairing_ae_refutes, pairing_refutes,
    two_odd_threats_wins, Config, Solver, Table,
};

pub const INF: u32 = u32::MAX / 4;

/// Position features for the learned initial numbers (idea 15), from X's
/// point of view: stones, candidate moves, X threats on X's rows (z = 0, 2)
/// and on O's rows, O threats on O's rows and on X's rows, X / O threats
/// directly above a playable cell, X lines with 1 / 2 stones and no O stone,
/// the same for O, and empty lines.
pub fn pn_features(p: &Pos) -> [f64; 12] {
    let g = crate::board::geo();
    let (x, o) = (p.stones[0], p.stones[1]);
    let occ = x | o;
    let playable = p.playable();
    const XROWS: u64 = 0x0000_FFFF_0000_FFFF;
    let tx = p.threats[0] & !occ;
    let to = p.threats[1] & !occ;
    let mut live = [[0u32; 4]; 2];
    for &l in &g.lines {
        if l & o == 0 {
            live[0][(l & x).count_ones() as usize] += 1;
        }
        if l & x == 0 {
            live[1][(l & o).count_ones() as usize] += 1;
        }
    }
    let cand = (playable & !(p.threats[p.side() ^ 1] >> 16)).count_ones();
    [
        p.moves as f64,
        cand as f64,
        (tx & XROWS).count_ones() as f64,
        (tx & !XROWS).count_ones() as f64,
        (to & !XROWS).count_ones() as f64,
        (to & XROWS).count_ones() as f64,
        (tx & (playable << 16)).count_ones() as f64,
        (to & (playable << 16)).count_ones() as f64,
        live[0][1] as f64,
        live[0][2] as f64,
        live[1][1] as f64,
        live[1][2] as f64,
    ]
}

/// Table of (pn, dn) per position: 2-way buckets of 32-byte entries
/// [key: u128][pn: u32, dn: u32, work: u32, used: u32].
pub struct PnTable {
    data: Vec<[u128; 2]>,
    mask: usize,
    /// replacement policy (C43D_PN_POLICY): 0 = proven entries always win,
    /// 1 = by work, proven entries get one extra unit
    policy: u32,
}

/// Table key: dead-stone normalised, tempo pooled, symmetry below 24 stones
/// (the same keys as the depth-first solver's table).
#[inline]
pub fn pkey(pos: &Pos) -> u128 {
    crate::ntt::key_sym(pos, KeyMode::Tempo, pos.moves < 24)
}

impl PnTable {
    pub fn new(bytes: usize) -> Self {
        let n = (bytes / 64).next_power_of_two().max(2);
        let data = vec![[0u128; 2]; 2 * n];
        crate::tt::advise_huge_pages(&data[..]);
        PnTable { data, mask: n - 1, policy: std::env::var("C43D_PN_POLICY").ok().and_then(|v| v.parse().ok()).unwrap_or(0) }
    }

    #[inline]
    fn idx(&self, key: u128) -> usize {
        let h = (key as u64) ^ ((key >> 64) as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let h = h ^ (h >> 29);
        2 * (h.wrapping_mul(0xBF58_476D_1CE4_E5B9) >> 17) as usize & (2 * self.mask)
    }

    fn bytes(&self) -> &[u8] {
        // SAFETY: plain integers, no padding
        unsafe { std::slice::from_raw_parts(self.data.as_ptr() as *const u8, self.data.len() * 32) }
    }

    /// Writes the table to `path` (via a temporary file and a rename, so a
    /// crash during the write leaves the previous checkpoint intact).
    pub fn save(&self, path: &str) -> std::io::Result<()> {
        use std::io::Write;
        let tmp = format!("{path}.tmp");
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(self.bytes())?;
        f.sync_all()?;
        std::fs::rename(tmp, path)
    }

    /// Reads a table written by `save`; false if the file is missing or has
    /// a different size.
    pub fn load(&mut self, path: &str) -> bool {
        use std::io::Read;
        let Ok(mut f) = std::fs::File::open(path) else { return false };
        if f.metadata().map(|m| m.len()).unwrap_or(0) != self.data.len() as u64 * 32 {
            return false;
        }
        // SAFETY: plain integers; every bit pattern is valid
        let buf = unsafe { std::slice::from_raw_parts_mut(self.data.as_mut_ptr() as *mut u8, self.data.len() * 32) };
        f.read_exact(buf).is_ok()
    }

    pub fn get(&self, key: u128) -> Option<(u32, u32)> {
        let i = self.idx(key);
        for j in 0..2 {
            let e = &self.data[i + j];
            if e[0] == key && e[1] >> 96 & 1 != 0 {
                return Some((e[1] as u32, (e[1] >> 32) as u32));
            }
        }
        None
    }

    /// Fraction of used slots.
    pub fn occupancy(&self) -> f64 {
        self.data.iter().filter(|e| e[1] >> 96 & 1 != 0).count() as f64 / self.data.len() as f64
    }

    /// SmallTreeGC (Nagai): removes the entries with the least work behind
    /// them (lowest work exponents first) until at most `target` of the slots
    /// are used. Removed entries are only recomputed if they are needed
    /// again; correctness does not depend on the table's contents. Returns
    /// (work threshold, entries removed).
    pub fn gc(&mut self, target: f64) -> (u32, u64) {
        let mut hist = [0u64; 65];
        let mut used = 0u64;
        for e in self.data.iter() {
            if e[1] >> 96 & 1 != 0 {
                used += 1;
                hist[((e[1] >> 64) as u32 & 0xFFFF_FFFF).min(64) as usize] += 1;
            }
        }
        let keep = (target * self.data.len() as f64) as u64;
        // smallest threshold w such that removing all entries with work < w
        // leaves at most `keep` entries
        let (mut w, mut left) = (0usize, used);
        while left > keep && w < 64 {
            left -= hist[w];
            w += 1;
        }
        let mut removed = 0;
        for e in self.data.iter_mut() {
            if e[1] >> 96 & 1 != 0 && (((e[1] >> 64) as u32 & 0xFFFF_FFFF) as usize) < w {
                *e = [0, 0];
                removed += 1;
            }
        }
        (w as u32, removed)
    }

    /// All settled entries (key, attacker wins) with work exponent in `min_work..=max_work`.
    pub fn settled(&self, min_work: u32, max_work: u32) -> Vec<(u128, bool)> {
        self.data
            .iter()
            .filter(|e| e[1] >> 96 & 1 != 0 && (min_work..=max_work).contains(&((e[1] >> 64) as u32)) && ((e[1] as u32) == 0 || ((e[1] >> 32) as u32) == 0))
            .map(|e| (e[0], e[1] as u32 == 0))
            .collect()
    }

    /// Stored work exponent of a position (0 if absent).
    pub fn work(&self, key: u128) -> u32 {
        let i = self.idx(key);
        for j in 0..2 {
            let e = &self.data[i + j];
            if e[0] == key && e[1] >> 96 & 1 != 0 {
                return (e[1] >> 64) as u32 & 0xFFFF_FFFF;
            }
        }
        0
    }

    /// Probe level of a stored position (0 if absent).
    pub fn level(&self, key: u128) -> u32 {
        let i = self.idx(key);
        for j in 0..2 {
            let e = &self.data[i + j];
            if e[0] == key && e[1] >> 96 & 1 != 0 {
                return (e[1] >> 97) as u32 & 0xFF;
            }
        }
        0
    }

    pub fn set_level(&mut self, key: u128, level: u32) {
        let i = self.idx(key);
        for j in 0..2 {
            if self.data[i + j][0] == key && self.data[i + j][1] >> 96 & 1 != 0 {
                self.data[i + j][1] = self.data[i + j][1] & !(0xFFu128 << 97) | ((level.min(255) as u128) << 97);
            }
        }
    }

    pub fn put(&mut self, key: u128, pn: u32, dn: u32, work: u32) {
        let i = self.idx(key);
        let val = |pn: u32, dn: u32, work: u32| (pn as u128) | (dn as u128) << 32 | (work as u128) << 64 | 1u128 << 96;
        // proven / disproven entries count as very valuable
        let bonus = if self.policy == 1 { 1 } else { 1 << 40 };
        let worth = |e: &[u128; 2]| {
            if e[1] >> 96 == 0 {
                return 0u64;
            }
            let (pn, dn, w) = (e[1] as u32, (e[1] >> 32) as u32, (e[1] >> 64) as u32);
            w as u64 + if pn == 0 || dn == 0 { bonus } else { 0 }
        };
        for j in 0..2 {
            if self.data[i + j][0] == key {
                // keep the probe level (bits 97..104)
                let level = self.data[i + j][1] & (0xFFu128 << 97);
                self.data[i + j][1] = val(pn, dn, work) | level;
                return;
            }
        }
        let new = [key, val(pn, dn, work)];
        let j = if worth(&self.data[i]) <= worth(&self.data[i + 1]) { 0 } else { 1 };
        if worth(&new) >= worth(&self.data[i + j]) || self.data[i + j][1] >> 96 == 0 {
            self.data[i + j] = new;
        }
    }
}

pub struct Dfpn<'a, T: Table + ?Sized> {
    pub tt: PnTable,
    pub cfg: Config,
    pub nodes: u64,
    /// 1 + ε threshold trick
    pub eps: f64,
    /// threshold growth at attacker (OR) nodes; negative: `eps`
    pub eps_or: f64,
    /// positions with at least this many stones go to the depth-first solver
    pub dfs_from: u32,
    pub dfs_tt: &'a T,
    pub dfs_nodes: u64,
    /// null-move forcing-sequence stats summed over probes
    pub vcf: [u64; 3],
    /// zugzwang law (idea 26) as initial estimate: the proof (or disproof)
    /// number of a new position is multiplied by this factor when the law
    /// predicts the opposite result (0: off)
    pub zlaw: u32,
    /// depth limit of a probe in stones below its root (0: none); a probe
    /// that ends without a proof is unsolved, as with the node budget
    pub probe_depth: u32,
    /// pattern table (idea 22) for the probes and the static evaluation
    pub ptt: Option<&'a crate::ptt::PatternTT>,
    /// pattern table stats summed over probes (see `Stats::pat`), and hits at df-pn nodes
    pub pat: [u64; 4],
    pub pat_hits: u64,
    /// idea 51: leaves refuted by the win-distance bound
    pub windist_hits: u64,
    pub node_limit: u64,
    /// node budget of the depth-first probe on every new position (0 = off)
    pub probe: u64,
    pub deadline: Option<std::time::Instant>,
    stopped: bool,
    /// initial proof numbers by mobility instead of (1, 1)
    pub mobility: bool,
    /// print the root's numbers every `report` seconds (0 = never)
    pub report: u64,
    last_report: Option<std::time::Instant>,
    root_key: u128,
    /// root children (column, key) for reports
    root_children: Vec<(usize, u128)>,
    /// table keys of the replies to each root move (for the progress report)
    root_grand: Vec<Vec<u128>>,
    /// live search path for the report: (column, pn, dn, thpn, thdn) per depth
    live: [(u8, u32, u32, u32, u32); 12],
    /// filled by `proof_size`: work on unused alternatives at proof OR
    /// nodes, and how often the proof move had rank i in the move ordering
    pub alt_work: u64,
    pub rank_hist: [u64; 16],
    /// filled by `proof_size`: (X stones, O stones, proof move, previous move) at proof OR nodes
    pub proof_moves: Vec<(u64, u64, u8, u8)>,
    /// hints from another proof: masked position -> X's move there; the
    /// mask removes whole columns (where the two positions differ)
    pub hints: std::collections::HashMap<(u64, u64), u8>,
    pub hint_mask: u64,
    /// initial proof numbers of non-hinted moves at hinted OR nodes are
    /// multiplied by this factor
    pub hint_factor: u32,
    pub hint_hits: u64,
    /// fuzzy hints: per stone count, (X stones, O stones, move) of another
    /// proof; the nearest stored position within `hint_dist` differing cells
    /// gives the hint
    pub fuzzy: Vec<Vec<(u64, u64, u8)>>,
    pub hint_dist: u32,
    /// hints for the depth-first probes
    pub dfs_hints: Option<std::sync::Arc<std::collections::HashMap<(u64, u64), u8>>>,
    /// if set, collects the winning attacker moves found by the probes
    pub dfs_record: Option<std::collections::HashMap<(u64, u64), u8>>,
    /// Allis' rules at df-pn nodes
    pub allis: bool,
    /// probe budget at defender-to-move positions, in eighths of `probe`
    pub probe_def8: u64,
    /// idea 44: before each probe, try a restricted probe in which every
    /// second attacker move is fixed by a rule (1 follow-up, 2 greedy; 0 off)
    /// with this budget in eighths of the probe's; only wins are taken
    pub rule_first: u8,
    pub rule_budget8: u64,
    /// idea 44: rule moves only as move ordering in every probe (3 follow-up, 4 greedy)
    pub rule_order: u8,
    pub rule_period: u32,
    pub rule_min: u32,
    pub rule_ladder: bool,
    pub rule_disc: u32,
    pub rule_ddepth: u32,
    pub rule_dfrom: u32,
    pub rule_gap: u32,
    pub rule_killer: bool,
    pub rule_def: bool,
    /// restricted probes tried / proved / their nodes
    pub rule_stats: [u64; 3],
    /// idea 49: attacker children in the probes by class, see Stats::xcls
    pub xcls: [[u64; 3]; 4],
    /// garbage collection at checkpoints: when more than `gc_above` of the
    /// proof-number table is used, shrink to `gc_target` (0 = off)
    pub gc_above: f64,
    pub gc_target: f64,
    /// plain exact keys for the proof-number table (independent verification)
    pub plain: bool,
    /// Deep df-pn depth parameter (0 = off)
    pub deep_d: u32,
    root_moves: u32,
    pub allis_hits: u64,
    /// use the learned policy inside depth-first probes too
    pub probe_policy: bool,
    /// checkpoint file of the proof-number table (resumed from if present)
    pub checkpoint: Option<String>,
    pub checkpoint_secs: u64,
    last_checkpoint: Option<std::time::Instant>,
    /// portfolio exchange: every `checkpoint_secs`, settled entries with work
    /// exponent >= `share_min_work` are written to `share_out`, and the
    /// `share_in` files of the other runs are read into the table
    pub share_out: Option<String>,
    pub share_in: Vec<String>,
    pub share_min_work: u32,
    share_seen: std::collections::HashMap<String, std::time::SystemTime>,
    pub shared_in: u64,
    depth: u32,
    root_numbers: (u32, u32),
    /// depth-first probes run / successful
    pub probes: u64,
    pub probe_hits: u64,
    /// weak proof numbers (Ueda et al. 2008)
    pub weak: bool,
    /// dual probes (idea 35): in "can O win?" searches, a depth-first
    /// "can X win?" probe with this node budget on every new position; an X
    /// win settles the node as "O cannot win" (0 = off)
    pub dual: u64,
    pub dual_tt: Option<&'a T>,
    /// dual probes run / successful, and their nodes
    pub dual_stats: [u64; 3],
    /// progressive probes: number of probe levels (1 = one probe per node)
    pub probe_levels: u32,
    /// probes only at positions with at least this many stones
    pub probe_min: u32,
    /// per stone count: probes, successful probes, probe nodes
    pub hist: Vec<[u64; 3]>,
    /// per stone count, summed over probes: rule checks, pairing and
    /// odd-threat hits
    pub rule_hist: Vec<[u64; 3]>,
    /// probe nodes per stone count
    pub node_hist: Vec<u64>,
    /// learned initial numbers: per side to move, bias then one weight per
    /// `pn_features` entry, a logistic model of P(X wins); scale K
    pub heur: Option<([[f64; 13]; 2], f64)>,
    /// seed for randomized move order (0 = deterministic); the noise is a
    /// hash of (position, move, seed), so revisits see the same order
    pub seed: u64,
    /// with a seed: scores are multiplied by a factor in
    /// [1 − noise_pct/100, 1 + noise_pct/100); 0 keeps the scores and only
    /// breaks ties at random (default 50)
    pub noise_pct: u64,
    /// order among equal scores: 0 = lower cell first (default), 1 = higher
    /// cell first, 2 = lower height first, random column (needs a seed and
    /// noise_pct 0; plain noise_pct 0 breaks all ties at random)
    pub tie_mode: u8,
    /// idea 51: weight df-pn's own move ordering by line distance, like
    /// `Config::dist_order` does for the probes (0 = off)
    pub pn_dist: u32,
    /// idea 51: initial proof number at attacker nodes = 1 + w * (own plies
    /// the nearest line still needs - 1), instead of a flat 1 (0 = off)
    pub pn_init_dist: u32,
    /// optional record of every position settled by a probe or by search:
    /// `x o moves result work` (hex stones, result 1 = attacker wins)
    pub dump: Option<std::io::BufWriter<std::fs::File>>,
}

enum Static {
    Value(bool),
    Moves(Vec<usize>),
}

impl<'a, T: Table + ?Sized> Dfpn<'a, T> {
    pub fn new(cfg: Config, pn_bytes: usize, dfs_tt: &'a T) -> Self {
        Dfpn { tt: PnTable::new(pn_bytes), cfg, nodes: 0, eps: 0.25, eps_or: -1.0, dfs_from: 65, dfs_tt, dfs_nodes: 0, vcf: [0; 3], zlaw: 0, probe_depth: 0, ptt: None, pat: [0; 4], pat_hits: 0, windist_hits: 0, node_limit: 0, probe: 0, deadline: None, stopped: false, mobility: false, report: 0, last_report: None, root_key: 0, root_children: Vec::new(), root_grand: Vec::new(), live: [(0, 0, 0, 0, 0); 12], alt_work: 0, rank_hist: [0; 16], proof_moves: Vec::new(), hints: std::collections::HashMap::new(), hint_mask: 0, hint_factor: 4, hint_hits: 0, allis: false, gc_above: 0.0, gc_target: 0.65, plain: false, deep_d: 0, root_moves: 0, probe_def8: 8, rule_first: 0, rule_budget8: 8, rule_order: 0, rule_period: 2, rule_min: 0, rule_ladder: false, rule_disc: 0, rule_ddepth: 0, rule_dfrom: 0, rule_gap: u32::MAX, rule_killer: false, rule_def: false, rule_stats: [0; 3], xcls: [[0; 3]; 4], allis_hits: 0, probe_policy: false, dfs_hints: None, dfs_record: None, fuzzy: Vec::new(), hint_dist: 0, checkpoint: None, checkpoint_secs: 1800, last_checkpoint: None, share_out: None, share_in: Vec::new(), share_min_work: 14, share_seen: std::collections::HashMap::new(), shared_in: 0, depth: 0, root_numbers: (1, 1), probes: 0, probe_hits: 0, weak: false, dual: 0, dual_tt: None, dual_stats: [0; 3], probe_levels: 1, probe_min: 0, hist: vec![[0; 3]; 65], rule_hist: vec![[0; 3]; 65], node_hist: vec![0; 65], dump: None, heur: None, seed: 0, noise_pct: 50, tie_mode: 0, pn_dist: 0, pn_init_dist: 0 }
    }

    /// Table key of a position: `pkey`, or with `plain` the exact plain key
    /// (no dead-stone erasure, no tempo pooling, no symmetry).
    #[inline]
    fn key(&self, pos: &Pos) -> u128 {
        if self.plain {
            crate::ntt::key_sym(pos, KeyMode::Plain, false)
        } else {
            pkey(pos)
        }
    }

    /// Static evaluation exactly as in `Solver::search`, or the moves to try.
    /// With `rules` false the knowledge rules are skipped (used when the
    /// position is already known to be non-terminal).
    fn evaluate(&mut self, pos: &Pos, rules: bool) -> Static {
        let a = self.cfg.attacker;
        let me = pos.side();
        let opp = me ^ 1;
        if has_line(pos.stones[opp]) {
            return Static::Value(opp == a);
        }
        let playable = pos.playable();
        let thr = pos.threats;
        if thr[me] & playable != 0 {
            return Static::Value(me == a);
        }
        if pos.moves >= 63 {
            return Static::Value(false);
        }
        let opp_open = thr[opp] & playable;
        if opp_open != 0 {
            if opp_open & (opp_open - 1) != 0 || (opp_open << 16) & thr[opp] != 0 {
                return Static::Value(opp == a);
            }
            return Static::Moves(vec![opp_open.trailing_zeros() as usize]);
        }
        let cand = playable & !(thr[opp] >> 16);
        if cand == 0 {
            return Static::Value(opp == a);
        }
        if !has_line(pos.stones[a] | !pos.occ()) {
            return Static::Value(false);
        }
        // idea 51: the attacker has a live line, but no line it can still
        // complete in the free cells that are left
        if self.cfg.windist > 0 {
            let free = 64 - pos.moves;
            if free <= self.cfg.windist && crate::solver::win_distance(pos, a) > free {
                self.windist_hits += 1;
                return Static::Value(false);
            }
        }
        if let Some((r, _)) = self.ptt.and_then(|pt| pt.get(pos.occ(), pos.stones[a], pos.stones[a ^ 1])) {
            self.pat_hits += 1;
            return Static::Value(r);
        }
        if !rules {
            return Static::Moves(self.order(pos, cand, playable));
        }
        if self.cfg.claimeven && claimeven_refutes(pos, a) {
            return Static::Value(false);
        }
        if self.cfg.pairing
            && (if self.cfg.aftereven {
                pairing_ae_refutes(pos, a)
            } else if self.cfg.pairing2 > 0 {
                pairing2_refutes(pos, a, self.cfg.pairing2)
            } else {
                pairing_refutes(pos, a)
            })
        {
            return Static::Value(false);
        }
        if self.cfg.oddthreat
            && (if self.cfg.oddthreat2 { odd_threat2_wins(pos, self.cfg.xae) } else { odd_threat_wins(pos) }
                || (self.cfg.twothreats && two_odd_threats_wins(pos)))
        {
            return Static::Value(a == 0);
        }
        // Allis' rule set (idea 9): too slow for every depth-first node, but
        // cheap relative to a probe at the few df-pn nodes
        if self.allis {
            let me = pos.side();
            if a == 0 && me == 0 && crate::allis::defender_holds(pos) {
                self.allis_hits += 1;
                return Static::Value(false);
            }
            if me == 1 && crate::allis::odd_threat_holds(pos) {
                self.allis_hits += 1;
                return Static::Value(a == 0);
            }
        }
        Static::Moves(self.order(pos, cand, playable))
    }

    fn order(&self, pos: &Pos, cand: u64, playable: u64) -> Vec<usize> {
        let hts = if self.pn_dist > 0 || self.cfg.def_block > 0 { crate::solver::heights(pos.occ()) } else { [0; 16] };
        let mut moves: Vec<(u32, u64, usize)> = Vec::new();
        let mut c = cand;
        while c != 0 {
            let cell = c.trailing_zeros() as usize;
            c &= c - 1;
            let mut sc = if self.cfg.policy && pos.side() == self.cfg.attacker {
                crate::solver::policy_key(pos, cell, playable)
            } else if self.pn_dist > 0 {
                crate::solver::move_score_dist(pos, cell, playable, &hts, self.pn_dist)
            } else {
                move_score(pos, cell, playable)
            };
            let mut tie = if self.tie_mode == 1 { 63 - cell as u64 } else { cell as u64 };
            if self.seed != 0 {
                let mut h = pos.stones[0].wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ pos.stones[1].wrapping_mul(0xC2B2_AE3D_27D4_EB4F) ^ (cell as u64) << 56 ^ self.seed;
                h ^= h >> 31;
                h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
                h ^= h >> 29;
                // score × uniform factor in [1 − p, 1 + p), p = noise_pct/100
                // (p = 0.5 gives exactly the old [0.5, 1.5))
                let p = self.noise_pct.min(100);
                sc = (sc as u64 * (1024 * (100 - p) + 2 * p * (h & 1023)) / 102400) as u32;
                if p == 0 {
                    tie = if self.tie_mode == 2 { (cell as u64 / 16) << 48 | h >> 16 } else { h >> 10 };
                }
            }
            if self.cfg.def_block > 0 && pos.side() != self.cfg.attacker {
                sc += crate::solver::cell_value(pos, cell, playable, &hts, self.pn_dist, self.cfg.attacker) * self.cfg.def_block / 16;
            }
            moves.push((sc, tie, cell));
        }
        moves.sort_by(|x, y| y.0.cmp(&x.0).then(x.1.cmp(&y.1)));
        if self.cfg.defender_limit > 0 && pos.side() != self.cfg.attacker {
            moves.truncate(self.cfg.defender_limit as usize);
        }
        moves.into_iter().map(|m| m.2).collect()
    }

    /// Initial numbers from the learned model: pn = 1 + K·(−ln p),
    /// dn = 1 + K·(−ln(1 − p)), p = P(attacker wins).
    fn initial_heur(&self, pos: &Pos, w: &[[f64; 13]; 2], k: f64) -> (u32, u32) {
        let f = pn_features(pos);
        let w = &w[pos.side()];
        let z = w[0] + f.iter().zip(&w[1..]).map(|(a, b)| a * b).sum::<f64>();
        let mut p = 1.0 / (1.0 + (-z).exp());
        if self.cfg.attacker == 1 {
            p = 1.0 - p;
        }
        let p = p.clamp(1e-4, 1.0 - 1e-4);
        (1 + (k * -p.ln()) as u32, 1 + (k * -(1.0 - p).ln()) as u32)
    }

    /// Deep df-pn (Ishitobi et al. 2015): new leaves with fewer than
    /// `deep_d` plies below the root get both numbers multiplied by
    /// `deep_d - depth`, so
    /// shallow alternatives look expensive and the search goes deeper.
    fn deep(&self, pos: &Pos, (p, d): (u32, u32)) -> (u32, u32) {
        let depth = pos.moves - self.root_moves;
        if self.deep_d == 0 || depth >= self.deep_d {
            return (p, d);
        }
        let f = self.deep_d - depth;
        (p.saturating_mul(f), d.saturating_mul(f))
    }

    /// Initial estimate by mobility: the side to move at a new position has
    /// `n` candidate moves; an attacker node needs one of them (pn 1, dn n),
    /// a defender node all of them (pn n, dn 1).
    fn initial(&self, pos: &Pos) -> (u32, u32) {
        let me = pos.side();
        let opp = me ^ 1;
        let playable = pos.playable();
        let forced = pos.threats[opp] & playable;
        let n = if forced != 0 { 1 } else { (playable & !(pos.threats[opp] >> 16)).count_ones().max(1) };
        if me == self.cfg.attacker {
            // a node whose nearest line is still several of the attacker's own
            // moves away is harder to prove than one with a line next door
            let p = if self.pn_init_dist > 0 {
                let d = crate::solver::win_distance(pos, self.cfg.attacker);
                1 + self.pn_init_dist * (d.min(17).div_ceil(2) - 1)
            } else {
                1
            };
            (p, n)
        } else {
            (n, 1)
        }
    }

    /// Size of the proof stored in the table below a proven `pos`:
    /// (df-pn nodes in the proof, leaves, estimated probe nodes of the
    /// leaves from the stored work exponents). Positions are counted once.
    pub fn proof_size(&mut self, pos: &Pos) -> (u64, u64, u64) {
        let mut seen = std::collections::HashSet::new();
        let mut acc = (0, 0, 0);
        self.proof_walk(pos, 255, &mut seen, &mut acc);
        acc
    }

    fn proof_walk(&mut self, pos: &Pos, last: u8, seen: &mut std::collections::HashSet<u128>, acc: &mut (u64, u64, u64)) {
        let key = self.key(pos);
        if !seen.insert(key) {
            return;
        }
        acc.0 += 1;
        let moves = match self.evaluate(pos, true) {
            Static::Value(_) => {
                acc.1 += 1;
                acc.2 += 1;
                return;
            }
            Static::Moves(m) => m,
        };
        let or = pos.side() == self.cfg.attacker;
        let children: Vec<Pos> = moves.iter().map(|&c| pos.play(c)).collect();
        let proven: Vec<bool> = children.iter().map(|c| self.tt.get(self.key(c)).is_some_and(|v| v.0 == 0)).collect();
        let expanded = if or { proven.iter().any(|&p| p) } else { proven.iter().all(|&p| p) };
        if !expanded {
            // settled by a probe: a leaf
            acc.1 += 1;
            acc.2 += 1u64 << self.tt.work(key).min(40);
            return;
        }
        if or {
            let i = proven.iter().position(|&p| p).unwrap();
            // work spent on the alternatives at this proof OR node, and the
            // rank of the proof move in the move ordering
            for (j, c) in children.iter().enumerate() {
                if j != i {
                    let w = self.tt.work(self.key(c));
                    if w > 0 {
                        self.alt_work += 1u64 << w.min(40);
                    }
                }
            }
            self.rank_hist[i.min(15)] += 1;
            self.proof_moves.push((pos.stones[0], pos.stones[1], moves[i] as u8, last));
            self.proof_walk(&children[i], moves[i] as u8, seen, acc);
        } else {
            for (c, &m) in children.iter().zip(&moves) {
                self.proof_walk(c, m as u8, seen, acc);
            }
        }
    }

    /// Idea 48: the work on X's alternatives at proof OR nodes, split by the
    /// alternative's own table status: [proven, disproven, open]. The open
    /// ones are returned with their move strings for a later check.
    pub fn alt_classify(&mut self, pos: &Pos, path: &str) -> ([u64; 3], Vec<(String, u64)>) {
        let mut seen = std::collections::HashSet::new();
        let mut cls = [0u64; 3];
        let mut open = Vec::new();
        self.alt_walk(pos, &mut path.to_string(), &mut seen, &mut cls, &mut open);
        (cls, open)
    }

    fn alt_walk(&mut self, pos: &Pos, path: &mut String, seen: &mut std::collections::HashSet<u128>, cls: &mut [u64; 3], open: &mut Vec<(String, u64)>) {
        let key = self.key(pos);
        if !seen.insert(key) {
            return;
        }
        let moves = match self.evaluate(pos, true) {
            Static::Value(_) => return,
            Static::Moves(m) => m,
        };
        let or = pos.side() == self.cfg.attacker;
        let children: Vec<Pos> = moves.iter().map(|&c| pos.play(c)).collect();
        let proven: Vec<bool> = children.iter().map(|c| self.tt.get(self.key(c)).is_some_and(|v| v.0 == 0)).collect();
        let expanded = if or { proven.iter().any(|&p| p) } else { proven.iter().all(|&p| p) };
        if !expanded {
            return;
        }
        let col = |c: usize| std::char::from_digit((c % 16) as u32, 16).unwrap();
        if or {
            let i = proven.iter().position(|&p| p).unwrap();
            for (j, c) in children.iter().enumerate() {
                if j == i {
                    continue;
                }
                let ck = self.key(c);
                let w = self.tt.work(ck);
                if w == 0 {
                    continue;
                }
                let wk = 1u64 << w.min(40);
                match self.tt.get(ck) {
                    Some((0, _)) => cls[0] += wk,
                    Some((_, 0)) => cls[1] += wk,
                    _ => {
                        cls[2] += wk;
                        open.push((format!("{path}{}", col(moves[j])), wk));
                    }
                }
            }
            path.push(col(moves[i]));
            self.alt_walk(&children[i], path, seen, cls, open);
            path.pop();
        } else {
            for (c, &m) in children.iter().zip(&moves) {
                path.push(col(m));
                self.alt_walk(c, path, seen, cls, open);
                path.pop();
            }
        }
    }

    /// Writes this run's settled entries and reads the other runs' ones.
    pub fn exchange(&mut self) {
        if let Some(path) = &self.share_out {
            let mut out = Vec::new();
            for (k, r) in self.tt.settled(self.share_min_work, 64) {
                out.extend_from_slice(&k.to_le_bytes());
                out.push(r as u8);
            }
            let tmp = format!("{path}.tmp");
            if std::fs::write(&tmp, out).is_ok() {
                let _ = std::fs::rename(tmp, path);
            }
        }
        for path in self.share_in.clone() {
            let Ok(m) = std::fs::metadata(&path).and_then(|m| m.modified()) else { continue };
            if self.share_seen.get(&path) == Some(&m) {
                continue;
            }
            self.share_seen.insert(path.clone(), m);
            let Ok(data) = std::fs::read(&path) else { continue };
            for rec in data.chunks_exact(17) {
                let k = u128::from_le_bytes(rec[..16].try_into().unwrap());
                if self.tt.get(k).is_some_and(|(p, d)| p == 0 || d == 0) {
                    continue;
                }
                let (pn, dn) = if rec[16] == 1 { (0, INF) } else { (INF, 0) };
                self.tt.put(k, pn, dn, self.share_min_work);
                self.shared_in += 1;
            }
        }
    }

    /// Level-by-level shape of the proof stored in the table below a proven
    /// `pos`: per stone count, (distinct positions by table key, distinct
    /// exact positions, number of move sequences from the root reaching
    /// them). The ratio sequences / positions measures how much the proof's
    /// O choices converge (transpositions, symmetry, dead-stone merging).
    pub fn proof_levels(&mut self, pos: &Pos) -> Vec<(u32, u64, u64, f64)> {
        use std::collections::{HashMap, HashSet};
        let mut out = Vec::new();
        let mut level: HashMap<u128, (Pos, f64)> = HashMap::new();
        level.insert(self.key(pos), (*pos, 1.0));
        while !level.is_empty() {
            let moves_here = level.values().next().unwrap().0.moves;
            let exact: HashSet<(u64, u64)> = level.values().map(|(p, _)| (p.stones[0], p.stones[1])).collect();
            let paths: f64 = level.values().map(|v| v.1).sum();
            out.push((moves_here, level.len() as u64, exact.len() as u64, paths));
            let mut next: HashMap<u128, (Pos, f64)> = HashMap::new();
            for (_, (p, w)) in level {
                let moves = match self.evaluate(&p, true) {
                    Static::Value(_) => continue,
                    Static::Moves(m) => m,
                };
                let children: Vec<Pos> = moves.iter().map(|&c| p.play(c)).collect();
                let proven: Vec<bool> = children.iter().map(|c| self.tt.get(self.key(c)).is_some_and(|v| v.0 == 0)).collect();
                let or = p.side() == self.cfg.attacker;
                let expanded = if or { proven.iter().any(|&b| b) } else { proven.iter().all(|&b| b) };
                if !expanded {
                    continue; // settled by a probe
                }
                let chosen: Vec<&Pos> = if or { vec![&children[proven.iter().position(|&b| b).unwrap()]] } else { children.iter().collect() };
                for c in chosen {
                    next.entry(self.key(c)).or_insert((*c, 0.0)).1 += w;
                }
            }
            level = next;
        }
        out
    }

    fn save_checkpoint(&mut self) {
        self.exchange();
        if self.gc_above > 0.0 {
            let occ = self.tt.occupancy();
            if occ > self.gc_above {
                let t = std::time::Instant::now();
                let (w, n) = self.tt.gc(self.gc_target);
                eprintln!("  [dfpn] gc: occupancy {:.1} %, removed {n} entries with work < 2^{w} ({:.1}s)", occ * 100.0, t.elapsed().as_secs_f64());
            }
        }
        if let Some(path) = &self.checkpoint {
            let t = std::time::Instant::now();
            match self.tt.save(path) {
                Ok(()) => {
                    let _ = std::fs::write(format!("{path}.stats"), format!("{} {} {} {}\n", self.nodes, self.dfs_nodes, self.probes, self.probe_hits));
                    eprintln!("  [dfpn] checkpoint written ({:.1}s)", t.elapsed().as_secs_f64());
                }
                Err(e) => eprintln!("  [dfpn] checkpoint failed: {e}"),
            }
        }
        self.last_checkpoint = Some(std::time::Instant::now());
    }

    fn record(&mut self, pos: &Pos, r: bool, work: u64) {
        if let Some(f) = self.dump.as_mut() {
            use std::io::Write;
            let _ = writeln!(f, "{:016x} {:016x} {} {} {}", pos.stones[0], pos.stones[1], pos.moves, r as u8, work);
        }
    }

    /// Proves or disproves `pos` (attacker `cfg.attacker`). None if the node
    /// limit was reached.
    pub fn solve(&mut self, pos: &Pos) -> Option<bool> {
        self.root_key = self.key(pos);
        self.root_moves = pos.moves;
        if self.share_out.is_some() || !self.share_in.is_empty() {
            self.last_checkpoint = Some(std::time::Instant::now());
        }
        if let Some(path) = self.checkpoint.clone() {
            if self.tt.load(&path) {
                if let Ok(st) = std::fs::read_to_string(format!("{path}.stats")) {
                    let v: Vec<u64> = st.split_whitespace().filter_map(|t| t.parse().ok()).collect();
                    if v.len() == 4 {
                        (self.nodes, self.dfs_nodes, self.probes, self.probe_hits) = (v[0], v[1], v[2], v[3]);
                    }
                }
                eprintln!("  [dfpn] resumed from {path}: {} calls, {} probe nodes so far", self.nodes, self.dfs_nodes);
            }
            self.last_checkpoint = Some(std::time::Instant::now());
        }
        let pl = pos.playable();
        self.root_children = (0..64).filter(|&c| pl >> c & 1 != 0).map(|c| (c % 16, self.key(&pos.play(c)))).collect();
        self.root_grand = (0..64)
            .filter(|&c| pl >> c & 1 != 0)
            .map(|c| {
                let q = pos.play(c);
                let ql = q.playable();
                (0..64).filter(|&d| ql >> d & 1 != 0).map(|d| self.key(&q.play(d))).collect()
            })
            .collect();
        self.last_report = Some(std::time::Instant::now());
        if !self.share_in.is_empty() {
            self.exchange();
        }
        let (pn, dn) = self.mid(pos, INF - 1, INF - 1);
        if self.share_out.is_some() {
            self.exchange();
        }
        if pn == 0 {
            Some(true)
        } else if dn == 0 {
            Some(false)
        } else {
            None
        }
    }

    fn mid(&mut self, pos: &Pos, thpn: u32, thdn: u32) -> (u32, u32) {
        self.nodes += 1;
        let key = self.key(pos);
        let start = self.nodes + self.dfs_nodes;
        let known = self.tt.get(key);
        if let Some((pn, dn)) = known {
            if pn == 0 || dn == 0 {
                return (pn, dn);
            }
        }
        let moves = match self.evaluate(pos, known.is_none()) {
            Static::Value(r) => {
                let v = if r { (0, INF) } else { (INF, 0) };
                self.tt.put(key, v.0, v.1, 1);
                return v;
            }
            Static::Moves(m) => m,
        };
        // a new position: a small depth-first probe first. With progressive
        // probes, a position that is visited again gets a probe 8x larger
        // (up to `probe_levels` probes in total).
        let level = if known.is_some() { self.tt.level(key) } else { 0 };
        let mut probed = false;
        if self.probe > 0 && pos.moves < self.dfs_from && pos.moves >= self.probe_min && (known.is_none() || level < self.probe_levels) {
            probed = true;
            let mut cfg = self.cfg;
            cfg.policy = self.probe_policy;
            cfg.node_limit = self.probe << (3 * level.min(10));
            // budget factor (in eighths) for positions with the defender to move
            if pos.side() != self.cfg.attacker && self.probe_def8 != 8 {
                cfg.node_limit = (cfg.node_limit * self.probe_def8 / 8).max(16);
            }
            if self.probe_depth > 0 {
                cfg.depth_limit = pos.moves + self.probe_depth;
            }
            if self.rule_order > 0 {
                cfg.rule_half = self.rule_order;
                cfg.rule_root = pos.moves;
                cfg.rule_period = self.rule_period;
                cfg.rule_min = self.rule_min;
            }
            let mut s = Solver::new(self.dfs_tt, cfg);
            s.ptt = self.ptt;
            s.deadline = self.deadline;
            s.hints = self.dfs_hints.clone();
            if self.dfs_record.is_some() {
                s.record = Some(std::collections::HashMap::new());
            }
            let mut rule_n = 0;
            let mut r = None;
            // --rule-ladder: restricted attempts with the best 1, then 2 moves
            // with --rule-first 8: iterative LDS, D = 0, 1, …, rule_disc,
            // each rung with an equal share of the attempt budget
            let lds_ladder = self.rule_ladder && self.rule_first == 8;
            let rungs: Vec<(u8, u32)> = if lds_ladder {
                (0..=self.rule_disc).map(|d| (8, d)).collect()
            } else if self.rule_ladder {
                vec![(5, 0), (6, 0)]
            } else if self.rule_first > 0 {
                vec![(self.rule_first, self.rule_disc)]
            } else {
                Vec::new()
            };
            let share = if lds_ladder { rungs.len() as u64 } else { 1 };
            for &(mode, disc) in &rungs {
                if r.is_some() {
                    break;
                }
                let mut rc = cfg;
                rc.rule_half = mode;
                rc.rule_root = pos.moves;
                rc.rule_period = self.rule_period;
                rc.rule_min = self.rule_min;
                rc.rule_disc = disc;
                rc.rule_ddepth = self.rule_ddepth;
                rc.rule_dfrom = self.rule_dfrom;
                rc.rule_gap = self.rule_gap;
                rc.killer |= self.rule_killer;
                rc.rule_def = self.rule_def;
                rc.node_limit = (cfg.node_limit * self.rule_budget8 / 8 / share).max(16);
                let mut rs = Solver::new(self.dfs_tt, rc);
                rs.deadline = self.deadline;
                let rr = rs.solve(pos);
                rule_n += rs.stats.nodes;
                self.rule_stats[0] += 1;
                self.rule_stats[2] += rs.stats.nodes;
                self.dfs_nodes += rs.stats.nodes;
                self.windist_hits += rs.stats.windist_hits;
                if rr == Some(!self.rule_def) {
                    self.rule_stats[1] += 1;
                    r = rr;
                }
            }
            let r = if r.is_some() { r } else { s.solve(pos) };
            if let (Some(all), Some(rec)) = (self.dfs_record.as_mut(), s.record.take()) {
                if r == Some(true) {
                    all.extend(rec);
                }
            }
            self.dfs_nodes += s.stats.nodes;
            self.windist_hits += s.stats.windist_hits;
            self.probes += 1;
            for j in 0..3 {
                self.vcf[j] += s.stats.vcf[j];
            }
            for j in 0..4 {
                self.pat[j] += s.stats.pat[j];
            }
            for c in 0..4 {
                for j in 0..3 {
                    self.xcls[c][j] += s.stats.xcls[c][j];
                }
            }
            for (m, r) in s.stats.rule_by_moves.iter().enumerate() {
                for j in 0..3 {
                    self.rule_hist[m][j] += r[j];
                }
                self.node_hist[m] += s.stats.by_moves[m];
            }
            let h = &mut self.hist[pos.moves as usize];
            h[0] += 1;
            h[2] += s.stats.nodes;
            if let Some(r) = r {
                h[1] += 1;
                self.probe_hits += 1;
                let v = if r { (0, INF) } else { (INF, 0) };
                let w = 64 - (s.stats.nodes + rule_n).leading_zeros();
                self.tt.put(key, v.0, v.1, w);
                self.record(pos, r, s.stats.nodes + rule_n);
                return v;
            }
        }
        if self.dual > 0 && self.cfg.attacker == 1 && known.is_none() && pos.moves < self.dfs_from {
            if let Some(dtt) = self.dual_tt {
                let mut cfg = self.cfg;
                cfg.attacker = 0;
                cfg.node_limit = self.dual;
                let mut s = Solver::new(dtt, cfg);
                s.deadline = self.deadline;
                let r = s.solve(pos);
                self.dual_stats[0] += 1;
                self.dual_stats[2] += s.stats.nodes;
                self.dfs_nodes += s.stats.nodes;
                self.windist_hits += s.stats.windist_hits;
                if r == Some(true) {
                    // X wins, so O cannot win
                    self.dual_stats[1] += 1;
                    let w = 64 - s.stats.nodes.leading_zeros();
                    self.tt.put(key, INF, 0, w);
                    return (INF, 0);
                }
            }
        }
        if pos.moves >= self.dfs_from {
            let mut s = Solver::new(self.dfs_tt, self.cfg);
            s.ptt = self.ptt;
            s.deadline = self.deadline;
            let Some(r) = s.solve(pos) else {
                self.stopped = true;
                return (1, 1);
            };
            self.dfs_nodes += s.stats.nodes;
            self.windist_hits += s.stats.windist_hits;
            let v = if r { (0, INF) } else { (INF, 0) };
            let w = 64 - s.stats.nodes.leading_zeros();
            self.tt.put(key, v.0, v.1, w);
            return v;
        }
        let or = pos.side() == self.cfg.attacker;
        let mut moves = moves;
        let mut hinted = false;
        if or && !self.hints.is_empty() {
            let m = !self.hint_mask;
            let mut hint = self.hints.get(&(pos.stones[0] & m, pos.stones[1] & m)).copied();
            if hint.is_none() && self.hint_dist > 0 {
                let mut best = (self.hint_dist + 1, 0u8);
                for &(x, o, c) in self.fuzzy.get(pos.moves as usize).map(|v| &v[..]).unwrap_or(&[]) {
                    let dd = (x ^ pos.stones[0]).count_ones() + (o ^ pos.stones[1]).count_ones();
                    if dd < best.0 && moves.contains(&(c as usize)) {
                        best = (dd, c);
                    }
                }
                if best.0 <= self.hint_dist {
                    hint = Some(best.1);
                }
            }
            if let Some(h) = hint {
                if let Some(i) = moves.iter().position(|&c| c == h as usize) {
                    moves[..=i].rotate_right(1);
                    hinted = true;
                    self.hint_hits += 1;
                }
            }
        }
        let children: Vec<Pos> = moves.iter().map(|&c| pos.play(c)).collect();
        let keys: Vec<u128> = children.iter().map(|c| self.key(c)).collect();
        // children's numbers: from the table when present, else the last
        // value returned by the recursive call (the table may refuse to keep
        // an entry; re-reading the default would make the search livelock)
        let mut cn: Vec<(u32, u32)> = keys
            .iter()
            .zip(&children)
            .map(|(&k, c)| {
                self.tt.get(k).unwrap_or_else(|| {
                    let (p, d) = match &self.heur {
                        Some((w, kk)) if self.mobility => {
                            // both: mobility numbers scaled by the learned estimate
                            let (hp, hd) = self.initial_heur(c, w, *kk);
                            let (mp, md) = self.initial(c);
                            (mp * hp, md * hd)
                        }
                        Some((w, kk)) => self.initial_heur(c, w, *kk),
                        None if self.mobility => self.deep(c, self.initial(c)),
                        None => self.deep(c, (1, 1)),
                    };
                    match (self.zlaw, crate::zlaw::predict_x_wins(c)) {
                        (f, Some(xw)) if f > 0 => {
                            if xw == (self.cfg.attacker == 0) {
                                (p, d.saturating_mul(f))
                            } else {
                                (p.saturating_mul(f), d)
                            }
                        }
                        _ => (p, d),
                    }
                })
            })
            .collect();
        if hinted {
            for (i, &k) in keys.iter().enumerate().skip(1) {
                if self.tt.get(k).is_none() {
                    cn[i].0 = cn[i].0.saturating_mul(self.hint_factor).min(INF - 1);
                }
            }
        }
        loop {
            for (i, &k) in keys.iter().enumerate() {
                if let Some(v) = self.tt.get(k) {
                    cn[i] = v;
                }
            }
            let (mut best, mut b_pn, mut b_dn, mut second) = (0usize, INF, INF, INF);
            let (mut sum, mut minv) = (0u64, INF);
            let (mut maxo, mut open) = (0u32, 0u64);
            for (i, &(cpn, cdn)) in cn.iter().enumerate() {
                let (sel, other) = if or { (cpn, cdn) } else { (cdn, cpn) };
                sum += other as u64;
                if other > 0 {
                    maxo = maxo.max(other);
                    open += 1;
                }
                if sel < minv {
                    second = minv;
                    minv = sel;
                    best = i;
                    b_pn = cpn;
                    b_dn = cdn;
                } else if sel < second {
                    second = sel;
                }
            }
            // weak proof numbers: max + (open - 1) instead of the sum
            let sum = if self.weak && maxo < INF && open > 0 { (maxo as u64 + open - 1).min(sum) } else { sum };
            let sum = sum.min(INF as u64) as u32;
            let (pn, dn) = if or { (minv, sum) } else { (sum, minv) };
            if self.depth == 0 {
                self.root_numbers = (pn, dn);
            }
            if (self.depth as usize) < self.live.len() {
                self.live[self.depth as usize] = ((moves[best] % 16) as u8, pn, dn, thpn, thdn);
            }
            if !self.stopped && self.nodes & 1023 == 0 && self.deadline.is_some_and(|d| std::time::Instant::now() > d) {
                self.stopped = true;
            }
            if self.report > 0 && self.nodes & 4095 == 0 {
                if let Some(t) = self.last_report {
                    if t.elapsed().as_secs() >= self.report {
                        let (rp, rd) = self.root_numbers;
                        eprintln!("  [dfpn] root pn {rp} dn {rd}, {} calls, {} probe nodes, probes solved {}/{}", self.nodes, self.dfs_nodes, self.probe_hits, self.probes);
                        let ch: Vec<String> = self
                            .root_children
                            .iter()
                            .filter_map(|&(c, k)| self.tt.get(k).map(|(p, d)| format!("{c:x}:{}/{}", if p >= INF { "inf".into() } else { p.to_string() }, if d >= INF { "inf".into() } else { d.to_string() })))
                            .collect();
                        eprintln!("         children pn/dn {}", ch.join(" "));
                        // replies to each root move that are settled in the table:
                        // c:won/lost/total from the attacker's view (a root move is
                        // won when all replies are won, refuted as soon as one is lost)
                        let gr: Vec<String> = self
                            .root_children
                            .iter()
                            .zip(&self.root_grand)
                            .map(|(&(c, _), g)| {
                                let (mut w, mut l) = (0, 0);
                                for &k in g {
                                    match self.tt.get(k) {
                                        Some((0, _)) => w += 1,
                                        Some((_, 0)) => l += 1,
                                        _ => {}
                                    }
                                }
                                format!("{c:x}:{w}/{l}/{}", g.len())
                            })
                            .collect();
                        eprintln!("         replies won/lost/all {}", gr.join(" "));
                        // current path: column, then the numbers each node had when it
                        // last chose a child (deeper levels change more often)
                        let n = (self.depth as usize).min(self.live.len());
                        let path: Vec<String> = self.live[..n]
                            .iter()
                            .map(|&(c, p, d, tp, td)| {
                                let f = |v: u32| if v >= INF { "inf".to_string() } else { v.to_string() };
                                format!("{c:x}[{}/{} th {}/{}]", f(p), f(d), f(tp), f(td))
                            })
                            .collect();
                        eprintln!("         path {}", path.join(" "));
                        self.last_report = Some(std::time::Instant::now());
                    }
                }
            }
            if self.nodes & 4095 == 0 && self.last_checkpoint.is_some_and(|t| t.elapsed().as_secs() >= self.checkpoint_secs) {
                self.save_checkpoint();
            }
            let limit_hit = self.stopped || (self.node_limit != 0 && self.nodes + self.dfs_nodes > self.node_limit);
            if pn >= thpn || dn >= thdn || pn == 0 || dn == 0 || limit_hit {
                if pn == 0 || dn == 0 {
                    self.record(pos, pn == 0, self.nodes + self.dfs_nodes - start);
                }
                let w = 64 - (self.nodes + self.dfs_nodes - start).leading_zeros();
                self.tt.put(key, pn, dn, w);
                if probed {
                    self.tt.set_level(key, level + 1);
                }
                return (pn, dn);
            }
            let eps = if or && self.eps_or >= 0.0 { self.eps_or } else { self.eps };
            let grow = |v: u32| -> u32 {
                if v >= INF {
                    INF
                } else {
                    ((v as f64 * (1.0 + eps)).ceil() as u64 + 1).min(INF as u64) as u32
                }
            };
            let (cth_pn, cth_dn) = if or {
                (thpn.min(grow(second)), (thdn as u64 - dn as u64 + b_dn as u64).min(INF as u64 - 1) as u32)
            } else {
                ((thpn as u64 - pn as u64 + b_pn as u64).min(INF as u64 - 1) as u32, thdn.min(grow(second)))
            };
            let child = children[best];
            self.depth += 1;
            cn[best] = self.mid(&child, cth_pn, cth_dn);
            self.depth -= 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gc_keeps_large_work_entries() {
        let mut t = PnTable::new(1 << 16);
        let n = t.data.len() as u128;
        for k in 0..n {
            t.put(k * 0x9E37_79B9_7F4A_7C15 + 1, 3, 4, (k % 20) as u32);
        }
        let before = t.occupancy();
        let (w, removed) = t.gc(0.3);
        assert!(removed > 0 && t.occupancy() <= 0.3 + 1e-9 && t.occupancy() < before, "{before} {w} {removed}");
        // every remaining entry has work >= w
        assert!(t.data.iter().filter(|e| e[1] >> 96 & 1 != 0).all(|e| ((e[1] >> 64) as u32) >= w));
    }

    #[test]
    fn dfpn_matches_solver() {
        let mut rng = crate::rng::Rng::new(21);
        for i in 0..300 {
            let p = crate::positions::random_position(&mut rng, 38 + (i % 16));
            for attacker in 0..2 {
                let cfg = Config { attacker, pairing: true, oddthreat: true, oddthreat2: true, xae: true, aftereven: true, twothreats: true, ..Default::default() };
                let tt = NormTT::new(1 << 24, KeyMode::Tempo);
                let e = Solver::new(&tt, cfg).solve(&p).unwrap();
                for mode in 0..6 {
                    let dtt = NormTT::new(1 << 24, KeyMode::Tempo);
                    // a small table forces replacements (the livelock case)
                    let mut d = Dfpn::new(cfg, 1 << 16, &dtt);
                    match mode {
                        1 => d.dfs_from = 48,
                        2 => d.probe = 64,
                        3 => {
                            d.weak = true;
                            d.mobility = true;
                            d.probe = 8;
                            d.probe_levels = 3;
                            d.eps = 2.0;
                        }
                        4 => {
                            // randomized order, learned initial numbers
                            let mut w = [[0.0; 13]; 2];
                            w[0][3] = 1.0;
                            w[1][5] = -1.0;
                            d.heur = Some((w, 1.0));
                            d.mobility = true;
                            d.seed = 7 + i as u64;
                            d.probe = 16;
                        }
                        5 => {
                            // plain exact keys (independent verification)
                            d.plain = true;
                            d.probe = 64;
                        }
                        _ => {}
                    }
                    let r = d.solve(&p).unwrap();
                    assert_eq!(r, e, "mode {mode} attacker {attacker}\n{}", p.to_string_board());
                }
            }
        }
    }
}
