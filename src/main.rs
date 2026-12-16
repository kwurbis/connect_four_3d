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

/// The column key uses `pdep`/`pext` when the build has BMI2 and a lookup
/// table otherwise, which costs about 2x in total run time. The table build is
/// only wanted on Zen 1 / Zen 2, where those instructions are microcoded; on
/// every other CPU that reports BMI2 it is a mistake worth shouting about,
/// because the node counts are identical and nothing else shows it.
fn warn_if_bmi2_disabled() {
    #[cfg(target_arch = "x86_64")]
    if !cfg!(target_feature = "bmi2") && std::arch::is_x86_feature_detected!("bmi2") && std::env::var_os("C43D_NO_BMI2_WARN").is_none() {
        eprintln!(
            "warning: this CPU has BMI2 but the binary was built without it, which is about 2x slower.\n\
             \x20        Rebuild with `cargo build --release` (no `-C target-feature=-bmi2`).\n\
             \x20        Keep the no-BMI2 build only on Zen 1 / Zen 2 (Ryzen 1000-3000), where\n\
             \x20        pdep/pext are microcoded; set C43D_NO_BMI2_WARN=1 to silence this."
        );
    }
}

fn main() {
    warn_if_bmi2_disabled();
    let (cmd, a) = parse_args();
    match cmd.as_str() {
        "gen" => generate(&a),
        "bench" => bench(&a),
        "solve" => solve(&a),
        "line" => line(&a),
        "harvest" => harvest(&a),
        "driver" => driver(&a),
        "suite" => suite(&a),
        "dfpn" => dfpn(&a),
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
        "tempo" => {
            let mut t = NormTT::new(mb << 20, KeyMode::Tempo);
            t.sym_max = a.get("sym-max", 24);
            t.plain_from = a.get("plain-from", 65);
            Box::new(t)
        }
        t => panic!("unknown table {t}"),
    }
}

fn config(a: &Args, attacker: usize) -> Config {
    Config { attacker, claimeven: a.flag("claimeven"), pairing: a.flag("pairing"), oddthreat: a.flag("oddthreat"), parity_order: a.flag("parity"), pairing2: a.get("pairing2", 0), tt_max_moves: a.get("tt-max", 64), aftereven: a.flag("aftereven"), es: a.flag("es"), maker_breaker: a.flag("maker-breaker"), oddthreat2: a.flag("oddthreat2"), xae: a.flag("xae"), pass_prune: a.flag("passes"), twothreats: a.flag("twothreats"), probe_moves: a.get("probe", 0), probe_budget: a.get("probe-budget", 4096), allis_max_moves: a.get("allis", 0), etc_max_moves: a.get("etc", 0), rules_max_moves: a.get("rules-max", 64), rules_min_moves: a.get("rules-min", 0), policy: a.flag("policy"), defender_limit: a.get("defender-limit", 0), prefetch: !a.flag("no-prefetch"), killer: a.flag("killer"), vcf: a.get("vcf", 0), vcf_min: a.get("vcf-min", 0), vcf_or: a.get("vcf-or", 0), vcf_sib: a.flag("vcf-sib"), pat_leaves: a.flag("pattern-leaves"), pat_rules_all: a.flag("pattern-rules-all"), pat_max: a.get("pattern-max", 64), zlaw_order: a.get("zlaw-order", 0), zlaw_min: a.get("zlaw-min", 36), pairs_o: a.flag("pairs-o"), allis_o_max: a.get("allis-o", 0), late_allis: a.get("late-allis", 0), static_min: a.get("static-min", 0), static_budget: a.get("static-budget", 2000), static_strict: !a.flag("half-static"), narrow: a.get("narrow", 0), interleave: a.get("interleave", 0), windist: a.get("windist", 0), dist_order: a.get("dist-order", 0), def_block: a.get("def-block", 0), order_plies: a.get("order-plies", u32::MAX), ..Default::default() }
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
            eprintln!("  oddthreat hits {}  pairs-o hits {}  es hits {}  allis hits {}  etc hits {}", st.oddthreat_hits, st.pairs_o_hits, st.es_hits, st.allis_hits, st.etc_hits);
            eprintln!("  pairing hits {}  attacker fail-node work histogram (log2): {:?}", st.pairing_hits, &st.fail_work[..32]);
            eprintln!("  vcf searches {}  found {}  defender moves refuted {}", st.vcf[0], st.vcf[1], st.vcf[2]);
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
        let t = Instant::now();
        let threads: usize = a.get("threads", 1);
        let (r, st) = c43d::solver::solve_parallel(&*tt, cfg, &pos, threads, a.get("busy-depth", 64), None);
        let r = r.unwrap();
        println!(
            "{} wins: {r}  ({} nodes, {:.2}s)",
            ["X (first)", "O (second)"][attacker],
            st.nodes,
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
        let t = Instant::now();
        let threads: usize = a.get("threads", 1);
        let (r, st) = c43d::solver::solve_parallel(&*tt, cfg, p, threads, a.get("busy-depth", 64), Some(t + Duration::from_secs_f64(limit)));
        println!("{},{m},{:?},{},{:.2}", p.moves, r, st.nodes, t.elapsed().as_secs_f64());
        std::io::stdout().flush().unwrap();
        if r.is_none() { break; }
    }
}

