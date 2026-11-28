//! Compares the region certificates of the "Invarianten" package (SAT over
//! region strategies of 1–2 columns: "Red = X does not win") with the static
//! rules of this solver on the package's 865 solved positions, and checks the
//! package's values with this solver.
//!
//! Input lines: <64 chars .RG, cell = x + 4y + 16z> <value for Red to move: 1, 0, -1> <d0k2> <d2k2>
//! Run: cargo run --release --example inv_compare -- rows.txt

use c43d::ntt::{KeyMode, NormTT};
use c43d::solver::{pairing_ae_refutes, Config, Solver};

fn main() {
    let path = std::env::args().nth(1).unwrap();
    let full = Config { attacker: 0, pairing: true, oddthreat: true, oddthreat2: true, xae: true, aftereven: true, twothreats: true, vcf_or: 4, vcf_sib: true, ..Default::default() };
    let (mut n, mut agree, mut nonwin) = (0, 0, 0);
    // [theirs depth 0, ours depth 0, both, ours depth 2, theirs depth 2, both depth 2]
    let mut c = [0u32; 6];
    for line in std::fs::read_to_string(path).unwrap().lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        let (mut x, mut o) = (0u64, 0u64);
        for (i, ch) in f[0].chars().enumerate() {
            match ch {
                'R' => x |= 1 << i,
                'G' => o |= 1 << i,
                _ => {}
            }
        }
        let p = c43d::board::Pos::from_stones(x, o);
        assert_eq!(p.side(), 0);
        let value: i32 = f[1].parse().unwrap();
        let (t0, t2) = (f[2] == "1", f[3] == "1");
        let tt = NormTT::new(256 << 20, KeyMode::Tempo);
        let r = Solver::new(&tt, full).solve(&p).unwrap();
        n += 1;
        if r == (value == 1) {
            agree += 1;
        }
        if value == 1 {
            continue;
        }
        nonwin += 1;
        // ours at depth 0: the pairing rule with aftereven (O refutes X)
        let o0 = pairing_ae_refutes(&p, 0);
        // ours at depth 2: every X move has an O reply after which O wins at once or the rule fires
        let mut o2 = o0;
        if !o0 {
            o2 = true;
            let pl = p.playable();
            let mut m = pl;
            while m != 0 {
                let a = m.trailing_zeros() as usize;
                m &= m - 1;
                if p.threats[0] >> a & 1 == 1 {
                    o2 = false;
                    break;
                }
                let q = p.play(a);
                let mut ok = false;
                let mut mm = q.playable();
                while mm != 0 {
                    let b = mm.trailing_zeros() as usize;
                    mm &= mm - 1;
                    if q.threats[1] >> b & 1 == 1 {
                        ok = true;
                        break;
                    }
                    if pairing_ae_refutes(&q.play(b), 0) {
                        ok = true;
                        break;
                    }
                }
                if !ok {
                    o2 = false;
                    break;
                }
            }
        }
        c[0] += t0 as u32;
        c[1] += o0 as u32;
        c[2] += (t0 && o0) as u32;
        c[3] += o2 as u32;
        c[4] += t2 as u32;
        c[5] += (t2 && o2) as u32;
    }
    println!("{n} positions; this solver agrees with the package's values on {agree}");
    println!("{nonwin} positions where Red (X) does not win:");
    println!("  depth 0: package certificate {}, this solver's pairing rule {}, both {}", c[0], c[1], c[2]);
    println!("  depth 2: package {}, this solver {}, both {}", c[4], c[3], c[5]);
}
