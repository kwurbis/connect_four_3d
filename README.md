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

## Where we stand on solving the game

Not solved. Along a greedy line from Romen's 9-stone position, the
20-stone position takes 1.7·10⁷ nodes and the 18-stone one 2·10⁹: one to two
orders of magnitude per two stones removed, so the empty board is far out of
reach by search alone. The mathematical exploration
([`ideas/README.md`](ideas/README.md)) shows that counting arguments cannot
decide the game (drawn boards exist, strategy stealing fails), and that
parity/follow-up rules are what cut whole subtrees. That is the direction
with the best chance of turning the exponent.
