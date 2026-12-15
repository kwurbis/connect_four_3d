//! Idea 47: cheap play to the middle game, then exact value. Both sides play
//! a cheap policy (tactics: win, block, never directly below an opponent
//! threat; otherwise the solver's move score with a little noise) until K
//! stones; the position is then solved exactly (X wins / draw / O wins).
//! X's policy varies:
//!   order  : the solver's move score (same as O)
//!   parity : move score + a bonus for new X threats on X's good rows
//!            (heights 1 and 3, where zugzwang favours X) and a malus for
//!            new X threats on heights 2 and 4
//!   zlaw   : move score + a bonus if the static zugzwang game (idea 26)
//!            predicts an X win after the move
//! Usage: neutral POLICY K GAMES SEED LIMIT
use c43d::board::{has_line, threat_cells, Pos};
use c43d::ntt::{KeyMode, NormTT};
use c43d::rng::Rng;
use c43d::solver::{move_score, solve_parallel, Config};

const GOOD_X: u64 = 0x0000_FFFF_0000_FFFF;

fn pick(p: &Pos, rng: &mut Rng, policy: &str) -> Option<usize> {
    let me = p.side();
    let pl = p.playable();
    if p.threats[me] & pl != 0 {
        return Some((p.threats[me] & pl).trailing_zeros() as usize);
    }
    let block = p.threats[me ^ 1] & pl;
    if block != 0 {
        return Some(block.trailing_zeros() as usize);
    }
    let mut cand = pl & !(p.threats[me ^ 1] >> 16);
    if cand == 0 {
        cand = pl;
    }
    let mut sc: Vec<(i64, usize)> = Vec::new();
    while cand != 0 {
        let c = cand.trailing_zeros() as usize;
        cand &= cand - 1;
        let mut s = move_score(p, c, pl) as i64;
        if me == 0 && policy != "order" {
            let own = p.stones[0] | (1u64 << c);
            let occ = p.occ() | (1u64 << c);
            let new = threat_cells(own) & !occ & !p.threats[0];
            if policy == "parity" {
                s += 400 * (new & GOOD_X).count_ones() as i64 - 400 * (new & !GOOD_X).count_ones() as i64;
            } else if policy == "zlaw" {
                if c412(p, c) {
                    s += 400;
                }
            }
        }
        sc.push((s, c));
    }
    sc.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    // a little noise: the best move half of the time, else one of the best 3
    let k = if rng.next() % 2 == 0 { 0 } else { (rng.next() % sc.len().min(3) as u64) as usize };
    Some(sc[k].1)
}

fn c412(p: &Pos, c: usize) -> bool {
    c43d::zlaw::predict_x_wins(&p.play(c)) == Some(true)
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let policy = a[1].clone();
    let k: u32 = a[2].parse().unwrap();
    let games: usize = a[3].parse().unwrap();
    let mut rng = Rng::new(a[4].parse().unwrap());
    let limit: u64 = a[5].parse().unwrap();
    let full = Config { attacker: 0, pairing: true, oddthreat: true, oddthreat2: true, xae: true, aftereven: true, twothreats: true, vcf_or: 4, vcf_sib: true, prefetch: true, node_limit: limit, ..Default::default() };
    for g in 0..games {
        let mut p = Pos::from_moves("").unwrap();
        let mut s = String::new();
        let mut early = None;
        while p.moves < k {
            let c = pick(&p, &mut rng, &policy).unwrap();
            let me = p.side();
            s.push(std::char::from_digit((c % 16) as u32, 16).unwrap());
            p = p.play(c);
            if has_line(p.stones[me]) {
                early = Some(me);
                break;
            }
        }
        if let Some(w) = early {
            println!("{policy} {k} {g} {s} early-{} {}", if w == 0 { "X" } else { "O" }, p.moves);
            continue;
        }
        let tt = NormTT::new(256 << 20, KeyMode::Tempo);
        let (rx, sx) = solve_parallel(&tt, full, &p, 1, 64, None);
        let (res, n) = match rx {
            Some(true) => ("X".to_string(), sx.nodes),
            Some(false) => {
                let mut c1 = full;
                c1.attacker = 1;
                let t1 = NormTT::new(256 << 20, KeyMode::Tempo);
                let (ro, so) = solve_parallel(&t1, c1, &p, 1, 64, None);
                (match ro { Some(true) => "O", Some(false) => "draw", None => "not-X" }.to_string(), sx.nodes + so.nodes)
            }
            None => ("open".to_string(), sx.nodes),
        };
        println!("{policy} {k} {g} {s} {res} {n}");
    }
}
