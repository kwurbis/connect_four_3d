//! Job-level proof-number search driver.
//!
//! The top of the game tree is kept explicitly as a DAG (merged by canonical
//! key). Leaves are "jobs": they are attacked by the (parallel) boolean
//! solver with a node budget that doubles every time the leaf is selected;
//! once the budget exceeds `expand_after`, the leaf is expanded instead.
//! Proof and disproof numbers (with the leaf effort folded in) choose the
//! most-proving leaf. The transposition table is shared by all jobs, so work
//! of aborted jobs is not lost. Solved nodes are appended to a log file which
//! is re-read on start-up (resumable).

use crate::board::Pos;
use crate::solver::{solve_parallel, Config, Table};
use std::collections::HashMap;
use std::io::Write;
use std::time::Instant;

const INF: u64 = u64::MAX / 4;
/// proof/disproof number of a leaf with a running job: avoided by selection
const BUSY: u64 = INF / 64;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    Unknown,
    Proven,
    Disproven,
}

pub struct Node {
    pub pos: Pos,
    pub moves: String,
    pub children: Vec<usize>,
    pub parents: Vec<usize>,
    pub expanded: bool,
    pub state: State,
    pub pn: u64,
    pub dn: u64,
    /// node budget of the last solver attempt on this leaf
    pub budget: u64,
    pub effort: u64,
    /// Attacker nodes (guided mode): further candidate moves, best first,
    /// instantiated only when the existing children look hopeless.
    pub pending: Vec<(Pos, String)>,
    /// a solver job is currently running on this leaf
    pub busy: bool,
}

pub struct Driver<'a, T: Table + ?Sized> {
    pub tt: &'a T,
    pub cfg: Config,
    pub threads: usize,
    pub busy_depth: u32,
    pub nodes: Vec<Node>,
    pub index: HashMap<u128, usize>,
    pub first_budget: u64,
    pub expand_after: u64,
    pub log: Option<std::fs::File>,
    pub known: HashMap<u128, bool>,
    pub total_effort: u64,
    /// Guided mode: attacker nodes start with one child (best by the move
    /// heuristic) and widen only when it looks hopeless.
    pub guided: bool,
    /// Widen an attacker node when its best proof number exceeds this times
    /// the number of children it already has.
    pub widen_factor: u64,
    /// Nodes with fewer stones are expanded at once (no solver attempt).
    pub expand_moves: u32,
    /// Guided mode only at nodes with at least this many stones (shallower
    /// attacker nodes instantiate all candidates at once).
    pub guided_from: u32,
    /// Leaf jobs by df-pn with depth-first probes of this size (0: plain
    /// depth-first jobs), each with its own proof-number table of `pn_bytes`.
    pub dfpn_probe: u64,
    pub pn_bytes: usize,
    /// df-pn leaf jobs: initial proof numbers by mobility
    pub mobility: bool,
    /// df-pn leaf jobs: 1+ε threshold trick
    pub dfpn_eps: f64,
}

impl<'a, T: Table + ?Sized> Driver<'a, T> {
    pub fn new(tt: &'a T, cfg: Config, root: Pos, root_moves: &str) -> Self {
        let mut d = Driver {
            tt,
            cfg,
            threads: 1,
            busy_depth: 12,
            nodes: Vec::new(),
            index: HashMap::new(),
            first_budget: 1 << 20,
            expand_after: 1 << 30,
            log: None,
            known: HashMap::new(),
            total_effort: 0,
            guided: false,
            widen_factor: 64,
            expand_moves: 0,
            guided_from: 0,
            dfpn_probe: 0,
            pn_bytes: 256 << 20,
            mobility: false,
            dfpn_eps: 0.25,
        };
        d.add(root, root_moves.to_string(), None);
        d
    }

    /// Loads a log of solved positions ("moves attacker result").
    pub fn load_log(&mut self, path: &str) {
        if let Ok(s) = std::fs::read_to_string(path) {
            for l in s.lines() {
                let f: Vec<&str> = l.split_whitespace().collect();
                if f.len() >= 3 && f[1].parse::<usize>().ok() == Some(self.cfg.attacker) {
                    let m = if f[0] == "-" { "" } else { f[0] };
                    if let Ok(p) = Pos::from_moves(m) {
                        let k = self.tt.key(&p);
                        self.known.insert(k, f[2] == "true");
                        // seed the table so that solver jobs reuse logged results
                        self.tt.put(k, f[2] == "true", 63);
                    }
                }
            }
        }
        self.log = Some(std::fs::OpenOptions::new().create(true).append(true).open(path).unwrap());
    }

