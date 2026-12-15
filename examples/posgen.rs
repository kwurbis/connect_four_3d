//! Random test positions (idea 44 validation): no-blunder games after START
//! to N stones, X to move, nothing immediate; prints the move strings of the
//! positions the depth-first solver shows to be X wins with a node count in
//! [MIN, MAX].
//! Usage: posgen START N COUNT SEED MIN MAX
use c43d::board::Pos;
use c43d::ntt::{KeyMode, NormTT};
use c43d::rng::Rng;
use c43d::solver::{solve_parallel, Config};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let start = a[1].clone();
    let n: u32 = a[2].parse().unwrap();
    let count: usize = a[3].parse().unwrap();
    let mut rng = Rng::new(a[4].parse().unwrap());
    let (lo, hi): (u64, u64) = (a[5].parse().unwrap(), a[6].parse().unwrap());
    let mut cfg = Config { attacker: 0, pairing: true, oddthreat: true, oddthreat2: true, xae: true, aftereven: true, twothreats: true, vcf_or: 4, vcf_sib: true, prefetch: true, ..Default::default() };
    cfg.node_limit = hi;
    let mut found = 0;
    for _ in 0..count * 200 {
        if found >= count {
            break;
        }
        let mut p = Pos::from_moves(&start).unwrap();
        let mut s = start.clone();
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
            let cell = cand.trailing_zeros() as usize;
            s.push(std::char::from_digit((cell % 16) as u32, 16).unwrap());
            p = p.play(cell);
        }
        if !ok || p.side() != 0 || (p.threats[0] | p.threats[1]) & p.playable() != 0 {
            continue;
        }
        let tt = NormTT::new(256 << 20, KeyMode::Tempo);
        let (r, st) = solve_parallel(&tt, cfg, &p, 1, 64, None);
        if r == Some(true) && st.nodes >= lo && st.nodes <= hi {
            println!("{s} {}", st.nodes);
            found += 1;
        }
    }
}
