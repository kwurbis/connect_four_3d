//! The game family: 4x4x4 Connect Four with gravity, played on a subset of
//! the 16 columns. Only lines that lie entirely in the allowed columns
//! count. Exact solver: "can X (first player) win?" and "can O win?".
//!
//! Columns are hex digits c = x + 4y (as in the main solver).
//! Run: cargo run --release --example family -- <columns, e.g. 0123> [first-moves] [table MB]

use c43d::board::{apply_sym, geo};
use c43d::ntt::{KeyMode, NormTT};
use c43d::solver::Table;
use c43d::board::Pos;

/// Class of a line by its direction: 'v' vertical, 'x' / 'y' flat rows
/// along x / y, 'f' floor diagonals, 's' slanted diagonals in the vertical
/// planes (xz, yz), 'd' space diagonals.
pub fn line_class(l: u64) -> char {
    let a = l.trailing_zeros() as i32;
    let b = (l & (l - 1)).trailing_zeros() as i32;
    let (dx, dy, dz) = ((b & 3) - (a & 3), ((b >> 2) & 3) - ((a >> 2) & 3), (b >> 4) - (a >> 4));
    match (dx != 0, dy != 0, dz != 0) {
        (false, false, true) => 'v',
        (true, false, false) => 'x',
        (false, true, false) => 'y',
        (true, true, false) => 'f',
        (true, true, true) => 'd',
        _ => 's',
    }
}

/// Is class `c` among `keep`? Besides the class letters: 'h' = all flat
/// lines (x, y, f), 'r' = all rising lines (s, d).
fn class_kept(keep: &str, c: char) -> bool {
    keep.contains(c) || (keep.contains('h') && "xyf".contains(c)) || (keep.contains('r') && "sd".contains(c))
}

/// FAMILY_LINES: the line classes that count (letters of `line_class`;
/// default all, "vxyfsd").
fn line_classes() -> String {
    std::env::var("FAMILY_LINES").unwrap_or_else(|_| "vxyfsd".into())
}

pub struct Game {
    pub mask: u64,
    /// floor symmetries (indices for apply_sym) that map the column set onto itself
    pub syms: Vec<usize>,
    pub lines: Vec<u64>,
    pub cell_lines: Vec<Vec<u64>>,
}

impl Game {
    pub fn new(cols: &[usize]) -> Self {
        let mut mask = 0u64;
        for &c in cols {
            for z in 0..4 {
                mask |= 1 << (c + 16 * z);
            }
        }
        let keep = line_classes();
        let lines: Vec<u64> = geo().lines.iter().copied().filter(|&l| l & !mask == 0 && class_kept(&keep, line_class(l))).collect();
        let cell_lines = (0..64).map(|i| lines.iter().copied().filter(|&l| l >> i & 1 == 1).collect()).collect();
        // symmetries of the floor that map the columns and the lines onto themselves
        let syms = (0..8).filter(|&k| apply_sym(k, mask) == mask && lines.iter().all(|&l| lines.contains(&apply_sym(k, l)))).collect();
        Game { mask, syms, lines, cell_lines }
    }

    /// canonical form of (x, o) under the board's symmetries
    pub fn canon(&self, s: [u64; 2]) -> [u64; 2] {
        let mut best = (s[0] | s[1], s[0]);
        for &k in &self.syms[1..] {
            let c = (apply_sym(k, s[0] | s[1]), apply_sym(k, s[0]));
            if c < best {
                best = c;
            }
        }
        [best.1, best.0 & !best.1]
    }

    pub fn playable(&self, occ: u64) -> u64 {
        !occ & ((occ << 16) | 0xFFFF) & self.mask
    }

    /// empty cells completing a line of `own`
    pub fn threats(&self, own: u64, opp: u64) -> u64 {
        let mut t = 0;
        for &l in &self.lines {
            if l & opp == 0 && (l & own).count_ones() == 3 {
                t |= l & !own;
            }
        }
        t
    }