    fn add(&mut self, pos: Pos, moves: String, parent: Option<usize>) -> usize {
        let key = self.tt.key(&pos);
        if let Some(&i) = self.index.get(&key) {
            if let Some(p) = parent {
                self.nodes[i].parents.push(p);
            }
            return i;
        }
        let i = self.nodes.len();
        let mut n = Node {
            pos,
            moves,
            children: Vec::new(),
            parents: parent.into_iter().collect(),
            expanded: false,
            state: State::Unknown,
            pn: 1,
            dn: 1,
            budget: 0,
            effort: 0,
            pending: Vec::new(),
            busy: false,
        };
        if let Some(&r) = self.known.get(&key) {
            n.state = if r { State::Proven } else { State::Disproven };
        }
        self.nodes.push(n);
        self.index.insert(key, i);
        self.update_numbers(i);
        i
    }

    fn is_or(&self, i: usize) -> bool {
        self.nodes[i].pos.side() == self.cfg.attacker
    }

    fn update_numbers(&mut self, i: usize) {
        let or = self.is_or(i);
        let n = &self.nodes[i];
        let (pn, dn) = match n.state {
            State::Proven => (0, INF),
            State::Disproven => (INF, 0),
            State::Unknown if !n.expanded && n.busy => (BUSY, BUSY),
            State::Unknown if !n.expanded => {
                // effort-weighted leaf numbers: harder leaves look less attractive
                let w = 1 + (64 - n.effort.leading_zeros() as u64) / 2;
                (w, w)
            }
            State::Unknown => {
                let cs = &n.children;
                if or {
                    let np = n.pending.len() as u64;
                    let mut pn = cs.iter().map(|&c| self.nodes[c].pn).min().unwrap_or(INF);
                    if pn == INF && np > 0 {
                        pn = 1; // an untried candidate remains
                    }
                    let dn = cs.iter().map(|&c| self.nodes[c].dn).fold(np, |a, b| (a + b).min(INF));
                    (pn, dn)
                } else {
                    let pn = cs.iter().map(|&c| self.nodes[c].pn).fold(0u64, |a, b| (a + b).min(INF));
                    let dn = cs.iter().map(|&c| self.nodes[c].dn).min().unwrap_or(INF);
                    (pn, dn)
                }
            }
        };
        let n = &mut self.nodes[i];
        n.pn = pn;
        n.dn = dn;
        if n.state == State::Unknown && n.expanded {
            if pn == 0 {
                n.state = State::Proven;
            } else if dn == 0 {
                n.state = State::Disproven;
            }
            if n.state != State::Unknown {
                self.record(i);
            }
        }
    }

    fn record(&mut self, i: usize) {
        if self.nodes[i].expanded {
            let e: u64 = self.nodes[i].children.iter().map(|&c| self.nodes[c].effort).sum();
            self.nodes[i].effort = self.nodes[i].effort.max(e);
        }
        let n = &self.nodes[i];
        self.tt.put(self.tt.key(&n.pos), n.state == State::Proven, 63);
        let m = if n.moves.is_empty() { "-".to_string() } else { n.moves.clone() };
        if let Some(f) = &mut self.log {
            // effort: solver nodes spent on this leaf, or on the children of an expanded node
            let effort = n.effort;
            writeln!(f, "{m} {} {} {effort}", self.cfg.attacker, n.state == State::Proven).unwrap();
            f.flush().unwrap();
        }
    }

    /// Propagates changed numbers from `i` to all ancestors.
    fn propagate(&mut self, i: usize) {
        let mut stack = vec![i];
        while let Some(j) = stack.pop() {
            let (opn, odn, ost) = (self.nodes[j].pn, self.nodes[j].dn, self.nodes[j].state);
            self.update_numbers(j);
            let n = &self.nodes[j];
            if j == i || n.pn != opn || n.dn != odn || n.state != ost {
                stack.extend(n.parents.iter().copied());
            }
        }
    }