/// Collects random positions whose single-thread solve time lies in [min, max] seconds.
fn harvest(a: &Args) {
    let d: u32 = a.get("stones", 20);
    let want: usize = a.get("count", 10);
    let (tmin, tmax): (f64, f64) = (a.get("min", 5.0), a.get("max", 60.0));
    let mut rng = Rng::new(a.get("seed", 42));
    let mut found = 0;
    while found < want {
        let (p, m) = random_game(&mut rng, d);
        let tt = make_table(a, a.get("tt-mb", 2048));
        let mut s = Solver::new(&*tt, config(a, 0));
        let t = Instant::now();
        s.deadline = Some(t + Duration::from_secs_f64(tmax));
        let r = s.solve(&p);
        let el = t.elapsed().as_secs_f64();
        if let Some(r) = r {
            if el >= tmin {
                println!("{m} {r} {el:.1}");
                std::io::stdout().flush().unwrap();
                found += 1;
            }
        }
    }
}

/// Solves every position of a suite file (lines "moves ..."), reporting time and nodes.
fn suite(a: &Args) {
    let file = a.pos.first().cloned().expect("suite file");
    let threads: usize = a.get("threads", 1);
    let mut total_t = 0.0;
    let mut total_n = 0u64;
    for l in std::fs::read_to_string(&file).unwrap().lines() {
        let Some(m) = l.split_whitespace().next() else { continue };
        let p = Pos::from_moves(m).unwrap();
        let tt = make_table(a, a.get("tt-mb", 2048));
        let t = Instant::now();
        let (r, st) = c43d::solver::solve_parallel(&*tt, config(a, a.get("attacker", 0)), &p, threads, a.get("busy-depth", 64), None);
        let el = t.elapsed().as_secs_f64();
        if a.flag("profile") {
            for d in 0..65 {
                if st.by_moves[d] > 0 {
                    eprintln!("  stones {d:2}: nodes {:>12}  expanded attacker {:>10} defender {:>10}", st.by_moves[d], st.exp_by_moves[0][d], st.exp_by_moves[1][d]);
                }
            }
        }
        total_t += el;
        total_n += st.nodes;
        println!("{m} {:?} {el:.2}s {} nodes", r.unwrap(), st.nodes);
        std::io::stdout().flush().unwrap();
    }
    println!("TOTAL {total_t:.2}s {total_n} nodes");
}

/// Job-level proof-number search on a position (default: the empty board).
fn driver(a: &Args) {
    use c43d::driver::Driver;
    let moves = a.pos.first().cloned().unwrap_or_default();
    let moves = if moves == "-" { String::new() } else { moves };
    let pos = Pos::from_moves(&moves).unwrap();
    let tt = make_table(a, a.get("tt-mb", 4096));
    let attacker: usize = a.get("attacker", 0);
    let mut d = Driver::new(&*tt, config(a, attacker), pos, &moves);
    d.threads = a.get("threads", 4);
    d.busy_depth = a.get("busy-depth", 64);
    d.first_budget = a.get("first-budget", 1u64 << 20);
    d.expand_after = a.get("expand-after", 1u64 << 30);
    d.guided = a.flag("guided");
    d.widen_factor = a.get("widen", 64);
    d.expand_moves = a.get("expand-moves", 0);
    d.guided_from = a.get("guided-from", 0);
    d.dfpn_probe = a.get("dfpn-probe", 0);
    d.pn_bytes = a.get::<usize>("pn-mb", 256) << 20;
    d.mobility = a.flag("mobility");
    d.dfpn_eps = a.get("eps", 0.25);
    let log: String = a.get("log", "results/driver_log.txt".to_string());
    d.load_log(&log);
    let hours: f64 = a.get("hours", 1.0);
    let start = Instant::now();
    let st = d.run(Some(start + Duration::from_secs_f64(hours * 3600.0)), |d| {
        println!("[{:.0}s] {}", start.elapsed().as_secs_f64(), d.summary());
        std::io::stdout().flush().unwrap();
    });
    println!("RESULT {:?} for attacker {attacker} after {:.0}s", st, start.elapsed().as_secs_f64());
}

