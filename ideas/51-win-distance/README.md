# 51 Win distance: how far is a line from being completed?

**Question** (from a conversation): for each line we know the minimum number
of moves before it can be filled. Can the solver use that?

**Short answer.** Not as a pruning rule — it fires, but only where the
subtree is already finished. Not as a proof number either — clearly worse. As
a *move-ordering* weight it is worth about 5 %: **5–7 % fewer nodes and 3–4 %
less time on the 5000-position endgame benchmark**, in the same direction at
all five difficulties. On the 24 opening proofs that effect is invisible
under the heavy tail (idea 52), where its value is instead that it is a
near-independent portfolio member — one run with it plus the normal run is as
fast as three racing seeds.

| Portfolio (one run per core) | Cores | All 24: geo / total | 8 largest: geo / total |
|---|---|---|---|
| seed 0 | 1 | 0.61 / 0.74 | 0.58 / 0.73 |
| distance order (`--dist-order 4`) | 1 | 0.55 / 0.78 | 0.61 / 0.81 |
| seeds 0, 1 | 2 | 0.57 / 0.69 | 0.51 / 0.68 |
| **seed 0 + distance order** | 2 | **0.50 / 0.64** | **0.49 / 0.65** |
| seeds 0, 1, 2 | 3 | 0.49 / 0.61 | 0.48 / 0.62 |
| seeds 0, 1 + distance order | 3 | 0.49 / 0.61 | 0.46 / 0.61 |
| seeds 0–2 + distance order | 4 | 0.45 / 0.58 | 0.45 / 0.60 |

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

## As a move-ordering weight: a better median, no better total

`move_score` scores a move by the lines through it, weighted by how many of
the mover's stones they already hold. It cannot see gravity: a line whose
last cell sits 8 stones above the current height counts the same as one whose
last cell is playable now. Two flags scale each line by `256 / (16 + P·d)`,
`d` its distance after the move, leaving the base weights alone (`P = 0` is
exactly `move_score`):

* `--dist-order P` in the depth-first probes (`src/solver.rs`),
* `--pn-dist P` in df-pn's own ordering (`src/dfpn.rs`).

24 positions × seeds 0–2, against the same run with the weight off:

| Setting | Runs | Nodes: geo | Total | Better on | Total without its single worst run |
|---|---|---|---|---|---|
| `--dist-order 4` | 72 | 0.92 | 1.06 | 43 | — |
| `--pn-dist 4` | 72 | 1.00 | 1.29 | 42 | 0.97 |
| both | 72 | 0.91 | 1.10 | 48 | 0.97 |
| both, seed 0 only | 24 | 0.90 | 0.83 | 16 | — |

**The median improves by 8–10 %, the total does not.** Both totals are
decided by one run out of 72: `--pn-dist 4` costs 3.8× on `…79ac` at seed 1,
and both flags together cost 7.5× on `…7ed324dbb0` at seed 1. Drop that one
run and either total reads 0.97. Nothing in the change controls the tail, and
on seed 0 alone it looked like a 17 % total win — which it is not. Per-node
cost is 2–3 % (measured sequentially on an idle machine; the ordering
replaces `move_score`, which already walks the same lines).

The parameter is not delicate and not informative either: at seed 0,
`--pn-dist` with P = 2, 4, 8, 16 all give a total of 0.83–0.88, and
`--dist-order` P = 2 and P = 4 correlate at **+0.88**, P = 4 and P = 8 at
**+0.99**. They are one member, not four.

Adding `--windist 16` on top changes nothing (0.904 / 0.825 against
0.905 / 0.826), as the pruning section predicts.

## As an initial proof number: clearly worse

df-pn starts an attacker node at `pn = 1`. `--pn-init-dist W` starts it at
`1 + W·(own plies the nearest line still needs − 1)`, so that a node whose
nearest line is four of its own moves away does not look as easy to prove as
one with a line next door.

| | geo | total | better on |
|---|---|---|---|
| `--pn-init-dist 1` | 1.45 | 2.06 | 9 of 24 |

This is the Simon–Kadane distinction that idea 45 already ran into: **the
distance says which move to try first, not how hard the node is.** The
attacker's winning plan usually starts with a quiet build-up move whose
nearest line is far away; inflating its proof number steers df-pn into
shallow tactical shots that do not work.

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

* `bench.txt`: the first endgame-benchmark runs (5000 positions).
* `bench-sweep.txt`: the difficulty-33 sweep over `--narrow`, `--dist-order`,
  their combinations and the `--order-plies` gate.
* `bench-full.txt`: the full-range comparison of
  `--dist-order 4 --narrow 4`.
* `run.sh`: one run (label, seed, position, extra flags).
* `results.txt`: 480 runs (`d` = `--dist-order`, `pn` = `--pn-dist`,
  `both` = both, `pi` = `--pn-init-dist`, `pnb` = both + `--windist 16`).
* `race2.py`: the portfolio table and the correlations.
* `an.py`: the per-setting table. `tail.py`: the heavy-tail runs.

## On the endgame benchmark it is a small, reliable gain

The 24 proof positions are a heavy-tailed sample (idea 52), which is a bad
instrument for an effect of a few per cent. The repository's endgame
benchmark is the opposite: 1000 positions per difficulty, deterministic, and
the same depth-first ordering code that `--dist-order` changes. Single
thread, `--pairing --oddthreat --oddthreat2 --xae --aftereven --table tempo`
(`bench.txt`):

