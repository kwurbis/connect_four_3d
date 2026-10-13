use c43d::board::Pos;
use c43d::positions::random_game;
use c43d::rng::Rng;
use c43d::solver::{Config, Solver};
use c43d::tt::{PaperTT, Replace};
use std::collections::HashMap;
use std::io::Write;
use std::time::{Duration, Instant};

struct Args {
    pos: Vec<String>,
    opts: HashMap<String, String>,
}

fn parse_args() -> (String, Args) {
    let mut it = std::env::args().skip(1);
    let cmd = it.next().unwrap_or_else(|| "help".into());
    let mut pos = Vec::new();
    let mut opts = HashMap::new();
    let rest: Vec<String> = it.collect();
    let mut i = 0;
    while i < rest.len() {
        if let Some(k) = rest[i].strip_prefix("--") {
            if i + 1 < rest.len() && !rest[i + 1].starts_with("--") {
                opts.insert(k.to_string(), rest[i + 1].clone());
                i += 2;
            } else {
                opts.insert(k.to_string(), "1".into());
                i += 1;
            }
        } else {
            pos.push(rest[i].clone());
            i += 1;
        }
    }
    (cmd, Args { pos, opts })
}

impl Args {
    fn get<T: std::str::FromStr>(&self, k: &str, d: T) -> T {
        self.opts.get(k).map(|v| v.parse().ok().expect("bad option value")).unwrap_or(d)
    }
    fn flag(&self, k: &str) -> bool {
        self.opts.contains_key(k)
    }
}

fn main() {
    let (cmd, a) = parse_args();
    match cmd.as_str() {
        "gen" => generate(&a),
        "bench" => bench(&a),
        "solve" => solve(&a),
        "line" => line(&a),
        _ => eprintln!(
            "usage:\n  c43d gen [--dir data] [--from 63] [--to 20] [--count 1000] [--seed 1]\n  \
             c43d bench [--dir data] [--from 63] [--to 20] [--limit 600] [--tt-mb 1024] [--replace twobig] [--claimeven]\n  \
             c43d solve <moves> [--tt-mb 4096]"
        ),
    }
}

fn generate(a: &Args) {
    let dir: String = a.get("dir", "data".to_string());
    let from: u32 = a.get("from", 63);
    let to: u32 = a.get("to", 20);
    let count: usize = a.get("count", 1000);
    let seed: u64 = a.get("seed", 1);
    std::fs::create_dir_all(&dir).unwrap();
    for d in (to..=from).rev() {
        let mut rng = Rng::new(seed * 1000 + d as u64);
        let mut f = std::fs::File::create(format!("{dir}/d{d:02}.txt")).unwrap();
        for _ in 0..count {
            writeln!(f, "{}", random_game(&mut rng, d).1).unwrap();
        }
    }
}

fn load(dir: &str, d: u32) -> Vec<Pos> {
    std::fs::read_to_string(format!("{dir}/d{d:02}.txt"))
        .unwrap()
        .lines()
        .map(|l| Pos::from_moves(l).unwrap())
        .collect()
}

fn make_table(a: &Args, mb: usize) -> Box<dyn c43d::solver::Table> {
    use c43d::ntt::{KeyMode, NormTT};
    let table: String = a.get("table", "paper".to_string());
    match table.as_str() {
        "paper" => Box::new(PaperTT::new(mb << 20, a.get("replace", Replace::TwoBig))),
        "plain" => Box::new(NormTT::new(mb << 20, KeyMode::Plain)),
        "norm" => Box::new(NormTT::new(mb << 20, KeyMode::Normalized)),
        t => panic!("unknown table {t}"),
    }
}

fn config(a: &Args, attacker: usize) -> Config {
    Config { attacker, claimeven: a.flag("claimeven"), pairing: a.flag("pairing"), ..Default::default() }
}