    /// "O wins" by the column-pair strategy, with cheap tests first: O needs a
    /// line in its stones and the free cells on layers 2 and 4, and X must not
    /// have one in its stones and the free cells on layers 1 and 3.
    pub fn pairs_o(&self, s: [u64; 2]) -> bool {
        let has = |b: u64| self.lines.iter().any(|&l| l & b == l);
        let empty = !(s[0] | s[1]) & self.mask;
        if !has(s[1] | (empty & HIGH)) || has(s[0] | (empty & LOW)) {
            return false;
        }
        self.pairs_rule(s).1
    }

    /// (X cannot win, O wins) under the column-pair strategy, best pairing for each claim
    pub fn pairs_rule(&self, s: [u64; 2]) -> (bool, bool) {
        let g = self;
        let has = |b: u64| g.lines.iter().any(|&l| l & b == l);
        let occ = s[0] | s[1];
        let empty = !occ & g.mask;
        let mut next = [0usize; 16];
        let mut odd = Vec::new();
        for c in 0..16 {
            if g.mask >> c & 1 == 1 {
                let h = (0..4).filter(|&z| occ >> (c + 16 * z) & 1 == 1).count();
                next[c] = c + 16 * h;
                if h % 2 == 1 {
                    odd.push(c);
                }
            }
        }
        if odd.len() > 8 {
            return (false, false);
        }
        let bx = s[0] | (empty & LOW);
        let bo = s[1] | (empty & HIGH);
        let (mut nox, mut ow) = (false, false);
        for m in matchings(&odd) {
            let k = m.len();
            let (mut all_nox, mut all_ow) = (true, true);
            for choice in 0..1u32 << k {
                let mut xc = 0u64;
                for (i, &(a, b)) in m.iter().enumerate() {
                    xc |= 1 << next[if choice >> i & 1 == 0 { a } else { b }];
                }
                if has(bx | xc) {
                    all_nox = false;
                    all_ow = false;
                    break;
                }
                if !has(bo & !xc) {
                    all_ow = false;
                }
            }
            nox |= all_nox;
            ow |= all_ow;
            if ow {
                break;
            }
        }
        (nox, ow)
    }

    pub fn move_score(&self, own: u64, opp: u64, cell: usize) -> u32 {
        let mut s = 0;
        for &l in &self.cell_lines[cell] {
            if l & opp == 0 {
                s += [1, 10, 100, 1000][(l & own).count_ones().min(3) as usize];
            }
            if l & own == 0 {
                s += [0, 5, 50, 500][(l & opp).count_ones().min(3) as usize];
            }
        }
        s
    }
}

const LOW: u64 = 0x0000_FFFF_0000_FFFF; // layers 1 and 3 (z = 0, 2)
const HIGH: u64 = 0xFFFF_0000_FFFF_0000; // layers 2 and 4 (z = 1, 3)

fn matchings(v: &[usize]) -> Vec<Vec<(usize, usize)>> {
    if v.is_empty() {
        return vec![vec![]];
    }
    let mut out = Vec::new();
    for j in 1..v.len() {
        let rest: Vec<usize> = v[1..].iter().copied().filter(|&c| c != v[j]).collect();
        for mut m in matchings(&rest) {
            m.push((v[0], v[j]));
            out.push(m);
        }
    }
    out
}

pub struct Solver<'a> {
    pub g: &'a Game,
    pub tt: NormTT,
    pub attacker: usize,
    pub nodes: u64,
    /// checkpoint: table file, interval in nodes, next save, nodes of earlier runs
    pub ckpt: Option<(std::path::PathBuf, u64, u64, u64)>,
    /// passes each side may still make instead of moving (experiment on zugzwang;
    /// FAMILY_PASS, e.g. X1 = X may pass once)
    pub pass: [u32; 2],
    /// FAMILY_PASS_ZZ=1: a pass is allowed only in zugzwang (every playable
    /// cell lies directly below an opponent threat)
    pub zz_only: bool,
}

