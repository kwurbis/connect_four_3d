//! Proof-move data for a learned X policy: proves random positions (X to
//! move) with df-pn and writes `x o proof_move previous_move` for every
//! X-to-move node of each proof.
//! `cargo run --release --example policy_data -- <stones> <count> <seed> <out>`
use c43d::dfpn::Dfpn;
use c43d::ntt::{KeyMode, NormTT};
use c43d::solver::Config;
use std::io::Write;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let stones: u32 = a[1].parse().unwrap();
    let count: usize = a[2].parse().unwrap();
    let mut rng = c43d::rng::Rng::new(a[3].parse().unwrap());
    let mut out = std::fs::File::create(&a[4]).unwrap();
    let cfg = Config { attacker: 0, pairing: true, oddthreat: true, oddthreat2: true, xae: true, aftereven: true, twothreats: true, ..Default::default() };
    let (mut proofs, mut tried) = (0, 0);
    while proofs < count {
        let p = c43d::positions::random_position(&mut rng, stones);
        if p.side() != 0 {
            continue;
        }
        tried += 1;
        let tt = NormTT::new(1 << 26, KeyMode::Tempo);
        let mut d = Dfpn::new(cfg, 1 << 26, &tt);
        d.probe = 1024;
        d.eps = 2.0;
        d.mobility = true;
        d.node_limit = 200_000_000;
        if d.solve(&p) != Some(true) {
            continue;
        }
        d.proof_size(&p);
        if d.proof_moves.len() < 5 {
            continue;
        }
        proofs += 1;
        for (x, o, c, l) in &d.proof_moves {
            writeln!(out, "{x:016x} {o:016x} {c} {l}").unwrap();
        }
        eprintln!("proof {proofs}/{tried}: {} OR nodes, {} nodes", d.proof_moves.len(), d.nodes + d.dfs_nodes);
    }
}