/// Table size in bytes from `--NAME-mb`, or `--NAME-kb` if given (idea 43:
/// table pressure tests on small problems).
fn table_bytes(a: &Args, name: &str, default_mb: usize) -> usize {
    let kb: usize = a.get(&format!("{name}-kb"), 0);
    if kb > 0 {
        kb << 10
    } else {
        a.get::<usize>(&format!("{name}-mb"), default_mb) << 20
    }
}

/// Depth-first proof-number search on one or more positions (moves strings).
fn dfpn(a: &Args) {
    use c43d::dfpn::Dfpn;
    use c43d::solver::Table;
    use c43d::ntt::{KeyMode, NormTT};
    // --keep: one pair of tables for all positions (measures sharing)
    let keep = a.flag("keep");
    // --plain: exact plain keys everywhere, no symmetry, no logged results
    // (independent verification of earlier proofs)
    let plain = a.flag("plain");
    let mode = if plain { KeyMode::Plain } else { KeyMode::Tempo };
    let mut shared_tt = NormTT::new(if keep { a.get::<usize>("tt-mb", 1024) << 20 } else { 1 << 16 }, mode);
    shared_tt.min_work = a.get("tt-min-work", 0);
    if plain {
        shared_tt.sym_max = 0;
    }
    let mut kept: Option<c43d::dfpn::PnTable> = None;
    // --patterns MB: pattern table (idea 22), --pattern-ways N entries of
    // each kind per bucket, --pattern-leaves: also store rule results
    let pat_mb: usize = a.get("patterns", 0);
    for m in &a.pos {
        let pos = Pos::from_moves(m).unwrap();
        let ptt = (pat_mb > 0).then(|| {
            let mut t = c43d::ptt::PatternTT::new(pat_mb << 20, a.get("pattern-ways", 2));
            t.dummy = a.flag("pattern-dummy");
            t
        });
        let mut own_tt;
        let dtt = if keep {
            &shared_tt
        } else {
            own_tt = NormTT::new(table_bytes(a, "tt", 1024), mode);
            own_tt.min_work = a.get("tt-min-work", 0);
            if plain {
                own_tt.sym_max = 0;
            }
            &own_tt
        };
        let dual_store = (a.get::<u64>("dual", 0) > 0).then(|| NormTT::new(a.get::<usize>("dual-mb", 256) << 20, mode));
        let mut d = Dfpn::new(config(a, a.get("attacker", 0)), if keep && kept.is_some() { 1 << 10 } else { table_bytes(a, "pn", 1024) }, dtt);
        if let Some(t) = kept.take() {
            d.tt = t;
        }
        d.ptt = ptt.as_ref();
        // --probe-depth K: probes go at most K stones below their root
        d.probe_depth = a.get("probe-depth", 0);
        // --zlaw F: zugzwang law as initial estimate (idea 26)
        d.zlaw = a.get("zlaw", 0);
        // --share-in FILES (comma separated): settled entries of other runs
        if let Some(files) = a.opts.get("share-in") {
            let mut n = 0;
            for path in files.split(',') {
                if let Ok(data) = std::fs::read(path) {
                    for rec in data.chunks_exact(17) {
                        let k = u128::from_le_bytes(rec[..16].try_into().unwrap());
                        let (pn, dn) = if rec[16] == 1 { (0, c43d::dfpn::INF) } else { (c43d::dfpn::INF, 0) };
                        d.tt.put(k, pn, dn, 30);
                        n += 1;
                    }
                }
            }
            eprintln!("seeded {n} shared entries");
        }
        d.plain = plain;
        // --log: seed both tables with logged results for this attacker
        if let Some(path) = a.opts.get("log").filter(|_| !plain) {
            let att: usize = a.get("attacker", 0);
            let mut n = 0;
            for l in std::fs::read_to_string(path).unwrap_or_default().lines() {
                let f: Vec<&str> = l.split_whitespace().collect();
                // a win of the other side settles this attacker's question as "no"
                let cross = f.len() >= 3 && f[1].parse::<usize>().ok() == Some(1 - att) && f[2] == "true";
                if cross {
                    if let Ok(p) = Pos::from_moves(if f[0] == "-" { "" } else { f[0] }) {
                        dtt.put(dtt.key(&p), false, 63);
                        d.tt.put(c43d::dfpn::pkey(&p), c43d::dfpn::INF, 0, 40);
                        n += 1;
                    }
                }
                if f.len() >= 3 && f[1].parse::<usize>().ok() == Some(att) {
                    if let Ok(p) = Pos::from_moves(if f[0] == "-" { "" } else { f[0] }) {
                        let r = f[2] == "true";
                        dtt.put(dtt.key(&p), r, 63);
                        let (pn, dn) = if r { (0, c43d::dfpn::INF) } else { (c43d::dfpn::INF, 0) };
                        d.tt.put(c43d::dfpn::pkey(&p), pn, dn, 40);
                        n += 1;
                    }
                }
            }
            eprintln!("seeded {n} logged results");
        }
        d.dfs_from = a.get("dfs-from", 65);
        d.eps = a.get("eps", 0.25);
        d.eps_or = a.get("eps-or", -1.0);
        d.node_limit = a.get("limit", 0);
        d.probe = a.get("dfs-probe", 0);
        d.mobility = a.flag("mobility");
        d.report = a.get("report", 0);
        d.weak = a.flag("weak");
        d.dual = a.get("dual", 0);
        d.dual_tt = dual_store.as_ref();
        d.probe_levels = a.get("probe-levels", 1);
        d.probe_min = a.get("probe-min", 0);
        d.seed = a.get("seed", 0);
        d.noise_pct = a.get("noise-pct", 50);
        d.tie_mode = a.get("tie-mode", 0);
        d.pn_dist = a.get("pn-dist", 0);
        d.pn_init_dist = a.get("pn-init-dist", 0);
        d.probe_policy = a.flag("probe-policy");
        d.allis = a.flag("dfpn-allis");
        d.deep_d = a.get("deep", 0);
        d.probe_def8 = a.get("probe-def8", 8);
        d.rule_first = a.get("rule-first", 0);
        d.rule_budget8 = a.get("rule-budget8", 8);
        d.rule_order = a.get("rule-order", 0);
        d.rule_period = a.get("rule-period", 2);
        d.rule_disc = a.get("rule-disc", 0);
        d.rule_ddepth = a.get("rule-ddepth", 0);
        d.rule_dfrom = a.get("rule-dfrom", 0);
        d.rule_gap = a.get("rule-gap", u32::MAX);
        d.rule_killer = a.flag("rule-killer");
        d.rule_def = a.flag("rule-def");
        d.rule_min = a.get("rule-min", 0);
        d.rule_ladder = a.flag("rule-ladder");
        d.checkpoint = a.opts.get("checkpoint").cloned();
        // --hints FILE --hint-cols COLS: X's proof moves of a sibling
        if let Some(path) = a.opts.get("hints") {
            let cols: String = a.get("hint-cols", String::new());
            let mut cm = 0u64;
            for ch in cols.chars() {
                cm |= 1 << ch.to_digit(16).unwrap();
            }
            d.hint_mask = c43d::board::rep(cm);
            d.hint_factor = a.get("hint-factor", 4);
            d.hint_dist = a.get("hint-dist", 0);
            for l in std::fs::read_to_string(path).unwrap().lines() {
                let f: Vec<&str> = l.split_whitespace().collect();
                let x = u64::from_str_radix(f[0], 16).unwrap() & !d.hint_mask;
                let o = u64::from_str_radix(f[1], 16).unwrap() & !d.hint_mask;
                let c: u8 = f[2].parse().unwrap();
                if (1u64 << c) & d.hint_mask == 0 {
                    d.hints.insert((x, o), c);
                }
                let (fx, fo) = (u64::from_str_radix(f[0], 16).unwrap(), u64::from_str_radix(f[1], 16).unwrap());
                let n = (fx | fo).count_ones() as usize;
                if d.fuzzy.len() <= n {
                    d.fuzzy.resize(n + 1, Vec::new());
                }
                d.fuzzy[n].push((fx, fo, c));
            }
            eprintln!("loaded {} hints", d.hints.len());
        }
        d.checkpoint_secs = a.get("checkpoint-secs", 1800);
        d.gc_above = a.get("gc-above", 0.0);
        d.gc_target = a.get("gc-target", 0.65);
        d.share_out = a.opts.get("share").cloned();
        d.share_in = a.opts.get("share-from").map(|v| v.split(',').map(String::from).collect()).unwrap_or_default();
        d.share_min_work = a.get("share-work", 14);
        // --heur file: 26 weights (side 0 then side 1: bias, 12 features)
        if let Some(path) = a.opts.get("heur") {
            let v: Vec<f64> = std::fs::read_to_string(path).unwrap().split_whitespace().map(|t| t.parse().unwrap()).collect();
            let mut w = [[0.0; 13]; 2];
            w[0].copy_from_slice(&v[..13]);
            w[1].copy_from_slice(&v[13..26]);
            d.heur = Some((w, a.get("heur-k", 2.0)));
        }
        if a.opts.contains_key("record-out") {
            d.dfs_record = Some(std::collections::HashMap::new());
        }
        if let Some(path) = a.opts.get("hints") {
            if a.flag("probe-hints") {
                let mut m = std::collections::HashMap::new();
                for l in std::fs::read_to_string(path).unwrap().lines() {
                    let f: Vec<&str> = l.split_whitespace().collect();
                    m.insert((u64::from_str_radix(f[0], 16).unwrap(), u64::from_str_radix(f[1], 16).unwrap()), f[2].parse::<u8>().unwrap());
                }
                d.dfs_hints = Some(std::sync::Arc::new(m));
            }
        }
        if let Some(path) = a.opts.get("dump") {
            d.dump = Some(std::io::BufWriter::new(std::fs::File::create(path).unwrap()));
        }
        let t = Instant::now();
        let r = d.solve(&pos);
        println!("{m} {:?} {:.2}s dfpn nodes {} dfs nodes {} total {}", r, t.elapsed().as_secs_f64(), d.nodes, d.dfs_nodes, d.nodes + d.dfs_nodes);
        if d.rule_first > 0 || d.rule_ladder {
            println!("  rule-first probes: {} tried, {} proved, {} nodes", d.rule_stats[0], d.rule_stats[1], d.rule_stats[2]);
        }
        if a.flag("xcls") {
            for (c, name) in ["quiet, first", "quiet, later", "forcing, first", "forcing, later"].iter().enumerate() {
                let x = d.xcls[c];
                println!("  X children in probes, {name}: {} tried, {} won ({:.1} %), {} nodes ({:.0} per try)", x[0], x[1], 100.0 * x[1] as f64 / x[0].max(1) as f64, x[2], x[2] as f64 / x[0].max(1) as f64);
            }
        }
        if d.dual > 0 {
            eprintln!("  dual probes {} solved {} nodes {}", d.dual_stats[0], d.dual_stats[1], d.dual_stats[2]);
        }
        if pat_mb > 0 {
            println!("  patterns: {} hits in probes, {} at df-pn nodes, {} stored; rule results keep {:.0}% of the stones", d.pat[0], d.pat_hits, d.pat[1], 100.0 * d.pat[2] as f64 / d.pat[3].max(1) as f64);
        }
        if d.vcf[0] > 0 {
            println!("  vcf searches {}  found {}  defender moves refuted {}", d.vcf[0], d.vcf[1], d.vcf[2]);
        }
        if d.hint_hits > 0 {
            println!("  hint hits {}", d.hint_hits);
        }
        if d.shared_in > 0 {
            println!("  imported {} settled entries from other runs", d.shared_in);
        }
        if d.windist_hits > 0 {
            println!("  win-distance refutations {}", d.windist_hits);
        }
        if d.allis_hits > 0 {
            println!("  allis hits {}", d.allis_hits);
        }
        if keep {
            kept = Some(std::mem::replace(&mut d.tt, c43d::dfpn::PnTable::new(1 << 10)));
        }
        if let Some(path) = a.opts.get("share-out") {
            let mut out = Vec::new();
            for (k, r) in d.tt.settled(a.get("share-min-work", 16), a.get("share-max-work", 64)) {
                out.extend_from_slice(&k.to_le_bytes());
                out.push(r as u8);
            }
            std::fs::write(path, out).unwrap();
            println!("  shared {} settled entries", d.tt.settled(a.get("share-min-work", 16), a.get("share-max-work", 64)).len());
        }
        if let (Some(path), Some(rec)) = (a.opts.get("record-out"), d.dfs_record.take()) {
            // probe-level winning moves plus the df-pn proof moves
            if r == Some(true) {
                d.proof_size(&pos);
            }
            let mut s: String = rec.iter().map(|((x, o), c)| format!("{x:016x} {o:016x} {c}\n")).collect();
            for (x, o, c, _) in &d.proof_moves {
                s += &format!("{x:016x} {o:016x} {c}\n");
            }
            std::fs::write(path, s).unwrap();
        }
        if a.flag("proof-levels") && r == Some(true) {
            println!("  stones  positions(key)  exact  sequences  sequences/position");
            for (m, k, e, w) in d.proof_levels(&pos) {
                println!("  {m:6}  {k:14}  {e:5}  {w:9.0}  {:6.2}", w / k as f64);
            }
        }
        if a.flag("proof-size") && r == Some(true) {
            let (n, l, w) = d.proof_size(&pos);
            println!("  proof: {n} df-pn nodes, {l} leaves, ~{w} probe nodes in leaves ({:.1}% of all work)", 100.0 * (n + w) as f64 / (d.nodes + d.dfs_nodes) as f64);
            if let Some(path) = a.opts.get("proof-out") {
                let s: String = d.proof_moves.iter().map(|(x, o, c, l)| format!("{x:016x} {o:016x} {c} {l}\n")).collect();
                std::fs::write(path, s).unwrap();
            }
            println!("  work on unused X alternatives at proof nodes: ~{} ({:.1}%), proof move rank histogram {:?}", d.alt_work, 100.0 * d.alt_work as f64 / (d.nodes + d.dfs_nodes) as f64, d.rank_hist);
        }
        if a.flag("alt-class") && r == Some(true) {
            // idea 48: are the X alternatives the search worked on winning
            // moves it gave up (proven), losing moves (disproven) or open?
            let (cls, mut open) = d.alt_classify(&pos, m);
            let tot = (d.nodes + d.dfs_nodes) as f64;
            println!("  X alternatives at proof nodes: proven ~{} ({:.1}%), disproven ~{} ({:.1}%), open ~{} ({:.1}%) of all work", cls[0], 100.0 * cls[0] as f64 / tot, cls[1], 100.0 * cls[1] as f64 / tot, cls[2], 100.0 * cls[2] as f64 / tot);
            if let Some(path) = a.opts.get("alt-out") {
                open.sort_by(|x, y| y.1.cmp(&x.1));
                let s: String = open.iter().map(|(p, w)| format!("{p} {w}\n")).collect();
                std::fs::write(path, s).unwrap();
            }
        }
        if a.flag("hist") {
            for (s, h) in d.hist.iter().enumerate().filter(|(_, h)| h[0] > 0) {
                println!("  stones {s:2}: probes {:9} solved {:5.1}% nodes {:12} ({:.1}%)", h[0], 100.0 * h[1] as f64 / h[0] as f64, h[2], 100.0 * h[2] as f64 / d.dfs_nodes as f64);
            }
            for (s, h) in d.rule_hist.iter().enumerate().filter(|(_, h)| h[0] > 0) {
                println!("  stones {s:2}: rule checks {:11} pairing {:6.3}% odd threat {:6.3}%", h[0], 100.0 * h[1] as f64 / h[0] as f64, 100.0 * h[2] as f64 / h[0] as f64);
            }
            let mut below = 0u64;
            for (s, &n) in d.node_hist.iter().enumerate().filter(|(_, n)| **n > 0) {
                below += n;
                println!("  stones {s:2}: probe nodes {n:11}, cumulative {:5.1}%", 100.0 * below as f64 / d.dfs_nodes as f64);
            }
        }
    }
}