impl<'a> Solver<'a> {
    /// can the attacker win from (x, o) with `p` to move?
    pub fn search(&mut self, s: [u64; 2], p: usize) -> bool {
        self.nodes += 1;
        let occ = s[0] | s[1];
        let pl = self.g.playable(occ);
        if pl == 0 {
            return false; // full: draw
        }
        let q = p ^ 1;
        let tp = self.g.threats(s[p], s[q]) & !occ;
        if tp & pl != 0 {
            return p == self.attacker;
        }
        let tq = self.g.threats(s[q], s[p]) & !occ;
        let open = tq & pl;
        if open != 0 {
            if open & (open - 1) != 0 || (open << 16) & tq != 0 {
                return q == self.attacker;
            }
            let mut s2 = s;
            s2[p] |= open;
            return self.search(s2, q);
        }
        let cand = pl & !(tq >> 16);
        if cand == 0 && self.pass[p] == 0 {
            return q == self.attacker;
        }
        if self.pass == [0, 0] && rules_mask() != 0 {
            if let Some(r) = self.rules(s, p) {
                return r;
            }
        }
        if let Some((path, every, next, base)) = &mut self.ckpt {
            if self.nodes >= *next {
                *next = self.nodes + *every;
                let t = std::time::Instant::now();
                self.tt.save_file(path).expect("checkpoint");
                std::fs::write(path.with_extension("nodes"), (*base + self.nodes).to_string()).ok();
                eprintln!("checkpoint at {} nodes ({:.1} s)", self.nodes, t.elapsed().as_secs_f64());
            }
        }
        let c = self.g.canon(s);
        // passes left go into the key as stacks in two columns outside the
        // board (with the stone count they also fix the side to move)
        let mut flag = 0u64;
        let free = !self.g.mask & 0xFFFF;
        for (k, &n) in self.pass.iter().enumerate().filter(|&(_, &n)| n > 0) {
            let col = (0..16).filter(|&c| free >> c & 1 == 1).nth(k).unwrap();
            for z in 0..n.min(4) {
                flag |= 1u64 << (col + 16 * z);
            }
        }
        let pos = Pos { stones: [c[0], c[1] | flag], threats: [0, 0], moves: occ.count_ones() };
        let key = self.tt.key(&pos);
        if let Some(r) = self.tt.get(key) {
            return r;
        }
        let mut mv: Vec<(u32, usize)> = Vec::new();
        let mut c = cand;
        while c != 0 {
            let i = c.trailing_zeros() as usize;
            c &= c - 1;
            mv.push((self.g.move_score(s[p], s[q], i), i));
        }
        mv.sort_by(|a, b| b.0.cmp(&a.0));
        let want = p == self.attacker;
        let mut r = !want;
        let start = self.nodes;
        for &(_, i) in &mv {
            let mut s2 = s;
            s2[p] |= 1 << i;
            if self.search(s2, q) == want {
                r = want;
                break;
            }
        }
        if r != want && self.pass[p] > 0 && (!self.zz_only || cand == 0) {
            self.pass[p] -= 1;
            if self.search(s, q) == want {
                r = want;
            }
            self.pass[p] += 1;
        }
        let w = 64 - (self.nodes - start).leading_zeros();
        self.tt.put(key, r, w);
        r
    }
}

/// FAMILY_RULES=<bit mask>: static rules at quiet nodes (idea 28); 1 =
/// pairing ("X cannot win"), 2 = column pairs ("O wins"), 4 = generalised
/// odd threat ("X wins"); 7 = all. Exact values are unchanged; only the
/// search gets smaller.
fn rules_mask() -> u32 {
    static M: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *M.get_or_init(|| std::env::var("FAMILY_RULES").ok().and_then(|v| v.parse().ok()).unwrap_or(0))
}

