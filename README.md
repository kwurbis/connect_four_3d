# c43d — a Connect Four 3D solver in pure Rust

Connect Four 3D (Score Four): 4x4x4 board, 16 columns with gravity, 76
winning lines. This crate re-implements the solver of René Romen's
*Towards Solving Connect Four 3D* (TUM, https://tum-csc.github.io/c43d/),
reproduces its benchmark, and explores new ideas towards solving the game
(see [`ideas/`](ideas/)). No dependencies.

## Build and run

```sh
cargo test --release                    # unit tests (incl. brute-force cross checks)
cargo run --release -- gen              # benchmark positions -> data/ (already committed)
cargo run --release -- bench --from 34 --to 28            # Romen's configuration
cargo run --release -- bench --from 34 --to 28 --pairing --oddthreat \
    --oddthreat2 --xae --aftereven --table tempo          # improved solver
cargo run --release -- bench --from 34 --to 28 --pairing --oddthreat \
    --oddthreat2 --xae --aftereven --table tempo --twothreats --vcf-or 4 \
    --vcf-sib --dist-order 4 --narrow 4                   # fastest known configuration
cargo run --release -- solve 0fc3484b79a944652e --threads 4 \
    --pairing --oddthreat --oddthreat2 --xae --aftereven --table tempo --tt-mb 8192
cargo run --release -- suite suites/hard.txt [flags]      # 9 hard positions (18–24 stones)
cargo run --release -- driver [moves] --hours 1 [flags]   # job-level proof-number search
```

Moves are hex column digits `0`–`f` (column = x + 4y).

## Source layout

| file | content |
|---|---|
| `src/board.rs` | bitboards (cell = x + 4y + 16z), 76 lines, bit-parallel line/threat detection, 8 symmetries |
| `src/tt.rs` | Romen's transposition table: compact 80-bit key, prime size, CRT k-bit keys, NEW/BIG/TWOBIG |
| `src/ntt.rs` | exact 128-bit-key table with dead-stone normalization and tempo pooling |
| `src/solver.rs` | boolean minimax ("can the attacker win?"), Romen's pruning and move order, static rules, ABDADA parallel search |
| `src/driver.rs` | job-level proof-number search over the top of the tree |
| `ideas/` | mathematical explorations, one folder per idea, with experiments |
| `results/` | benchmark outputs |

## Reproduction of Romen's results

Setup as in the write-up: 1000 random "reasonable" positions per difficulty
(stones placed), 1 GB table, 10 minutes per difficulty, single thread.

| | Romen (i5 laptop) | this crate, same algorithm |
|---|---|---|
| deepest difficulty solved within 10 min | 28 (597 s) | 30 (TWOBIG 488 s, NEW 474 s); 861 / 927 of 1000 at 29 |
| speed | ~200 ns / node | ~215–250 ns / node |
| hit ratio vs. difficulty | rises to 0.35–0.4 | 0.35–0.44, same shape |
| BIG replacement | collapses below ~45 | collapses (hit ratio 0.25 at 30) |
| TWOBIG vs. NEW | TWOBIG better | equal within noise (table not saturated) |

We explore ~2x more nodes per difficulty than reported; the position
generator and node counting conventions are not fully specified in the
write-up. Files: `results/paper_{new,big,twobig}.csv`.

## Improvements (controlled comparison, same machine, run side by side)

| difficulty | Romen config | improved* | node ratio |
|---|---|---|---|
| 34 | 29.5 s | 22.1 s | 2.1x fewer |
| 32 | 112 s | 75.5 s | 2.3x fewer |
| 30 | 403 s | 259 s | 2.6x fewer |
| 28 | 470 / 1000 solved | 536 / 1000 solved | |

\* pairing + odd threat + normalized table (`results/ctrl_*.csv`). The later
rules (generalised odd threat, aftereven for both sides, tempo pooling)
remove another ~45 % of the nodes at difficulty 31–32:

| configuration (300 positions, difficulty 32) | nodes | time |
|---|---|---|
| pairing + odd threat, tempo table | 51.3 M | 18.9 s |
| + generalised odd threat | 33.5 M | 11.9 s |
| + aftereven for both sides | 27.8 M | 12.1 s (difficulty 31: −9 % time) |

Parallel search: ABDADA with a shared table, 4 threads 3.3x faster on the
hard suite.

**Benchmark, December 16** (1000 positions per difficulty, i9-13900H,
single thread; the configurations ran concurrently, so their times share the
same load; raw data in
[`ideas/19-forcing-sequences/bench-config.txt`](ideas/19-forcing-sequences/bench-config.txt)
and [`ideas/56-bmi2/`](ideas/56-bmi2/)). X-win counts are identical in every
column at every difficulty, so the results are unchanged.

| difficulty | Romen's configuration | all rules + tempo table | + forcing sequences |
|---|---|---|---|
| 34 | 139.6 M nodes, 16.2 s | 39.0 M, 5.6 s | **31.0 M, 5.3 s** |
| 33 | 213.6 M, 25.1 s | 52.4 M, 7.6 s | **40.3 M, 6.9 s** |
| 32 | 503.8 M, 59.4 s | 123.9 M, 17.6 s | **95.9 M, 16.5 s** |
| 31 | 906.4 M, 104.6 s | 252.8 M, 36.1 s | **196.0 M, 33.7 s** |
| 30 | 1885.3 M, 212.6 s | 456.2 M, 64.9 s | **353.5 M, 60.6 s** |
| all | 3648.7 M, 417.9 s | 924.3 M (3.95x), 131.8 s (3.17x) | **716.7 M (5.09x), 123.0 s (3.40x)** |
| time per node | 113–118 ns | 142–145 ns | 170–172 ns |

The third column adds `--twothreats --vcf-or 4 --vcf-sib` (idea 19), which
the proof jobs already use but which was never part of this table:
**5.1x fewer nodes and 3.4x less time than Romen's configuration.**

Adding the ordering terms `--dist-order 4 --narrow 4` (ideas 51 and 48) takes
the nodes further down to 686.5 M (5.31x) but the time back up to 130.6 s,
because they cost about a third more per node — they pay in the proof regime,
not here (idea 54).

These numbers require a build **with** BMI2. A build carrying
`-C target-feature=-bmi2` (correct only on AMD Zen 1 / Zen 2) runs the table
version of the column key and is 2x slower with identical node counts; the
binary now warns about this at startup (idea 56).

**October 18 measurement (same binary, different machine, 300 and 100
positions, measured while four proof jobs used the other cores):**

| | Romen's configuration | all rules + tempo table, before idea 16 | all rules + tempo table, now |
|---|---|---|---|
| difficulty 32, 300 positions | 106.8 M nodes, 29.7 s | 27.2 M nodes, 13.3 s | 27.2 M nodes, **9.4 s** |
| difficulty 30, 100 positions | 200.0 M nodes, 54.2 s | 57.2 M nodes, 28.5 s | 57.2 M nodes, **20.7 s** |
| time per node | 271–278 ns | 490–498 ns | 346–361 ns |

3.5–3.9x fewer nodes and 2.6–3.2x less time than Romen's algorithm on
that machine; see the December table above for the current configuration.

**Romen's cluster run and our line.** Besides the laptop benchmark, the
write-up reports a parallel run on one 28-core node of the LRZ CooLMUC-2
cluster: 43 days, about 4.1·10¹⁴ positions, on the position after
`0 F C 3 4 8 4 B 7` (Black's 6th and White's 9th moves forced). That is
exactly the 9-stone node `0fc3484b7` of our line (`ideas/11-root-attempt`):
"The solver showed that 12 of the 16 possible moves for black lead to a win
for white. The result of the other 4 moves remain unknown." So the TUM work
solved 10-stone positions (12 of the 16 replies) but not the 9-stone
position. Here the same replies cost 0.5–5.9·10¹¹ nodes each with df-pn
and the parity rules (about 100x fewer than Romen's ~3·10¹³ per reply;
node counting differs somewhat), and proving all 16 completes the position
the cluster run could not. For positions near the opening, df-pn with probes adds a
further 3–100x over depth-first search (idea 14).

## Where we stand on solving the game

Not solved. The current frontier (details in [`ideas/README.md`](ideas/README.md)):

* **Proven opening line.** The line `0fc3484b79a94465` is proven an X win
  from 14 stones (1.8·10⁹ nodes; independently re-checked with plain keys
  and basic rules), and **from 10 stones** (`0fc3484b79`, 5·10¹⁰ nodes in
  the successful proofs; independently re-verified with plain keys, basic
  rules and no logged results, 6·10¹¹ nodes): X's 11th move is forced, and all 16 of O's
  replies at move 12 are proven X wins. Next: the 8-stone position, which
  needs the 16 O replies at move 10
  ([`ideas/11-root-attempt`](ideas/11-root-attempt/)).
* **df-pn beats depth-first search near the opening** by 3–5x at 12 stones,
  and by over 100x on the hardest position measured. Depth-first search
  commits to expensive winning moves; proof-number search finds cheap proofs
  ([`ideas/14-dfpn`](ideas/14-dfpn/)).
* **Search, not proof, is the cost.** The final df-pn proof is only
  0.5–5 % of the work spent finding it; almost all the rest goes into X's
  alternative moves. Knowing X's moves would make proofs 5–18x cheaper, but
  no learned, transferred or skeleton policy has captured that yet, and
  costs are heavy-tailed (4–44x across random seeds)
  ([`ideas/15-learned-pn`](ideas/15-learned-pn/)).
* **Engine speed.** An exact pre-filter for the zipping rules and
  vectorized line kernels cut the instructions per node by 41 % (about
  1.3x wall time, identical search trees); df-pn runs checkpoint every 30
  minutes and survive container restarts
  ([`ideas/16-node-speed`](ideas/16-node-speed/)).
* **Why the game is hard.** Proofs are intrinsically wide in the middle
  game (hundreds of thousands of distinct quick X wins at 35–45 stones), and
  no static rule settles positions before about 40 stones
  ([`ideas/13-midgame-structure`](ideas/13-midgame-structure/),
  [`ideas/09-allis-rules`](ideas/09-allis-rules/)). Merging by isomorphism
  ([`ideas/12`](ideas/12-residual-isomorphism/)) and global BDDs
  ([`ideas/08-bdd`](ideas/08-bdd/)) do not help.
* **Soundness.** A differential stress test (full rules + tempo key against
  plain search, 150,000 positions) found and fixed a real bug in the
  tempo-pooled key. The driver never expands decided positions, and
  df-pn is tested against the solver in five modes.
