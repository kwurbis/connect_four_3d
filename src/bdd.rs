//! A small reduced ordered BDD package (no dependencies) and the symbolic
//! representation of gravity games with columns of height 4, following
//! Kissmann & Edelkamp's layered retrograde approach and Böck's (2025)
//! compressed column encoding.
//!
//! Encoding: every column has 5 variables (cells z = 0..3 and an extra top
//! cell). The *highest* true variable of a column marks its lowest empty
//! cell; the variables below it are stones (true = first player). So each of
//! the 31 non-zero 5-bit patterns is exactly one column state (heights 0..4,
//! with colours). Within a column the variables are ordered top to bottom,
//! so a BDD reading a column first meets the marker.

use std::collections::HashMap;

pub type Ref = u32;
pub const FALSE: Ref = 0;
pub const TRUE: Ref = 1;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Node {
    var: u32,
    lo: Ref,
    hi: Ref,
}

pub struct Bdd {
    nodes: Vec<Node>,
    unique: Vec<u32>, // open addressing, 0 = empty
    unique_mask: usize,
    cache: Vec<(u32, Ref, Ref, Ref, Ref)>, // (op, a, b, c, result)
    cache_mask: usize,
    pub nvars: u32,
}

const TERMINAL_VAR: u32 = u32::MAX;