impl<'a> Solver<'a> {
    /// Value for the attacker from a sound static rule, if one applies.
    /// The position is quiet (no playable threat for the side to move, no
    /// open threat of the opponent). The main solver's one-sided rules run on
    /// the family position with all other columns filled by the opponent of
    /// the side whose lines are examined (idea 28, step 1).
    fn rules(&self, s: [u64; 2], p: usize) -> Option<bool> {
        use c43d::solver::{odd_threat2_wins, pairing_refutes};
        let g = self.g;
        let occ = s[0] | s[1];
        let out = !g.mask;
        let moves = occ.count_ones() + out.count_ones();
        if p == 0 {
            // X to move: "X cannot win" (pairing with zipping), "O wins" (column pairs)
            let pox = Pos { stones: [s[0], s[1] | out], threats: [0, 0], moves };
            if rules_mask() & 1 != 0 && self.attacker == 0 && pairing_refutes(&pox, 0) {
                return Some(false);
            }
            if rules_mask() & 2 != 0 && g.pairs_o(s) {
                return Some(self.attacker == 1);
            }
        } else {
            // O to move: "X wins" (generalised odd threat)
            let th = [g.threats(s[0], s[1]) & !occ, g.threats(s[1], s[0]) & !occ];
            if rules_mask() & 4 != 0 && th[0] != 0 {
                let pxo = Pos { stones: [s[0] | out, s[1]], threats: th, moves };
                if odd_threat2_wins(&pxo, false) {
                    return Some(self.attacker == 0);
                }
            }
        }
        None
    }
}

/// FAMILY_PASS, e.g. "X1" or "X1O2": how often each side may pass instead
/// of moving (at most 4 each). Default: no passes, the normal game.
fn pass_rule() -> [u32; 2] {
    let v = std::env::var("FAMILY_PASS").unwrap_or_default();
    let n = |c: char| v.find(c).map(|i| v[i + 1..].chars().next().and_then(|d| d.to_digit(10)).unwrap_or(1).min(4)).unwrap_or(0);
    [n('X'), n('O')]
}

fn result(g: &Game, s: [u64; 2], p: usize, mb: usize) -> (&'static str, u64) {
    let mut nodes = 0;
    for attacker in [0, 1] {
        let mut tt = NormTT::new(mb << 20, KeyMode::Plain);
        tt.sym_max = 0;
        let mut sv = Solver { g, tt, attacker, nodes: 0, ckpt: None, pass: pass_rule(), zz_only: std::env::var("FAMILY_PASS_ZZ").is_ok_and(|v| v == "1") };
        let r = sv.search(s, p);
        nodes += sv.nodes;
        if r {
            return (if attacker == 0 { "X wins" } else { "O wins" }, nodes);
        }
    }
    ("draw", nodes)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let cols: Vec<usize> = args[1].chars().map(|c| c.to_digit(16).unwrap() as usize).collect();
    let mode = args.get(2).cloned().unwrap_or_default();
    let mb: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(1024);
    let g = Game::new(&cols);
    println!("columns {} ({} cells, {} lines)", args[1], g.mask.count_ones(), g.lines.len());
    // mode "first-moves": value of every first move;
    // mode "after=<hex columns>": play these moves, then value of every reply
    let seq: Vec<usize> = match mode.strip_prefix("after=").or(mode.strip_prefix("pv=")).or(mode.split_once(':').map(|x| x.1)) {
        Some(h) => h.chars().map(|c| c.to_digit(16).unwrap() as usize).collect(),
        None => vec![],
    };
    let mut s = [0u64; 2];
    let mut p = 0;
    for &c in &seq {
        let occ = s[0] | s[1];
        let cell = (0..4).map(|z| c + 16 * z).find(|&i| occ >> i & 1 == 0).expect("column full");
        s[p] |= 1 << cell;
        p ^= 1;
    }
    if let Some(a) = mode.strip_prefix("prove=") {
        return prove(&g, s, p, a, mb);
    }
    if mode.starts_with("pv") {
        return pv(&g, s, p, mb);
    }
    let t = std::time::Instant::now();
    let (r, n) = result(&g, s, p, mb);
    println!("  value: {r}  ({n} nodes, {:.1} s)", t.elapsed().as_secs_f64());
    if mode == "first-moves" || !seq.is_empty() {
        let mut c = g.playable(s[0] | s[1]);
        while c != 0 {
            let i = c.trailing_zeros() as usize;
            c &= c - 1;
            let mut s2 = s;
            s2[p] |= 1 << i;
            let (r, n) = result(&g, s2, p ^ 1, mb);
            println!("    move in column {:x}: {r} ({n} nodes)", i % 16);
        }
    }
}

