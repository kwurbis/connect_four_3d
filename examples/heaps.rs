//! Idea 40 (second part): what the "heap of pieces" / commutation structure
//! of gravity moves is worth.
//!
//! (a) Transpositions: a plain alpha-beta search without table (the "dumb"
//!     solver of idea 38) visits the same board many times through commuting
//!     moves. We count nodes and distinct boards; the ratio is what any
//!     commutation-aware method (table, normal forms) could save at most.
//! (b) Independence: moves commute *strategically* only when they touch
//!     unrelated parts of the board. Columns are linked when one live line
//!     (not blocked for both players, with an empty cell) has empty cells in
//!     both. If the open columns split into several components, the position
//!     is a sum of independent games (combinatorial game theory), coupled only
//!     by tempo. We count how often that happens.
//!
//! Usage: heaps START GAMES SEED LIMIT STONES...
use c43d::board::{geo, Pos};
use c43d::rng::Rng;
use std::collections::HashSet;

fn playable(occ: u64) -> u64 {
    !occ & ((occ << 16) | 0xFFFF)
}

fn threats(own: u64, opp: u64) -> u64 {
    let mut t = 0;
    for &l in &geo().lines {
        if l & opp == 0 && (l & own).count_ones() == 3 {
            t |= l & !own;
        }
    }
    t
}

struct Dumb {
    nodes: u64,
    limit: u64,
    seen: HashSet<[u64; 2]>,
    /// commutation rule: X may not play c below index a (its previous move)
    /// when (a, O's b, c) could be reordered to (c, b, a)
    commute: bool,
    /// apply the rule only when O's move in between was not a forced block
    unforced_only: bool,
}

impl Dumb {
    fn search(&mut self, st: [u64; 2], hist: [usize; 2]) -> bool {
        // hist = [cell two plies back, cell one ply back] (64 = none)
        self.nodes += 1;
        if self.nodes > self.limit {
            return false;
        }
        if !self.commute {
            self.seen.insert(st);
        }
        let occ = st[0] | st[1];
        let me = (occ.count_ones() & 1) as usize;
        let pl = playable(occ);
        if pl == 0 {
            return false;
        }
        if threats(st[me], st[me ^ 1]) & pl != 0 {
            return me == 0;
        }
        let to = threats(st[me ^ 1], st[me]) & !occ;
        let top = to & pl;
        let lose = me == 1;
        let mut moves = if top != 0 {
            if top.count_ones() >= 2 {
                return lose;
            }
            top
        } else {
            pl
        };
        moves &= !(to >> 16);
        if self.commute && me == 0 && top == 0 && hist[0] < 64 && (hist[1] < 128 || !self.unforced_only) {
            let (a, b) = (hist[0], hist[1] & 63);
            if b != a + 16 {
                // only cells c > a stay (c < a would be the swapped order)
                let keep = if a == 63 { 0 } else { !0u64 << (a + 1) };
                moves &= keep;
            }
        }
        const ORDER: [usize; 16] = [5, 6, 9, 10, 1, 2, 4, 7, 8, 11, 13, 14, 0, 3, 12, 15];
        let want = me == 0;
        for &c in &ORDER {
            let col = moves & (0x0001_0001_0001_0001u64 << c);
            if col == 0 {
                continue;
            }
            let mut ns = st;
            ns[me] |= col;
            let cell = col.trailing_zeros() as usize;
            let tag = if me == 1 && top != 0 { 128 } else { 0 };
            if self.search(ns, [if hist[1] == 64 { 64 } else { hist[1] & 63 }, cell | tag]) == want {
                return want;
            }
        }
        !want
    }
}

