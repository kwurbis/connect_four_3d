# 51 Win distance: how far is a line from being completed?

**Question** (from a conversation): for each line we know the minimum number
of moves before it can be filled. Can the solver use that?

**Short answer.** Not as a pruning rule — it fires, but only where the
subtree is already finished. As a *move-ordering* weight it is worth a core:
one run with distance-weighted ordering plus the normal run is faster than
three racing seeds.

| Portfolio (one run per core) | Cores | All 24: geo / total | 8 largest: geo / total |
|---|---|---|---|
| seed 0 | 1 | 0.61 / 0.74 | 0.58 / 0.73 |
| distance order (`--dist-order 4`) | 1 | 0.55 / 0.78 | 0.61 / 0.81 |
| seeds 0, 1 | 2 | 0.57 / 0.69 | 0.51 / 0.68 |
| **seed 0 + distance order** | 2 | **0.50 / 0.64** | **0.49 / 0.65** |
| seeds 0, 1, 2 | 3 | 0.49 / 0.61 | 0.48 / 0.62 |
| seeds 0, 1 + distance order | 3 | 0.49 / 0.61 | 0.46 / 0.61 |

Nodes until the first member finishes, relative to the mean LDS run (seeds
0–2); 24 test positions of 12 stones, all runs with LDS
(`--rule-first 8 --rule-disc 2 --rule-ddepth 3`). The same measurement as
ideas 45 and 50, so the numbers are comparable.

## The bound

For a line `L` that holds no opponent stone, two sound reasons make it take
time to complete, for the player who owns `own`:

* **gravity**: every cell below a cell of `L` must be filled first, by either
  player. With `h[c]` the height of column `c`,
  `fill(L) = Σ_c max(0, z_max(c) + 1 − h[c])`. Every line is either vertical
  (4 cells in one column) or has its 4 cells in 4 distinct columns, so this
  is 4 lookups.
* **alternation**: of the next `d` stones only every second one is the
  owner's, so for its `k = 4 − |L ∩ own|` missing cells it needs
  `d ≥ 2k − 1` plies (`2k` if the opponent moves now), and `d` has the
  parity of the owner's own plies — which also rounds `fill(L)` up.

`line_distance(L) = max(round_to_parity(fill(L)), 2k − 1)` and
`win_distance(pos, a) = min` over live lines (`src/solver.rs`).

**It is exact, not just a bound.** A brute-force test over 4000 random
positions of 40–59 stones, comparing against the shortest line completion
over *all* play by both sides within 5 plies, found the bound equal to the
truth in all 7892 cases where such a completion exists
(`solver::windist_tests::win_distance_is_a_lower_bound`). So up to 5 plies
"how far is the nearest line" is answered exactly by a 4-lookup formula —
no search.

## As a pruning rule: no

`--windist R` refutes the attacker at nodes with at most `R` free cells when
`win_distance > free cells`. It strictly strengthens the existing test
"every line of the attacker holds a defender stone" (`src/solver.rs`, step 5
of the probe, and `src/dfpn.rs:452`).

On `0fc3484b79a1` it fires 2111 times and saves **24 nodes** of 4.06·10⁶,
costing 11 % wall time. The reason is structural: the bound can only exceed
the free cells when the board is nearly full (`fill ≤ 16`), and there the
subtree below the leaf is a handful of nodes anyway. The parity term `2k−1`
does not reach deeper either. The flag stays in for completeness; it is off
by default.

## As a move-ordering weight: worth a core

`move_score` scores a move by the lines through it, weighted by how many of
the mover's stones they already hold. It cannot see gravity: a line whose
last cell sits 8 stones above the current height counts the same as one
whose last cell is playable now. `--dist-order P` keeps the same base
weights and scales each line by `256 / (16 + P·d)`, `d` its distance after
the move; `P = 0` is exactly `move_score`.

| `P` | nodes vs `P = 0`: geo | total | better on |
|---|---|---|---|
| 2 | 0.93 | 1.08 | 15 of 24 |
| 4 | 0.90 | 1.06 | 15 of 24 |

Alone it is a wash: better on most positions, worse in total, because it
loses badly on a few (`…7a9d23cb80a8` 2.9×, `…75119c02fd` 1.4×) while
winning big on others (`…79ab` 0.36×, `…79a9` 0.39×, `…7d0c7095c0` 0.43×).
Wall time per node is 2–3 % worse (measured sequentially on an idle machine;
the ordering replaces `move_score`, which already walks the same lines).

**Why it pays anyway.** Its wins are on *different* positions than a second
seed's: the correlation of log(nodes / nodes at seed 0) between
`--dist-order 4` and seed 1 is **+0.13**. Nearly independent members are
what a race needs (idea 50), so `seed 0 + dist-order 4` on two cores beats
`seeds 0, 1` on two cores on every measure, and nearly matches three seeds
on three cores.

`P = 2` and `P = 4` correlate at **+0.88** with each other, so they are the
same member: running both (3 cores, 0.50 / 0.63) is no better than one of
them with seed 0 on 2 cores.

## What this says about portfolios

Ideas 45, 48, 49 and 50 all measured ways to diversify a race. Ordered by
what a second core buys (geo mean, all 24 positions):

| Second member | Geo | Independent of the first? |
|---|---|---|
| another seed (noise ±50 %) | 0.57 | partly; each seed is itself 1.4–1.9× slower |
| X's 2nd root move (idea 50) | 0.47 | yes, different subproblem |
| distance-weighted ordering | 0.50 | yes, correlation +0.13 |

A member that *reasons differently* beats a member that is the same search
with noise. Noise makes a worse run that happens to differ; a different
heuristic makes an equally good run that differs for a reason.

## Files

* `run.sh`: one run (label, seed, position, extra flags).
* `results.txt`: 72 runs, `P = 0, 2, 4` at seed 0.
* `race.py`: the portfolio table and the correlations (reads `results.txt`
  and the seed references in `ideas/45-limited-discrepancy/results.txt`).

## Caveats

* 24 positions of 12 stones, 10⁵–3·10⁸ nodes; the open replies are ~10⁴×
  larger. `P` was picked on the same 24 positions, but `P = 2` and `P = 4`
  behave alike, so the choice is not delicate.
* All portfolio rows are measured on one machine (20-thread i9-13900H). Node
  counts are machine-independent: seeds 0, 1 and 2 each reproduce the
  container references of idea 45 on all 24 positions exactly.
* `--dist-order` changes only the probe (depth-first) ordering, not df-pn's
  own ordering at the root. The df-pn ordering is a separate experiment.