    fn expand(&mut self, i: usize) {
        let pos = self.nodes[i].pos;
        let me = pos.side();
        let pl = pos.playable();
        // Decided positions must never be expanded: the children of a node
        // whose mover wins at once (or of a finished game) are not real
        // positions, and the solver does not re-check finished games.
        let decided = if crate::board::has_line(pos.stones[me ^ 1]) {
            Some(me ^ 1 == self.cfg.attacker)
        } else if pos.threats[me] & pl != 0 {
            Some(me == self.cfg.attacker)
        } else if pl == 0 {
            Some(false)
        } else {
            None
        };
        if let Some(r) = decided {
            self.nodes[i].state = if r { State::Proven } else { State::Disproven };
            self.record(i);
            return;
        }
        let forced = pos.threats[me ^ 1] & pl;
        let cand = if forced != 0 { forced } else { pl & !(pos.threats[me ^ 1] >> 16) };
        let mut c = if cand == 0 { pl } else { cand };
        // candidates, best first by the move-ordering heuristic
        let mut list: Vec<(u32, usize)> = Vec::new();
        while c != 0 {
            let cell = c.trailing_zeros() as usize;
            c &= c - 1;
            list.push((crate::solver::move_score(&pos, cell, pl), cell));
        }
        list.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        let mut cands: Vec<(Pos, String)> = list
            .iter()
            .map(|&(_, cell)| {
                let mut m = self.nodes[i].moves.clone();
                m.push(char::from_digit((cell & 15) as u32, 16).unwrap());
                (pos.play(cell), m)
            })
            .collect();
        self.nodes[i].expanded = true;
        if self.guided && self.is_or(i) && pos.moves >= self.guided_from {
            let rest = cands.split_off(1);
            self.nodes[i].pending = rest.into_iter().rev().collect(); // pop() yields the best
        }
        for (p, m) in cands {
            self.instantiate(i, p, m);
        }
    }

    fn instantiate(&mut self, i: usize, p: Pos, m: String) {
        let k = self.add(p, m, Some(i));
        if !self.nodes[i].children.contains(&k) {
            self.nodes[i].children.push(k);
        }
    }

    /// Instantiates the next pending candidate of attacker node `i`.
    fn widen(&mut self, i: usize) {
        if let Some((p, m)) = self.nodes[i].pending.pop() {
            self.instantiate(i, p, m);
        }
    }

    /// Most-proving leaf, or an attacker node that should be widened.
    fn select(&self) -> usize {
        let mut i = 0;
        while self.nodes[i].expanded {
            let or = self.is_or(i);
            let n = &self.nodes[i];
            let best = n
                .children
                .iter()
                .filter(|&&c| self.nodes[c].state == State::Unknown)
                .min_by_key(|&&c| if or { self.nodes[c].pn } else { self.nodes[c].dn });
            if or && !n.pending.is_empty() {
                let k = n.children.len() as u64;
                match best {
                    None => return i,
                    Some(&c) if self.nodes[c].pn >= self.widen_factor * k => return i,
                    _ => {}
                }
            }
            i = *best.expect("unknown node without unknown children");
        }
        i
    }

    /// Picks the next leaf to work on: structural steps (widening,
    /// expansion) are done on the way. Returns the leaf and its next budget,
    /// or None if every selectable leaf is busy (or the root is solved).
    fn next_job(&mut self) -> Option<(usize, u64)> {
        while self.nodes[0].state == State::Unknown {
            let i = self.select();
            let n = &self.nodes[i];
            if n.busy || (n.expanded && n.pending.is_empty()) {
                return None;
            }
            if n.expanded {
                self.widen(i);
                self.propagate(i);
                continue;
            }
            if n.budget >= self.expand_after || n.pos.moves < self.expand_moves {
                self.expand(i);
                self.propagate(i);
                continue;
            }
            let budget = if n.budget == 0 { self.first_budget } else { n.budget * 2 };
            self.nodes[i].busy = true;
            self.propagate(i);
            return Some((i, budget));
        }
        None
    }

