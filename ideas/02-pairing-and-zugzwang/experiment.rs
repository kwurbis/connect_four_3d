//! Coverage of the static follow-up rules.
//!
//! For random positions with X to move where X cannot win (solver ground
//! truth), which fraction is settled *statically* by each rule? And for
//! positions with O to move where X wins, how often does the odd-threat
//! zugzwang rule see it?
//!
//! Run: cargo run --release --example pairing

use c43d::ntt::{KeyMode, NormTT};
use c43d::positions::random_position;
use c43d::rng::Rng;
use c43d::solver::{claimeven_refutes, odd_threat2_wins, odd_threat_wins, pairing_ae_refutes, pairing_refutes, Config, Solver};

fn main() {
    let mut rng = Rng::new(8);
    let tt = NormTT::new(1 << 31, KeyMode::Tempo);
    let cfg = Config { attacker: 0, pairing: true, oddthreat: true, oddthreat2: true, xae: true, aftereven: true, ..Default::default() };
    println!("stones,x_to_move_nowin,claimeven,pairing,pairing+aftereven,o_to_move_xwins,oddthreat,oddthreat2,oddthreat2+aftereven");
    for d in (28..=52).step_by(4) {
        let (mut nowin, mut ce, mut pr, mut ae) = (0, 0, 0, 0);
        let (mut xwins, mut ot, mut ot2, mut ot2ae) = (0, 0, 0, 0);
        let mut tries = 0;
        while (nowin < 300 || xwins < 300) && tries < 2500 {
            tries += 1;
            // even d: X to move; odd: O to move
            let dd = d + (tries % 2) as u32;
            let p = random_position(&mut rng, dd);
            let mut s = Solver::new(&tt, cfg);
            s.deadline = Some(std::time::Instant::now() + std::time::Duration::from_secs(2));
            let Some(r) = s.solve(&p) else { continue };
            if p.side() == 0 && !r && nowin < 300 {
                nowin += 1;
                ce += claimeven_refutes(&p, 0) as u32;
                pr += pairing_refutes(&p, 0) as u32;
                ae += pairing_ae_refutes(&p, 0) as u32;
            }
            if p.side() == 1 && r && xwins < 300 {
                xwins += 1;
                ot += odd_threat_wins(&p) as u32;
                ot2 += odd_threat2_wins(&p, false) as u32;
                ot2ae += odd_threat2_wins(&p, true) as u32;
            }
        }
        println!("{d},{nowin},{ce},{pr},{ae},{xwins},{ot},{ot2},{ot2ae}");
    }
}