fn hash3(a: u32, b: u32, c: u32) -> u64 {
    let h = (a as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (b as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F) ^ (c as u64).wrapping_mul(0x1656_67B1_9E37_79F9);
    h ^ (h >> 29)
}

impl Bdd {
    pub fn new(nvars: u32, log_nodes: u32, log_cache: u32) -> Self {
        let mut b = Bdd {
            nodes: Vec::with_capacity(1 << log_nodes.min(26)),
            unique: vec![0; 2 << log_nodes],
            unique_mask: (2 << log_nodes) - 1,
            cache: vec![(u32::MAX, 0, 0, 0, 0); 1 << log_cache],
            cache_mask: (1 << log_cache) - 1,
            nvars,
        };
        b.nodes.push(Node { var: TERMINAL_VAR, lo: 0, hi: 0 });
        b.nodes.push(Node { var: TERMINAL_VAR, lo: 1, hi: 1 });
        b
    }

    pub fn allocated(&self) -> usize {
        self.nodes.len()
    }

    /// True when the node table is half full (time to garbage collect).
    pub fn needs_gc(&self) -> bool {
        self.nodes.len() * 4 > self.unique.len()
    }

    #[inline]
    pub fn var_of(&self, f: Ref) -> u32 {
        self.nodes[f as usize].var
    }

    fn mk(&mut self, var: u32, lo: Ref, hi: Ref) -> Ref {
        if lo == hi {
            return lo;
        }
        let mut i = hash3(var, lo, hi) as usize & self.unique_mask;
        loop {
            let e = self.unique[i];
            if e == 0 {
                break;
            }
            let n = self.nodes[e as usize];
            if n.var == var && n.lo == lo && n.hi == hi {
                return e;
            }
            i = (i + 1) & self.unique_mask;
        }
        let r = self.nodes.len() as Ref;
        assert!((self.nodes.len() + 1) * 2 < self.unique.len(), "BDD node table full");
        self.nodes.push(Node { var, lo, hi });
        self.unique[i] = r;
        r
    }

    pub fn var(&mut self, v: u32) -> Ref {
        self.mk(v, FALSE, TRUE)
    }

    pub fn nvar(&mut self, v: u32) -> Ref {
        self.mk(v, TRUE, FALSE)
    }

    fn cache_get(&self, op: u32, a: Ref, b: Ref, c: Ref) -> Option<Ref> {
        let i = hash3(op ^ a.rotate_left(7), b, c) as usize & self.cache_mask;
        let e = self.cache[i];
        if e.0 == op && e.1 == a && e.2 == b && e.3 == c { Some(e.4) } else { None }
    }

    fn cache_put(&mut self, op: u32, a: Ref, b: Ref, c: Ref, r: Ref) {
        let i = hash3(op ^ a.rotate_left(7), b, c) as usize & self.cache_mask;
        self.cache[i] = (op, a, b, c, r);
    }

    /// if-then-else
    pub fn ite(&mut self, f: Ref, g: Ref, h: Ref) -> Ref {
        if f == TRUE {
            return g;
        }
        if f == FALSE {
            return h;
        }
        if g == h {
            return g;
        }
        if g == TRUE && h == FALSE {
            return f;
        }
        if let Some(r) = self.cache_get(0, f, g, h) {
            return r;
        }
        let v = self.var_of(f).min(self.var_of(g)).min(self.var_of(h));
        let (f0, f1) = self.cof(f, v);
        let (g0, g1) = self.cof(g, v);
        let (h0, h1) = self.cof(h, v);
        let lo = self.ite(f0, g0, h0);
        let hi = self.ite(f1, g1, h1);
        let r = self.mk(v, lo, hi);
        self.cache_put(0, f, g, h, r);
        r
    }

    #[inline]
    fn cof(&self, f: Ref, v: u32) -> (Ref, Ref) {
        let n = self.nodes[f as usize];
        if n.var == v { (n.lo, n.hi) } else { (f, f) }
    }

    pub fn and(&mut self, a: Ref, b: Ref) -> Ref {
        self.ite(a, b, FALSE)
    }
    pub fn or(&mut self, a: Ref, b: Ref) -> Ref {
        self.ite(a, TRUE, b)
    }
    pub fn not(&mut self, a: Ref) -> Ref {
        self.ite(a, FALSE, TRUE)
    }

    /// Restricts variables `vars` (sorted ascending, at most 8) to the given
    /// values. Results are memoised in the operation cache under an op code
    /// derived from the (vars, vals) pattern.
    pub fn restrict(&mut self, f: Ref, vars: &[u32], vals: &[bool]) -> Ref {
        // unique per (first variable, number of variables, values); never 0 (= ite)
        assert!(vars.len() <= 8 && vars[0] < 1 << 16);
        let mut code: u32 = 1 << 31 | vars[0] << 12 | (vars.len() as u32) << 8;
        for (i, &v) in vals.iter().enumerate() {
            code |= (v as u32) << i;
        }
        let last = *vars.last().unwrap();
        self.restrict_rec(f, vars, vals, last, code)
    }

    fn restrict_rec(&mut self, f: Ref, vars: &[u32], vals: &[bool], last: u32, code: u32) -> Ref {
        if f <= TRUE {
            return f;
        }
        let n = self.nodes[f as usize];
        if n.var > last {
            return f;
        }
        if let Some(r) = self.cache_get(code, f, vars[0], 0) {
            return r;
        }
        let r = if let Some(i) = vars.iter().position(|&v| v == n.var) {
            let c = if vals[i] { n.hi } else { n.lo };
            self.restrict_rec(c, vars, vals, last, code)
        } else {
            let lo = self.restrict_rec(n.lo, vars, vals, last, code);
            let hi = self.restrict_rec(n.hi, vars, vals, last, code);
            self.mk(n.var, lo, hi)
        };
        self.cache_put(code, f, vars[0], 0, r);
        r
    }

    /// Number of satisfying assignments over all `nvars` variables.
    pub fn satcount(&self, f: Ref) -> f64 {
        let mut memo: HashMap<Ref, f64> = HashMap::new();
        fn rec(b: &Bdd, f: Ref, memo: &mut HashMap<Ref, f64>) -> f64 {
            // count over variables var(f)..nvars
            if f == FALSE {
                return 0.0;
            }
            if f == TRUE {
                return 1.0;
            }
            if let Some(&c) = memo.get(&f) {
                return c;
            }
            let n = b.nodes[f as usize];
            let level = |g: Ref| if g <= TRUE { b.nvars } else { b.nodes[g as usize].var };
            let c = rec(b, n.lo, memo) * 2f64.powi((level(n.lo) - n.var - 1) as i32)
                + rec(b, n.hi, memo) * 2f64.powi((level(n.hi) - n.var - 1) as i32);
            memo.insert(f, c);
            c
        }
        let top = if f <= TRUE { self.nvars } else { self.var_of(f) };
        rec(self, f, &mut memo) * 2f64.powi(top as i32)
    }

    /// Number of BDD nodes reachable from the given roots (shared).
    pub fn size(&self, roots: &[Ref]) -> usize {
        let mut seen = std::collections::HashSet::new();
        let mut stack: Vec<Ref> = roots.to_vec();
        while let Some(f) = stack.pop() {
            if f <= TRUE || !seen.insert(f) {
                continue;
            }
            let n = self.nodes[f as usize];
            stack.push(n.lo);
            stack.push(n.hi);
        }
        seen.len()
    }

    /// Garbage collection: copies the BDDs `roots` into a fresh manager.
    pub fn compact(&mut self, roots: &mut [Ref]) {
        let mut fresh = Bdd::new(self.nvars, (self.unique_mask + 1).trailing_zeros() - 1, self.cache_mask.count_ones());
        let mut memo: HashMap<Ref, Ref> = HashMap::new();
        fn copy(old: &Bdd, new: &mut Bdd, f: Ref, memo: &mut HashMap<Ref, Ref>) -> Ref {
            if f <= TRUE {
                return f;
            }
            if let Some(&r) = memo.get(&f) {
                return r;
            }
            let n = old.nodes[f as usize];
            let lo = copy(old, new, n.lo, memo);
            let hi = copy(old, new, n.hi, memo);
            let r = new.mk(n.var, lo, hi);
            memo.insert(f, r);
            r
        }
        for r in roots.iter_mut() {
            *r = copy(self, &mut fresh, *r, &mut memo);
        }
        *self = fresh;
    }
}

/// A gravity board with columns of height 4 and a set of winning lines.
pub struct Board {
    pub ncols: usize,
    /// lines as lists of (column, z)
    pub lines: Vec<Vec<(usize, usize)>>,
    /// position of each column in the variable order
    pub col_pos: Vec<usize>,
}

impl Board {
    /// The 4x4x4 game; columns c = x + 4y in the given order.
    pub fn cube(order: &[usize]) -> Board {
        let lines = crate::board::geo()
            .lines
            .iter()
            .map(|&l| (0..64).filter(|&i| l >> i & 1 == 1).map(|i| (i & 15, i >> 4)).collect())
            .collect();
        let mut col_pos = vec![0; 16];
        for (p, &c) in order.iter().enumerate() {
            col_pos[c] = p;
        }
        Board { ncols: 16, lines, col_pos }
    }

    /// Standard 2D Connect Four with `w` columns of height 4 (for validation).
    pub fn flat(w: usize) -> Board {
        let mut lines = Vec::new();
        let h = 4i32;
        for x in 0..w as i32 {
            for z in 0..h {
                for (dx, dz) in [(1, 0), (0, 1), (1, 1), (1, -1)] {
                    let cells: Vec<(i32, i32)> = (0..4).map(|k| (x + k * dx, z + k * dz)).collect();
                    if cells.iter().all(|&(a, b)| a >= 0 && a < w as i32 && b >= 0 && b < h) {
                        lines.push(cells.iter().map(|&(a, b)| (a as usize, b as usize)).collect());
                    }
                }
            }
        }
        Board { ncols: w, lines, col_pos: (0..w).collect() }
    }

    pub fn nvars(&self) -> u32 {
        5 * self.ncols as u32
    }

    /// Variable of (column, z) for z = 0..4 (4 = extra top cell); top to bottom.
    pub fn var(&self, col: usize, z: usize) -> u32 {
        (5 * self.col_pos[col] + (4 - z)) as u32
    }

    fn col_vars(&self, col: usize) -> [u32; 5] {
        [self.var(col, 4), self.var(col, 3), self.var(col, 2), self.var(col, 1), self.var(col, 0)]
    }

    /// Cube "column `col` has height h and colours `bits` (bit z = first player)".
    fn column_state(&self, b: &mut Bdd, col: usize, h: usize, bits: u32) -> Ref {
        let mut r = TRUE;
        for z in (0..5).rev() {
            let val = if z > h {
                false
            } else if z == h {
                true
            } else {
                bits >> z & 1 == 1
            };
            let v = if val { b.var(self.var(col, z)) } else { b.nvar(self.var(col, z)) };
            r = b.and(r, v);
        }
        r
    }

    /// "Cell (col, z) holds a stone of player p" (p = 0: first player).
    pub fn cell_is(&self, b: &mut Bdd, col: usize, z: usize, p: usize) -> Ref {
        // occupied iff some variable above z is true
        let mut occ = FALSE;
        for zz in z + 1..5 {
            let v = b.var(self.var(col, zz));
            occ = b.or(occ, v);
        }
        let colour = if p == 0 { b.var(self.var(col, z)) } else { b.nvar(self.var(col, z)) };
        b.and(occ, colour)
    }

    /// "Player p has a line".
    pub fn has_line(&self, b: &mut Bdd, p: usize) -> Ref {
        let mut cells = HashMap::new();
        let mut r = FALSE;
        for l in &self.lines {
            let mut t = TRUE;
            for &(c, z) in l {
                let x = *cells.entry((c, z)).or_insert_with(|| self.cell_is(b, c, z, p));
                t = b.and(t, x);
            }
            r = b.or(r, t);
        }
        r
    }

    /// All valid encodings (each column has a marker) with exactly `n` stones,
    /// ceil(n/2) of the first player.
    pub fn states(&self, b: &mut Bdd, n: usize) -> Ref {
        let nx = n.div_ceil(2);
        // dynamic programming over columns in variable order: (stones, x stones) -> BDD
        // build bottom-up: last column in the order first
        let mut order: Vec<usize> = (0..self.ncols).collect();
        order.sort_by_key(|&c| std::cmp::Reverse(self.col_pos[c]));
        // table[s][x] = BDD for the columns processed so far having s stones, x of them X
        let maxs = 4 * self.ncols;
        let mut table = vec![vec![FALSE; maxs + 1]; maxs + 1];
        table[0][0] = TRUE;
        for &c in &order {
            let mut nt = vec![vec![FALSE; maxs + 1]; maxs + 1];
            for h in 0..=4 {
                for bits in 0..(1u32 << h) {
                    let cs = self.column_state(b, c, h, bits);
                    let xs = bits.count_ones() as usize;
                    for s in 0..=maxs - h {
                        for x in 0..=s {
                            if table[s][x] == FALSE || s + h > n || x + xs > nx {
                                continue;
                            }
                            let t = b.and(cs, table[s][x]);
                            nt[s + h][x + xs] = b.or(nt[s + h][x + xs], t);
                        }
                    }
                }
            }
            table = nt;
        }
        table[n][nx]
    }

    /// Pre-image: positions from which a move of player `p` leads into `f`.
    pub fn preimage(&self, b: &mut Bdd, f: Ref, p: usize) -> Ref {
        let mut r = FALSE;
        for c in 0..self.ncols {
            let vars = self.col_vars(c);
            let mut sorted = vars.to_vec();
            sorted.sort();
            for h in 0..4 {
                for bits in 0..(1u32 << h) {
                    let after_bits = bits | if p == 0 { 1 << h } else { 0 };
                    let vals_after = self.pattern(&sorted, c, h + 1, after_bits);
                    let g = b.restrict(f, &sorted, &vals_after);
                    if g == FALSE {
                        continue;
                    }
                    let cs = self.column_state(b, c, h, bits);
                    let t = b.and(cs, g);
                    r = b.or(r, t);
                }
            }
        }
        r
    }

    /// Image: positions reachable by one move of player p from `f`.
    pub fn image(&self, b: &mut Bdd, f: Ref, p: usize) -> Ref {
        let mut r = FALSE;
        for c in 0..self.ncols {
            let vars = self.col_vars(c);
            let mut sorted = vars.to_vec();
            sorted.sort();
            for h in 0..4 {
                for bits in 0..(1u32 << h) {
                    let vals = self.pattern(&sorted, c, h, bits);
                    let g = b.restrict(f, &sorted, &vals);
                    if g == FALSE {
                        continue;
                    }
                    let after = bits | if p == 0 { 1 << h } else { 0 };
                    let cs = self.column_state(b, c, h + 1, after);
                    let t = b.and(cs, g);
                    r = b.or(r, t);
                }
            }
        }
        r
    }

    /// Values of the (sorted) variables of column c for a column state.
    fn pattern(&self, sorted: &[u32], c: usize, h: usize, bits: u32) -> Vec<bool> {
        sorted
            .iter()
            .map(|&v| {
                let z = (0..5).find(|&z| self.var(c, z) == v).unwrap();
                if z > h {
                    false
                } else if z == h {
                    true
                } else {
                    bits >> z & 1 == 1
                }
            })
            .collect()
    }
}

/// Result of a symbolic solve.
#[derive(Debug, Clone)]
pub struct LocalSolve {
    /// +1: first player wins, 0: draw, -1: second player wins
    pub value: i32,
    pub layer_positions: Vec<f64>,
    pub layer_nodes: Vec<usize>,
    pub peak_nodes: usize,
}

impl Board {
    /// Cube of a single position given by stones of both players (4x4x4 cells).
    pub fn position_cube(&self, b: &mut Bdd, x: u64, o: u64) -> Ref {
        let mut r = TRUE;
        for c in 0..self.ncols {
            let mut h = 0;
            let mut bits = 0;
            while h < 4 && (x | o) >> (c + 16 * h) & 1 == 1 {
                if x >> (c + 16 * h) & 1 == 1 {
                    bits |= 1 << h;
                }
                h += 1;
            }
            let cs = self.column_state(b, c, h, bits);
            r = b.and(r, cs);
        }
        r
    }

    /// "Player p has a line" restricted to the given lines.
    pub fn has_line_among(&self, b: &mut Bdd, p: usize, lines: &[usize]) -> Ref {
        let mut r = FALSE;
        for &li in lines {
            let mut t = TRUE;
            for &(c, z) in &self.lines[li] {
                let x = self.cell_is(b, c, z, p);
                t = b.and(t, x);
            }
            r = b.or(r, t);
        }
        r
    }

    /// Exact value of a 4x4x4 position by layered symbolic retrograde analysis
    /// over the positions reachable from it. `x`/`o`: stones; the side to move
    /// follows from the stone count. Only lines that are still live for a
    /// player can terminate the game.
    pub fn solve_local(&self, b: &mut Bdd, x: u64, o: u64) -> LocalSolve {
        let geo = crate::board::geo();
        let live = |opp: u64| -> Vec<usize> { (0..geo.lines.len()).filter(|&i| geo.lines[i] & opp == 0).collect() };
        let lines_by_index: Vec<usize> = (0..geo.lines.len()).collect();
        let _ = lines_by_index;
        // map geometry line indices to self.lines (same order for Board::cube)
        let tx = self.has_line_among(b, 0, &live(o));
        let to = self.has_line_among(b, 1, &live(x));
        let n0 = (x | o).count_ones() as usize;
        let empties = 64 - n0;
        let start = self.position_cube(b, x, o);
        // forward pass
        let mut layers = vec![start];
        let mut roots = vec![tx, to, start];
        let mut layer_positions = Vec::new();
        let mut layer_nodes = Vec::new();
        let mut peak = 0;
        for k in 0..empties {
            let stones = n0 + k;
            let cur = *layers.last().unwrap();
            layer_positions.push(b.satcount(cur));
            let sz = b.size(&[cur]);
            layer_nodes.push(sz);
            peak = peak.max(b.size(&roots));
            // the player who placed the last stone: X placed stone number `stones` iff stones odd
            let t = if stones == 0 { FALSE } else if stones % 2 == 1 { roots[0] } else { roots[1] };
            let nt = b.not(t);
            let live_states = b.and(cur, nt);
            let next = self.image(b, live_states, stones % 2);
            layers.push(next);
            roots.push(next);
            if b.needs_gc() {
                b.compact(&mut roots);
                layers = roots[2..].to_vec();
            }
        }
        let last = *layers.last().unwrap();
        layer_positions.push(b.satcount(last));
        layer_nodes.push(b.size(&[last]));
        // backward pass, values from the perspective of the side to move
        let (tx, to) = (roots[0], roots[1]);
        let term_of = |stones: usize| -> Ref {
            if stones == 0 { FALSE } else if stones % 2 == 1 { tx } else { to }
        };
        // at the last layer (full board): terminal = lost, else draw
        let mut win = FALSE;
        let mut draw;
        let mut lost;
        {
            let s = layers[empties];
            let t = term_of(64);
            lost = b.and(s, t);
            let nt = b.not(t);
            draw = b.and(s, nt);
        }
        for k in (0..empties).rev() {
            let stones = n0 + k;
            let s = layers[k];
            let t = term_of(stones);
            let nt = b.not(t);
            let s_live = b.and(s, nt);
            let mover = stones % 2;
            let pre_lost = self.preimage(b, lost, mover);
            let new_win = b.and(pre_lost, s_live);
            let pre_draw = self.preimage(b, draw, mover);
            let nw = b.not(new_win);
            let t1 = b.and(pre_draw, s_live);
            let new_draw = b.and(t1, nw);
            let wd = b.or(new_win, new_draw);
            let nwd = b.not(wd);
            let t2 = b.and(s_live, nwd);
            let t3 = b.and(s, t);
            let new_lost = b.or(t2, t3);
            win = new_win;
            draw = new_draw;
            lost = new_lost;
            peak = peak.max(b.size(&[win, draw, lost]));
            let mut rs = vec![tx, to, win, draw, lost];
            rs.extend_from_slice(&layers[..k]);
            if b.needs_gc() {
                b.compact(&mut rs);
                // re-read compacted roots
                win = rs[2];
                draw = rs[3];
                lost = rs[4];
                for (i, l) in rs[5..].iter().enumerate() {
                    layers[i] = *l;
                }
                // tx/to are needed by term_of; rebuild closures by recursion
                return self.finish_backward(b, rs[0], rs[1], &mut layers, k, n0, win, draw, lost, layer_positions, layer_nodes, peak);
            }
        }
        let side = n0 % 2;
        let v = if win != FALSE { 1 } else if draw != FALSE { 0 } else { -1 };
        LocalSolve { value: if side == 0 { v } else { -v }, layer_positions, layer_nodes, peak_nodes: peak }
    }

    #[allow(clippy::too_many_arguments)]
    fn finish_backward(
        &self,
        b: &mut Bdd,
        tx: Ref,
        to: Ref,
        layers: &mut [Ref],
        k_done: usize,
        n0: usize,
        mut win: Ref,
        mut draw: Ref,
        mut lost: Ref,
        layer_positions: Vec<f64>,
        layer_nodes: Vec<usize>,
        mut peak: usize,
    ) -> LocalSolve {
        let term_of = |stones: usize| -> Ref {
            if stones == 0 { FALSE } else if stones % 2 == 1 { tx } else { to }
        };
        for k in (0..k_done).rev() {
            let stones = n0 + k;
            let s = layers[k];
            let t = term_of(stones);
            let nt = b.not(t);
            let s_live = b.and(s, nt);
            let mover = stones % 2;
            let pre_lost = self.preimage(b, lost, mover);
            let new_win = b.and(pre_lost, s_live);
            let pre_draw = self.preimage(b, draw, mover);
            let nw = b.not(new_win);
            let t1 = b.and(pre_draw, s_live);
            let new_draw = b.and(t1, nw);
            let wd = b.or(new_win, new_draw);
            let nwd = b.not(wd);
            let t2 = b.and(s_live, nwd);
            let t3 = b.and(s, t);
            lost = b.or(t2, t3);
            win = new_win;
            draw = new_draw;
            peak = peak.max(b.size(&[win, draw, lost]));
            if b.needs_gc() {
                let mut rs = vec![tx, to, win, draw, lost];
                rs.extend_from_slice(&layers[..k]);
                b.compact(&mut rs);
                win = rs[2];
                draw = rs[3];
                lost = rs[4];
                for (i, l) in rs[5..].iter().enumerate() {
                    layers[i] = *l;
                }
                return self.finish_backward(b, rs[0], rs[1], layers, k, n0, win, draw, lost, layer_positions, layer_nodes, peak);
            }
        }
        let side = n0 % 2;
        let v = if win != FALSE { 1 } else if draw != FALSE { 0 } else { -1 };
        LocalSolve { value: if side == 0 { v } else { -v }, layer_positions, layer_nodes, peak_nodes: peak }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_solve_matches_brute_force() {
        let order: Vec<usize> = (0..16).collect();
        let board = Board::cube(&order);
        let mut rng = crate::rng::Rng::new(21);
        for i in 0..60 {
            let p = crate::positions::random_position(&mut rng, 50 + (i % 8));
            let mut b = Bdd::new(board.nvars(), 22, 18);
            let r = board.solve_local(&mut b, p.stones[0], p.stones[1]);
            assert_eq!(r.value, crate::solver::brute_force(&p), "{}", p.to_string_board());
        }
    }
}