fn bench(a: &Args) {
    let dir: String = a.get("dir", "data".to_string());
    let from: u32 = a.get("from", 63);
    let to: u32 = a.get("to", 20);
    let limit: f64 = a.get("limit", 600.0);
    let mb: usize = a.get("tt-mb", 1024);
    let cfg = config(a, 0);
    let max_count: usize = a.get("count", usize::MAX);
    println!("difficulty,solved,total,time_s,nodes,ns_per_node,tt_queries,tt_hits,hit_ratio,x_wins");
    for d in (to..=from).rev() {
        let start = Instant::now();
        // table allocation/initialisation is part of the measured time
        let tt = make_table(a, mb);
        let positions = load(&dir, d);
        let positions = &positions[..positions.len().min(max_count)];
        let mut s = Solver::new(&*tt, cfg);
        s.deadline = Some(start + Duration::from_secs_f64(limit));
        let mut solved = 0;
        let mut wins = 0;
        for p in positions {
            match s.solve(p) {
                Some(r) => {
                    solved += 1;
                    wins += r as u32;
                }
                None => break,
            }
        }
        let t = start.elapsed().as_secs_f64();
        let st = s.stats;
        println!(
            "{d},{solved},{},{t:.3},{},{:.1},{},{},{:.4},{wins}",
            positions.len(),
            st.nodes,
            t * 1e9 / st.nodes.max(1) as f64,
            st.tt_queries,
            st.tt_hits,
            st.tt_hits as f64 / st.tt_queries.max(1) as f64
        );
        if a.flag("verbose") {
            for k in 0..2 {
                let cut = st.expanded[k] - st.no_cut[k];
                eprintln!(
                    "  {}: expanded {} cut {} ({:.1}%) avg cut index {:.3}",
                    ["attacker", "defender"][k],
                    st.expanded[k],
                    cut,
                    100.0 * cut as f64 / st.expanded[k].max(1) as f64,
                    st.cut_index_sum[k] as f64 / cut.max(1) as f64
                );
            }
        }
        std::io::stdout().flush().unwrap();
        if solved < positions.len() {
            break;
        }
    }
}

fn solve(a: &Args) {
    let moves = a.pos.first().cloned().unwrap_or_default();
    let pos = Pos::from_moves(&moves).unwrap();
    println!("{}", pos.to_string_board());
    let mb: usize = a.get("tt-mb", 4096);
    for attacker in [0, 1] {
        let tt = make_table(a, mb);
        let cfg = config(a, attacker);
        let mut s = Solver::new(&*tt, cfg);
        let t = Instant::now();
        let r = s.solve(&pos).unwrap();
        println!(
            "{} wins: {r}  ({} nodes, {:.2}s)",
            ["X (first)", "O (second)"][attacker],
            s.stats.nodes,
            t.elapsed().as_secs_f64()
        );
        if r {
            break;
        }
    }
}

/// Extends a move prefix greedily (by the move-ordering heuristic, respecting
/// forced moves) and solves the positions along the line from deep to shallow.
fn line(a: &Args) {
    use c43d::solver::move_score;
    let prefix = a.pos.first().cloned().unwrap_or_default();
    let upto: u32 = a.get("upto", 30);
    let down: u32 = a.get("down", 9);
    let limit: f64 = a.get("limit", 600.0);
    let mb: usize = a.get("tt-mb", 2048);
    let mut pos = Pos::from_moves(&prefix).unwrap();
    let mut moves = prefix.clone();
    let mut line = vec![(pos, moves.clone())];
    while pos.moves < upto {
        let pl = pos.playable();
        let me = pos.side();
        let forced = pos.threats[me ^ 1] & pl;
        let cand = if forced != 0 { forced } else { pl & !(pos.threats[me ^ 1] >> 16) };
        let cand = if cand == 0 { pl } else { cand };
        let best = (0..64).filter(|&i| cand >> i & 1 == 1).max_by_key(|&i| (move_score(&pos, i, pl), std::cmp::Reverse(i))).unwrap();
        if pos.is_winning_cell(best) { break; }
        moves.push(char::from_digit((best & 15) as u32, 16).unwrap());
        pos = pos.play(best);
        line.push((pos, moves.clone()));
    }
    let cfg = config(a, a.get("attacker", 0));
    println!("stones,moves,result,nodes,time_s");
    for (p, m) in line.iter().rev() {
        if p.moves < down { break; }
        let tt = make_table(a, mb);
        let mut s = Solver::new(&*tt, cfg);
        let t = Instant::now();
        s.deadline = Some(t + Duration::from_secs_f64(limit));
        let r = s.solve(p);
        println!("{},{m},{:?},{},{:.2}", p.moves, r, s.stats.nodes, t.elapsed().as_secs_f64());
        std::io::stdout().flush().unwrap();
        if r.is_none() { break; }
    }
}