/// Principal variation: the winning side plays the cheapest winning move,
/// the losing side the most expensive (most resistant) one; prints the line
/// and the final board (z = 1 at the bottom).
pub fn pv(g: &Game, mut s: [u64; 2], mut p: usize, mb: usize) {
    let (r0, _) = result(g, s, p, mb);
    println!("  value: {r0}");
    let mut line = String::new();
    loop {
        let occ = s[0] | s[1];
        let pl = g.playable(occ);
        let q = p ^ 1;
        let tp = g.threats(s[p], s[q]) & !occ;
        if pl == 0 || tp & pl != 0 {
            if tp & pl != 0 {
                let i = (tp & pl).trailing_zeros() as usize;
                s[p] |= 1 << i;
                line += &format!(" {}{:x}{}#", "XO".as_bytes()[p] as char, i % 16, i / 16 + 1);
            }
            break;
        }
        let mut best: Option<(bool, u64, usize, &str)> = None;
        let mut c = pl;
        while c != 0 {
            let i = c.trailing_zeros() as usize;
            c &= c - 1;
            let mut s2 = s;
            s2[p] |= 1 << i;
            let (r, n) = result(g, s2, q, mb);
            let good = r == r0;
            let better = match best {
                None => true,
                Some((bg, bn, _, _)) => (good && !bg) || (good == bg && (if r0 == "draw" || (r0 == "X wins") == (p == 0) { n < bn } else { n > bn })),
            };
            if better {
                best = Some((good, n, i, r));
            }
        }
        let (_, _, i, _) = best.unwrap();
        s[p] |= 1 << i;
        line += &format!(" {}{:x}{}", "XO".as_bytes()[p] as char, i % 16, i / 16 + 1);
        p = q;
    }
    println!("  line (column, height):{line}");
    let cols: Vec<usize> = (0..16).filter(|&c| g.mask >> c & 1 == 1).collect();
    for z in (0..4).rev() {
        let row: String = cols.iter().map(|&c| {
            let b = 1u64 << (c + 16 * z);
            if s[0] & b != 0 { 'X' } else if s[1] & b != 0 { 'O' } else { '.' }
        }).collect();
        println!("  z{} {row}", z + 1);
    }
    println!("     {}", cols.iter().map(|c| format!("{c:x}")).collect::<String>());
}

/// One search ("can X win?" or "can O win?") with checkpoints, resumable.
/// Mode `prove=X:<hex moves>` or `prove=O:<hex moves>`; checkpoint file from
/// the environment variable FAMILY_CKPT (table saved every FAMILY_EVERY nodes,
/// default 2^32). On restart the table is loaded and the search starts again
/// from the root; solved subtrees come back from the table.
fn prove(g: &Game, s: [u64; 2], p: usize, a: &str, mb: usize) {
    let attacker = if a.starts_with('X') { 0 } else { 1 };
    let mut tt = NormTT::new(mb << 20, KeyMode::Plain);
    tt.sym_max = 0;
    let ckpt = std::env::var("FAMILY_CKPT").ok().map(std::path::PathBuf::from);
    let mut before = 0u64;
    if let Some(path) = &ckpt {
        if tt.load_file(path).expect("load checkpoint") {
            before = std::fs::read_to_string(path.with_extension("nodes")).ok().and_then(|x| x.parse().ok()).unwrap_or(0);
            eprintln!("resumed from {} ({before} nodes before)", path.display());
        }
    }
    let every = std::env::var("FAMILY_EVERY").ok().and_then(|x| x.parse().ok()).unwrap_or(1u64 << 32);
    let mut sv = Solver { g, tt, attacker, nodes: 0, ckpt: ckpt.map(|c| (c, every, every, before)), pass: pass_rule(), zz_only: std::env::var("FAMILY_PASS_ZZ").is_ok_and(|v| v == "1") };
    let t = std::time::Instant::now();
    let r = sv.search(s, p);
    println!(
        "  {} can win: {}  ({} nodes this run, {} before, {:.1} s, symmetries {})",
        if attacker == 0 { "X" } else { "O" },
        if r { "yes" } else { "no" },
        sv.nodes,
        before,
        t.elapsed().as_secs_f64(),
        g.syms.len()
    );
}
