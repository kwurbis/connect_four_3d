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
                        self.known.insert(self.tt.key(&p), f[2] == "true");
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
            State::Unknown if !n.expanded => {
                // effort-weighted leaf numbers: harder leaves look less attractive
                let w = 1 + (64 - n.effort.leading_zeros() as u64) / 2;
                (w, w)
            }
            State::Unknown => {
                let cs = &n.children;
                if or {
                    let pn = cs.iter().map(|&c| self.nodes[c].pn).min().unwrap_or(INF);
                    let dn = cs.iter().map(|&c| self.nodes[c].dn).fold(0u64, |a, b| (a + b).min(INF));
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
        let n = &self.nodes[i];
        let m = if n.moves.is_empty() { "-".to_string() } else { n.moves.clone() };
        if let Some(f) = &mut self.log {
            writeln!(f, "{m} {} {}", self.cfg.attacker, n.state == State::Proven).unwrap();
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
        let forced = pos.threats[me ^ 1] & pl;
        let cand = if forced != 0 { forced } else { pl & !(pos.threats[me ^ 1] >> 16) };
        let mut c = if cand == 0 { pl } else { cand };
        let mut kids = Vec::new();
        while c != 0 {
            let cell = c.trailing_zeros() as usize;
            c &= c - 1;
            let child = pos.play(cell);
            let mut m = self.nodes[i].moves.clone();
            m.push(char::from_digit((cell & 15) as u32, 16).unwrap());
            let k = self.add(child, m, Some(i));
            if !kids.contains(&k) {
                kids.push(k);
            }
        }
        self.nodes[i].children = kids;
        self.nodes[i].expanded = true;
    }

    /// Most-proving leaf.
    fn select(&self) -> usize {
        let mut i = 0;
        while self.nodes[i].expanded {
            let or = self.is_or(i);
            let cs = &self.nodes[i].children;
            i = *cs
                .iter()
                .filter(|&&c| self.nodes[c].state == State::Unknown)
                .min_by_key(|&&c| if or { self.nodes[c].pn } else { self.nodes[c].dn })
                .expect("unknown node without unknown children");
        }
        i
    }

    /// Runs until the root is solved or `deadline`. Returns the root state.
    pub fn run(&mut self, deadline: Option<Instant>, mut progress: impl FnMut(&Self)) -> State {
        let mut last_report = Instant::now();
        while self.nodes[0].state == State::Unknown {
            if deadline.is_some_and(|d| Instant::now() > d) {
                break;
            }
            let i = self.select();
            let n = &self.nodes[i];
            if n.budget >= self.expand_after {
                self.expand(i);
                self.propagate(i);
                continue;
            }
            let budget = if n.budget == 0 { self.first_budget } else { n.budget * 2 };
            let pos = n.pos;
            let mut cfg = self.cfg;
            cfg.node_limit = budget / self.threads as u64;
            let (r, st) = solve_parallel(self.tt, cfg, &pos, self.threads, self.busy_depth, deadline);
            self.total_effort += st.nodes;
            let n = &mut self.nodes[i];
            n.budget = budget;
            n.effort += st.nodes;
            if let Some(r) = r {
                n.state = if r { State::Proven } else { State::Disproven };
                self.record(i);
            }
            self.propagate(i);
            if last_report.elapsed().as_secs() >= 60 {
                progress(self);
                last_report = Instant::now();
            }
        }
        progress(self);
        self.nodes[0].state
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
        for &c in &r.children {
            let n = &self.nodes[c];
            s += &format!("  {:<20} {:?} pn={} dn={}\n", n.moves, n.state, n.pn, n.dn);
        }
        s
    }
}
