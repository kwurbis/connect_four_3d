//! Reads a df-pn dump (`c43d dfpn ... --dump file`: `x o moves result work`)
//! and writes one CSV row per line: side to move, `dfpn::pn_features`,
//! result (1 = attacker wins) and work.
use c43d::board::Pos;
use c43d::dfpn::pn_features;

fn main() {
    let path = std::env::args().nth(1).expect("dump file");
    println!("side,moves,cand,tx_good,tx_bad,to_good,to_bad,tx_above,to_above,lx1,lx2,lo1,lo2,result,work");
    for l in std::fs::read_to_string(path).unwrap().lines() {
        let f: Vec<&str> = l.split_whitespace().collect();
        let x = u64::from_str_radix(f[0], 16).unwrap();
        let o = u64::from_str_radix(f[1], 16).unwrap();
        let p = Pos::from_stones(x, o);
        let s: Vec<String> = pn_features(&p).iter().map(|a| format!("{a}")).collect();
        println!("{},{},{},{}", p.side(), s.join(","), f[3], f[4]);
    }
}