    fn finish_job(&mut self, i: usize, budget: u64, r: Option<bool>, nodes: u64) {
        self.total_effort += nodes;
        let n = &mut self.nodes[i];
        n.busy = false;
        n.budget = budget;
        n.effort += nodes;
        if let Some(r) = r {
            if n.state == State::Unknown {
                n.state = if r { State::Proven } else { State::Disproven };
                self.record(i);
            }
        }
        self.propagate(i);
    }

    /// Runs until the root is solved or `deadline`. Returns the root state.
    ///
    /// Job-level parallelism: `threads` workers each solve one leaf at a time
    /// with a single-threaded solver on the shared table; as soon as a worker
    /// finishes, its result is applied and it gets the next most-proving leaf
    /// (leaves with running jobs are marked busy and avoided by selection).
    /// When no job is running and only one leaf is available, that leaf gets
    /// all threads (ABDADA).
    pub fn run(&mut self, deadline: Option<Instant>, mut progress: impl FnMut(&Self)) -> State {
        use std::sync::mpsc;
        let mut last_report = Instant::now();
        let tt = self.tt;
        let threads = self.threads.max(1);
        let (res_tx, res_rx) = mpsc::channel::<(usize, u64, Option<bool>, u64)>();
        let mut job_txs = Vec::new();
        std::thread::scope(|sc| {
            for _ in 0..threads {
                let (tx, rx) = mpsc::channel::<Option<(usize, u64, Pos, Config)>>();
                job_txs.push(tx);
                let res_tx = res_tx.clone();
                let (dfpn_probe, pn_bytes, mobility, eps) = (self.dfpn_probe, self.pn_bytes, self.mobility, self.dfpn_eps);
                sc.spawn(move || {
                    while let Ok(Some((i, budget, pos, cfg))) = rx.recv() {
                        if dfpn_probe > 0 {
                            // proof-number search with depth-first probes
                            let mut d = crate::dfpn::Dfpn::new(cfg, pn_bytes, tt);
                            d.probe = dfpn_probe;
                            d.mobility = mobility;
                            d.eps = eps;
                            d.node_limit = budget;
                            d.deadline = deadline;
                            let r = d.solve(&pos);
                            res_tx.send((i, budget, r, d.nodes + d.dfs_nodes)).unwrap();
                            continue;
                        }
                        let mut s = crate::solver::Solver::new(tt, cfg);
                        s.deadline = deadline;
                        let r = s.solve(&pos);
                        res_tx.send((i, budget, r, s.stats.nodes)).unwrap();
                    }
                });
            }
            let mut idle: Vec<usize> = (0..threads).collect();
            let mut running = 0usize;
            // worker index of each running job is not needed: a finished
            // worker reports through the shared channel and becomes idle
            let mut worker_of: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
            loop {
                let timed_out = deadline.is_some_and(|d| Instant::now() > d);
                // hand out work
                while !timed_out && !idle.is_empty() && self.nodes[0].state == State::Unknown {
                    let Some((i, budget)) = self.next_job() else { break };
                    if running == 0 && threads > 1 && self.only_leaf(i) {
                        // a single leaf: all threads on it
                        let mut cfg = self.cfg;
                        cfg.node_limit = budget / threads as u64;
                        let pos = self.nodes[i].pos;
                        let (r, st) = solve_parallel(self.tt, cfg, &pos, threads, self.busy_depth, deadline);
                        self.finish_job(i, budget, r, st.nodes);
                        continue;
                    }
                    let w = idle.pop().unwrap();
                    let mut cfg = self.cfg;
                    cfg.node_limit = budget;
                    worker_of.insert(i, w);
                    job_txs[w].send(Some((i, budget, self.nodes[i].pos, cfg))).unwrap();
                    running += 1;
                }
                if running == 0 {
                    if self.nodes[0].state != State::Unknown || timed_out {
                        break;
                    }
                    if self.next_job_available() {
                        continue;
                    }
                    break; // nothing left to do (should not happen)
                }
                let (i, budget, r, nodes) = res_rx.recv().unwrap();
                running -= 1;
                idle.push(worker_of.remove(&i).unwrap());
                self.finish_job(i, budget, r, nodes);
                if last_report.elapsed().as_secs() >= 60 {
                    progress(self);
                    last_report = Instant::now();
                }
            }
            for tx in &job_txs {
                let _ = tx.send(None);
            }
        });
        progress(self);
        self.nodes[0].state
    }