| Difficulty | Nodes off | Nodes `--dist-order 4` | Ratio | Time ratio |
|---|---|---|---|---|
| 34 | 38 990 752 | 38 355 097 | 0.984 | 1.009 |
| 33 | 52 446 324 | 50 250 678 | 0.958 | 0.981 |
| 32 | 123 889 016 | 117 123 391 | 0.945 | 0.968 |
| 31 | 252 836 082 | 235 545 747 | **0.932** | **0.957** |
| 30 | 456 184 689 | 430 777 199 | 0.944 | 0.969 |

**5–7 % fewer nodes and 3–4 % less time at difficulty 30–32, in the same
direction at all five difficulties**, with the X-win counts identical in
every pair (673 / 350 / 677 / 336 / 697), so the results are unchanged.
`P = 2` and `P = 8` land within 0.3 % of `P = 4` everywhere. The measured
per-node cost here is +2.6 %, which matches the +2–3 % measured
sequentially, and is why difficulty 34 comes out a shade slower in time
while already saving nodes.

So the effect is real and roughly 5 %. On the 24 proof positions it is
invisible not because it does nothing but because the tail there is an order
of magnitude larger than the effect. The regime decides whether a 5 % change
can be seen at all — idea 52.

The other two flags behave the same way here as they did in the df-pn
regime, which is the stronger evidence that their negatives are structural:

| at difficulty 33 | nodes | time |
|---|---|---|
| off | 52 446 324 | 16.39 s |
| `--windist 16` | 52 438 689 (−0.015 %) | 18.17 s (+11 %) |
| `--def-block 4` | 214 622 292 (4.1×) | 70.0 s |
| `--def-block 16` | 382 995 138 (7.3×) | 123.8 s |

## Combined with `--narrow`: 7 % fewer nodes on the benchmark

The benchmark instrument also changes the verdict on idea 48's `--narrow W`
(prefer the attacker move that leaves O the fewest replies), which the proof
positions called unreliable (0.93 geo but 1.40 total, spoiled by one run).
At difficulty 33, against 52 446 324 nodes with everything off
(`bench-sweep.txt`):

| Flag | Nodes | Ratio |
|---|---|---|
| `--narrow 1` | 51 171 064 | 0.976 |
| `--narrow 2` | 50 631 194 | 0.965 |
| `--narrow 4` | 49 733 986 | 0.948 |
| `--narrow 10` | 51 184 301 | 0.976 |
| `--dist-order 4` | 50 250 678 | 0.958 |
| **`--dist-order 4 --narrow 4`** | **48 819 277** | **0.931** |
| `--parity` | 52 492 066 | 1.001 |
| `--killer` | 67 559 638 | 1.288 |
| `--interleave 1` | 666 932 908 | 12.7× |

The two combine almost multiplicatively (0.958 × 0.948 = 0.908 predicted,
0.931 measured), so they are largely independent effects. The combination
plateaus: every pair with `dist-order` in 2–8 and `narrow` in 2–8 lands
between 0.931 and 0.937, so the parameters are not tuned to the sample.

Over the whole range, 1000 positions per difficulty (`bench-full.txt`):

| Difficulty | Nodes off | Nodes `-dist-order 4 --narrow 4` | Ratio | Time ratio | X wins |
|---|---|---|---|---|---|
| 34 | 38 990 752 | 37 516 605 | 0.962 | 1.016 | 673 = 673 |
| 33 | 52 446 324 | 48 819 277 | 0.931 | 0.988 | 350 = 350 |
| 32 | 123 889 016 | 111 772 019 | **0.902** | **0.956** | 677 = 677 |
| 31 | 252 836 082 | 232 573 696 | 0.920 | 0.978 | 336 = 336 |
| 30 | 456 184 689 | 426 037 659 | 0.934 | 0.991 | 697 = 697 |
| **all** | **924 346 863** | **856 719 256** | **0.927** | **0.983** | identical |

**7.3 % fewer nodes, 1.7 % less time**, results identical at every
difficulty. The gap between the two ratios is the cost of the ordering
itself: about 5 % more per node, which eats most of the gain. In time the
combination is therefore worth having at difficulty 30–32 (up to −4.4 %) and
not at 34.

### The cost cannot be gated away

`--order-plies K` applies the two costly terms only in the first K plies
below the root and leaves deeper nodes on the plain `move_score`. It
recovers the per-node cost and loses the gain with it:

| | Nodes | ns/node |
|---|---|---|
| no gate | 0.931 | 348 |
| `--order-plies 10` | 0.974 | 330 |
| `--order-plies 6` | 0.985 | 328 |
| `--order-plies 4` | 0.996 | 329 |
| off | 1.000 | 328 |

So the improvement does not come from better decisions near the root, where
ordering is usually assumed to matter. It accumulates at depth, which is also
why it survives averaging over 1000 positions and why it cannot be bought
cheaply.

## Why the proof positions show nothing

The same signature — better median, total decided by one run of 72 — showed
up in idea 48 (`--narrow 2`: 0.93 geo, 1.40 total, 0.69 without its worst
run). Idea 52 collects all seven ordering refinements of ideas 44–51 and the
cost distribution behind them: 7 of 72 baseline runs hold 53 % of all nodes,
so a 5 % median gain cannot move the total either way.

## Caveats

* 24 positions of 12 stones, 10⁵–3·10⁸ nodes; the open replies are ~10⁴×
  larger. `P` was picked on the same 24 positions, but all values of `P`
  behave alike, so the choice is not delicate.
* The portfolio rows are node counts, not time: a distance member costs 2–3 %
  more per node, and a race costs one core per member.
* All portfolio rows are measured on one machine (20-thread i9-13900H). Node
  counts are machine-independent: seeds 0, 1 and 2 each reproduce the
  container references of idea 45 on all 24 positions exactly.
* `--dist-order` changes only the probe (depth-first) ordering, not df-pn's
  own ordering at the root. The df-pn ordering is a separate experiment.