/// Components of open columns linked by live lines; returns component sizes.
fn components(st: [u64; 2]) -> Vec<usize> {
    let occ = st[0] | st[1];
    let mut parent: Vec<usize> = (0..16).collect();
    fn find(p: &mut Vec<usize>, x: usize) -> usize {
        let mut r = x;
        while p[r] != r {
            r = p[r];
        }
        let mut y = x;
        while p[y] != r {
            let n = p[y];
            p[y] = r;
            y = n;
        }
        r
    }
    for &l in &geo().lines {
        let live = (l & st[0] == 0 || l & st[1] == 0) && l & !occ != 0;
        if !live {
            continue;
        }
        let mut first = None;
        let mut e = l & !occ;
        while e != 0 {
            let c = (e.trailing_zeros() % 16) as usize;
            e &= e - 1;
            match first {
                None => first = Some(c),
                Some(f) => {
                    let (a, b) = (find(&mut parent, f), find(&mut parent, c));
                    parent[a] = b;
                }
            }
        }
    }
    let mut size = [0usize; 16];
    for c in 0..16 {
        let colmask = 0x0001_0001_0001_0001u64 << c;
        if colmask & !occ != 0 {
            let r = find(&mut parent, c);
            size[r] += 1;
        }
    }
    let mut v: Vec<usize> = size.iter().copied().filter(|&s| s > 0).collect();
    v.sort_by(|a, b| b.cmp(a));
    v
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let start = args.get(1).cloned().unwrap_or("0fc3484b7".into());
    let games: usize = args.get(2).map_or(40, |s| s.parse().unwrap());
    let seed: u64 = args.get(3).map_or(1, |s| s.parse().unwrap());
    let limit: u64 = args.get(4).map_or(20_000_000, |s| s.parse().unwrap());
    let stones: Vec<u32> = args[5..].iter().map(|s| s.parse().unwrap()).collect();
    let mut rng = Rng::new(seed);
    println!("stones  positions  nodes/distinct(geo-mean, max)  split>=2(%)  mean-components  largest-part(mean cols)  open-cols(mean)");
    for &n in &stones {
        let (mut k, mut tries) = (0, 0);
        let (mut lr, mut maxr) = (0f64, 0f64);
        let (mut split, mut comps, mut largest, mut open) = (0, 0f64, 0f64, 0f64);
        let mut solved = 0;
        let (mut xwins, mut kept, mut lsave, mut owins, mut lsave_o) = (0, 0, 0f64, 0, 0f64);
        while k < games && tries < games * 50 {
            tries += 1;
            let mut p = Pos::from_moves(&start).unwrap();
            let mut ok = true;
            while p.moves < n {
                let pl = p.playable();
                let me = p.side();
                if p.threats[me] & pl != 0 {
                    ok = false;
                    break;
                }
                let top = p.threats[me ^ 1] & pl;
                let mut cand = if top != 0 { top } else { pl & !(p.threats[me ^ 1] >> 16) };
                if cand == 0 {
                    ok = false;
                    break;
                }
                let r = (rng.next() % cand.count_ones() as u64) as usize;
                for _ in 0..r {
                    cand &= cand - 1;
                }
                p = p.play(cand.trailing_zeros() as usize);
            }
            if !ok || p.side() != 0 || (p.threats[0] | p.threats[1]) & p.playable() != 0 {
                continue;
            }
            k += 1;
            let cs = components(p.stones);
            if cs.len() >= 2 {
                split += 1;
            }
            comps += cs.len() as f64;
            largest += cs[0] as f64;
            open += cs.iter().sum::<usize>() as f64;
            let mut d = Dumb { nodes: 0, limit, seen: HashSet::new(), commute: false, unforced_only: false };
            let full = d.search(p.stones, [64, 64]);
            if d.nodes <= limit {
                solved += 1;
                let r = d.nodes as f64 / d.seen.len() as f64;
                lr += r.ln();
                maxr = maxr.max(r);
                let mut e = Dumb { nodes: 0, limit, seen: HashSet::new(), commute: true, unforced_only: std::env::var("UNFORCED").is_ok() };
                let restricted = e.search(p.stones, [64, 64]);
                if full {
                    xwins += 1;
                    if restricted {
                        kept += 1;
                        lsave += (d.nodes as f64 / e.nodes as f64).ln();
                    }
                } else {
                    assert!(!restricted, "restricted search claims a win the full search denies");
                    lsave_o += (d.nodes as f64 / e.nodes as f64).ln();
                    owins += 1;
                }
            }
        }
        let kk = k.max(1) as f64;
        println!(
            "        commute rule: X-wins {xwins}, proof kept {kept}, node saving on kept {:.2}x; O-holds {owins}, node saving {:.2}x",
            (lsave / kept.max(1) as f64).exp(),
            (lsave_o / owins.max(1) as f64).exp()
        );
        println!(
            "{n:>6}  {k:>9}  {:>10.2} {:>8.1} ({solved} solved)  {:>10.0}  {:>15.2}  {:>23.1}  {:>15.1}",
            (lr / solved.max(1) as f64).exp(),
            maxr,
            100.0 * split as f64 / kk,
            comps / kk,
            largest / kk,
            open / kk
        );
    }
}