    /// Is leaf `i` (just marked busy) the only unsolved leaf reachable by
    /// selection? Checked by un-marking it and selecting again.
    fn only_leaf(&mut self, i: usize) -> bool {
        // cheap approximation: the root itself, or a leaf whose parent chain
        // has no other unknown children
        let mut j = i;
        loop {
            let ps = self.nodes[j].parents.clone();
            if ps.is_empty() {
                return true;
            }
            for &p in &ps {
                let others = self.nodes[p]
                    .children
                    .iter()
                    .any(|&c| c != j && self.nodes[c].state == State::Unknown);
                if others || !self.nodes[p].pending.is_empty() {
                    return false;
                }
            }
            j = ps[0];
        }
    }

    fn next_job_available(&self) -> bool {
        false
    }

    /// Solver effort spent in the subtree of `i` (DAG nodes reachable from it
    /// may be counted more than once).
    fn subtree_effort(&self, i: usize) -> u64 {
        let n = &self.nodes[i];
        if n.expanded {
            n.children.iter().map(|&c| self.subtree_effort(c)).sum::<u64>()
        } else {
            n.effort
        }
    }

    /// Status of the root's children: (moves, state, pn, dn, effort of subtree leaves).
    pub fn summary(&self) -> String {
        let r = &self.nodes[0];
        let mut s = format!(
            "root {:?} pn={} dn={} dag_nodes={} effort={:.3e}\n",
            r.state,
            r.pn,
            r.dn,
            self.nodes.len(),
            self.total_effort as f64
        );
        // two levels below the root; unknown nodes only below the first level
        for &c in &r.children {
            let n = &self.nodes[c];
            s += &format!("  {:<20} {:?} pn={} dn={} effort={:.2e}\n", n.moves, n.state, n.pn.min(BUSY), n.dn.min(BUSY), self.subtree_effort(c) as f64);
            for &g in &n.children {
                let m = &self.nodes[g];
                if m.state == State::Unknown {
                    s += &format!("    {:<20} pn={} dn={} effort={:.2e}\n", m.moves, m.pn.min(BUSY), m.dn.min(BUSY), self.subtree_effort(g) as f64);
                }
            }
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ntt::{KeyMode, NormTT};
    use crate::solver::Solver;

    #[test]
    fn driver_matches_solver() {
        let mut rng = crate::rng::Rng::new(4);
        for i in 0..40 {
            let p = crate::positions::random_position(&mut rng, 34 + (i % 6));
            for (guided, threads, dfpn) in [(false, 1, 0), (true, 1, 0), (false, 3, 0), (true, 3, 0), (true, 3, 64)] {
                let tt = NormTT::new(1 << 26, KeyMode::Tempo);
                let cfg = Config { attacker: 0, pairing: true, ..Default::default() };
                let mut d = Driver::new(&tt, cfg, p, "");
                d.guided = guided;
                d.threads = threads;
                d.dfpn_probe = dfpn;
                d.pn_bytes = 1 << 20;
                d.first_budget = 64;
                d.expand_after = 256;
                let st = d.run(None, |_| {});
                let tt2 = NormTT::new(1 << 26, KeyMode::Tempo);
                let r = Solver::new(&tt2, cfg).solve(&p).unwrap();
                assert_eq!(st == State::Proven, r);
            }
        }
    }

    /// Expanding every node (no solver jobs) must still give the right
    /// answer, including positions where the mover wins at once.
    #[test]
    fn full_expansion_matches_solver() {
        let mut rng = crate::rng::Rng::new(8);
        for i in 0..60 {
            let p = crate::positions::random_position(&mut rng, 52 + (i % 6));
            for attacker in 0..2 {
                let tt = NormTT::new(1 << 24, KeyMode::Tempo);
                let cfg = Config { attacker, ..Default::default() };
                let mut d = Driver::new(&tt, cfg, p, "");
                d.expand_moves = 64;
                d.threads = 2;
                let st = d.run(None, |_| {});
                let tt2 = NormTT::new(1 << 24, KeyMode::Tempo);
                let r = Solver::new(&tt2, cfg).solve(&p).unwrap();
                assert_eq!(st == State::Proven, r, "attacker {attacker}\n{}", p.to_string_board());
            }
        }
    }
}
