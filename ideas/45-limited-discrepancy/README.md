# Idea 45 — Limited discrepancy search for X's moves

Follow-up to idea 44 (mixing restricted and free X moves). Idea 44 fixed
*where* X may choose freely (every move, every second move, …). Limited
discrepancy search (Harvey & Ginsberg, IJCAI 1995) fixes only *how often*:
X plays the solver's first move, and taking the i-th move in the solver's
order costs i "discrepancies", at most D per path. The search itself
decides where the deviations pay off.

## Why this should work

From the per-move proof costs of idea 21 (rank in the solver's move order):

| positions | a winning move among the best 1 / 2 / 3 | the cheapest winning move among the best 1 / 2 / 3 |
|---|---|---|
| hard (16, 18–30 stones) | 69 % / 88 % / 94 % | 12 % / 31 % / 50 % |
| from the proof of `79a2` (122) | 95 % / 100 % / 100 % | 1 % / 3 % / 11 % |

Finding *a* winning move is easy: the solver's first move nearly always
wins. Deviations are needed only at a few critical X decisions.

## Implementation

`--rule-first 8 --rule-disc D`: before every depth-first probe, a
restricted attempt (budget `--rule-budget8`/8 of a probe) in which X's
children are cut to the first `left + 1` and child i spends i of the
`left` discrepancies (`Solver::disc_left`, `src/solver.rs`). As in idea
44, only a proved win is used, failures are never stored, and otherwise
the normal probe runs. Sound for the same reason: restricting the attacker
only loses proofs. Node counts with the option off are unchanged.

## Results (24 positions × 3 seeds, like idea 44 round 3)

Raw data: `results.txt`; positions: `positions.txt`; runner: `run.sh`.

| restricted attempt | geo-mean | better on | total | 8 largest (geo, better) | spread (off: 3.3x) |
|---|---|---|---|---|---|
| best 2 at every X move (idea 44) | 0.85x | 14/24 | 0.84x | 0.80x, 6/8 | 3.0x |
| LDS, D = 1 | 0.82x | 16/24 | 0.74x | 0.80x, 5/8 | 3.3x |
| LDS, D = 1, budget ×2 | 0.80x | 18/24 | 0.72x | 0.79x, 6/8 | 3.1x |
| **LDS, D = 2** | **0.74x** | 14/24 | **0.68x** | 0.76x, 7/8 | 3.4x |
| LDS, D = 2, budget ×2 | 0.69x | 15/24 | 0.77x | 0.71x, 7/8 | 3.7x |
| LDS, D = 3 | 0.86x | 12/24 | 0.71x | 0.79x, 5/8 | 2.8x |
| LDS, D = 4 | 0.89x | 14/24 | 0.83x | 0.80x, 6/8 | 3.0x |

About 13–15 % of the restricted attempts prove their probe. Running the
plain solver and LDS D = 2 side by side (2 cores, first result wins) would
cost 0.63x of the plain total.

## Findings

* **D = 2 is the sweet spot**: 26 % less work on average, 32 % in total,
  and better on 7 of the 8 largest positions. More discrepancies widen the
  attempt until it rarely finishes within its budget.
* Letting the search choose *where* to deviate beats every fixed pattern
  of idea 44 (best 0.85x there).
* The spread over seeds does not drop. The gain is in work, not in
  stability: the variance comes from df-pn above the probes.
* Not yet tested on the 10-stone proof jobs of idea 11.

Recommended for new jobs: `--rule-first 8 --rule-disc 2`.

## Round 2: LDS combined with other ideas (D = 2, same 24 × 3 runs)

New options: `--rule-ladder` with `--rule-first 8` runs iterative LDS
(D = 0, 1, 2, each with a third of the attempt budget);
`--rule-ddepth K` allows discrepancies only within the first K X moves of
the attempt (depth-bounded discrepancy search, Walsh 1997);
`--rule-killer` uses killer ordering inside the attempt only (in the main
search it costs +16 %, idea 11). The ladder of idea 44 counted the first
rung's nodes twice; fixed.

| LDS D = 2 combined with | geo-mean | better on | total | 8 largest (geo, better) | spread (off: 3.3x) |
|---|---|---|---|---|---|
| nothing | 0.74x | 14/24 | 0.68x | 0.76x, 7/8 | 3.4x |
| iterative LDS | 0.85x | 14/24 | 0.64x | 0.68x, 7/8 | 3.3x |
| discrepancies in the first 3 X moves | 0.75x | 15/24 | **0.62x** | 0.66x, 7/8 | 2.9x |
| discrepancies in the first 5 X moves | **0.59x** | 16/24 | 0.65x | **0.64x**, 6/8 | 3.7x |
| killer order inside the attempt | 0.67x | 16/24 | 0.63x | 0.78x, 6/8 | 3.2x |

The critical X decisions lie near the top of an attempt; deeper down the
solver's first move nearly always suffices, and deviations there only
spend budget.

`--rule-def` applies the same restriction to the defender instead and
accepts only defender wins: a disproof attempt, e.g. "O cannot win" with
`--attacker 1` (the draw direction). The restriction sits after the
null-move pruning, whose attacker wins would otherwise rest on cut moves.

### Defender-side LDS on "O cannot win" (12 positions × 3 seeds)

Same positions as above (first 12 of `positions.txt`), now with
`--attacker 1`: every one is a disproof ("O cannot win"), 4–10x larger than
the X-win proofs. Raw data: `results-defender.txt`; three runs hit the
20-minute limit and count as 6·10⁹ nodes.

| defender LDS | geo-mean | better on | total | spread (off: 2.9x) |
|---|---|---|---|---|
| **D = 1** | **0.69x** | 8/12 | **0.72x** | 2.4x |
| D = 2 | 0.75x | 10/12 | 0.86x | 2.6x |

Per position (D = 1): 0.29x to 1.13x; the largest (`79ac`) 0.49x. Here one
discrepancy is best, and the spread over seeds drops a little. This is the
direction a draw for X needs.

### Round 3: three-way combinations (attacker, 24 × 3 runs)

| LDS D = 2 with | geo-mean | better on | total | 8 largest (geo, better) | spread (off: 3.3x) |
|---|---|---|---|---|---|
| discrepancies in the first 3 X moves | 0.75x | 15/24 | **0.62x** | 0.66x, 7/8 | 2.9x |
| … first 4 X moves | 0.59x | 17/24 | 0.65x | 0.68x, 7/8 | 3.5x |
| … first 5 X moves | 0.59x | 16/24 | 0.65x | **0.64x**, 6/8 | 3.7x |
| first 3 + attempt-only killer | 0.54x | **18/24** | 0.72x | 0.67x, 7/8 | 3.6x |
| first 5 + attempt-only killer | **0.53x** | 17/24 | 0.72x | 0.64x, 6/8 | 3.3x |

The killer order helps the small and medium positions (geo-mean) but not
the totals, which the largest positions dominate. The depth bound K = 3–5
makes little difference. Plateau: about 0.55–0.6x on average and
0.62–0.65x in total, roughly halving the work of idea 44's best mix.

**Recommended for new X-win jobs:** `--rule-first 8 --rule-disc 2
--rule-ddepth 3` (best total, lowest spread).

### Round 4: defender-side combinations (12 × 3 runs)

| defender LDS | geo-mean | better on | total |
|---|---|---|---|
| **D = 1** | **0.69x** | 8/12 | **0.72x** |
| D = 1 + attempt-only killer | 0.70x | 8/12 | 0.84x |
| D = 2, discrepancies in the first 3 moves | 0.78x | 9/12 | 0.78x |
| D = 1, discrepancies in the first 3 moves | 0.83x | 8/12 | 0.85x |
| D = 2 | 0.75x | 10/12 | 0.86x |

Unlike the attacker side, nothing beats plain D = 1. A holding move for X
deep inside the attempt is often not the solver's first choice, so the
depth bound cuts useful deviations.

**Recommended for "O cannot win" jobs:** `--attacker 1 --rule-first 8
--rule-disc 1 --rule-def`.

### Round 5: a portfolio of seeds (same 24 × 3 runs, no new runs)

With more cores than open positions, several runs of the same position can
race, and the first proof counts. Cost of one run = mean over the 3 seeds;
cost of the race = the smallest of the 3 runs (3 cores). Both relative to
one run without LDS:

| setting | one run: total | geo-mean | first of 3 seeds: total | geo-mean |
|---|---|---|---|---|
| no LDS | 1.00x | 1.00x | 0.45x | 0.46x |
| D = 2, first 3 moves | 0.62x | 0.74x | **0.38x** | 0.37x |
| D = 2, first 4 moves | 0.65x | 0.60x | **0.38x** | **0.26x** |
| D = 2, first 5 moves | 0.65x | 0.61x | **0.38x** | **0.26x** |
| best mix of 3 settings, same seed | | | 0.49x | 0.46x |

Racing three seeds of an LDS setting gives about 2.6x in wall time over one
run without LDS, about 1.6x over one LDS run. Mixing settings is no better
than mixing seeds. A constant factor, as idea 15 expected for portfolios,
but free whenever cores would otherwise idle (32 cores, 10 open replies).

