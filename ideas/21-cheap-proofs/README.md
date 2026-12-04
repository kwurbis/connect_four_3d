# Idea 21 — Predicting which X move has the cheapest proof

Idea 20 ended with the observation that an X policy should predict which
winning move has a *small proof*, not which move wins. This is a
feasibility check: how far from the perfect choice are cheap orderings?

## Data (`movecost.rs`)

X-to-move positions that X wins, taken from searched positions of proofs
(`Solver::sample_moves`). Every safe X move is solved separately with a
fresh 64 MB table and full rules; recorded are the result, the node count
(budget 10⁷) and 12 cheap features: move score, forcing, O's safe replies,
X threats, new z = 2 threats, O threats, height, a parity rule firing,
a 1,000-node probe (won / lost / open), and counts of X two-lines, O live
lines and O two-lines.

* `data_line12.txt`: proof of `0fc3484b79a2`, 50 positions each at 20, 24
  and 28 stones (122 with a resolved win), 1,683 moves.
* `data_hard.txt`: the 10 X-to-move X-win positions of the random-play
  sample (18–26 stones) plus searched positions 2 and 4 stones deeper with
  subtrees ≥ 10⁴ nodes, 543 moves.

## Measure (`analyze.py`)

The cost of an ordering is the cost of searching moves in that order until
the first win; losing or unresolved moves cost their full search. Oracle:
the cheapest winning move. Also simulated: iterative widening with kept work
(every unresolved move gets weight · 1000 · 4^k nodes in round k), the
hedging that df-pn and the probes do. "learned": logistic P(win) plus
least-squares log cost on the features, 5-fold cross-validated by position,
ordered by expected cost.

## Results

**Easy positions** (most of the line proof's searched positions): the
median cheapest winning move costs 1 node. Moves that a 1,000-node probe
settles first, then any ordering: 1.0–1.5x of the oracle (geometric mean).
df-pn's probes already do this.

**Hard positions** (cheapest winning move > 1,000 nodes; 33 positions at
20–30 stones, median cheapest win 2·10⁶ nodes). These look different from
the deep positions of idea 20: only 28 % of the X moves win (123 of 480
moves unresolved at 10⁷ nodes), often just one.

| ordering | cost / oracle (geomean) | total / oracle total |
|---|---|---|
| solver's move score | 3.08 | 1.99 |
| probe win first, then move score | 3.08 | 1.99 |
| most X threats | 3.16 | 2.16 |
| learned (expected cost) | 3.38 | 2.60 |
| fewest O replies (df-pn's mobility) | 3.66 | 2.66 |
| fewest O live lines | 5.82 | 4.20 |
| random | 9.13 | 5.24 |
| widening, uniform | 9.41 | 9.31 |
| widening, weight 2^-rank by move score | 4.49 | 3.37 |
| widening, weight 4^-rank by learned | 3.56 | 3.01 |

## Findings

* **Romen's move score is already a good predictor.** It is 3x from the
  oracle on hard positions and 3x better than random. Nothing of the 12
  cheap features improves on it; the cross-validated model is slightly
  worse.
* **The per-decision headroom is about 2–3x** (sequential) or 3.5–4.5x
  (hedged widening), compounding over the X decisions of a proof. That
  is consistent with the 5–18x oracle gain of idea 15.
* **Hard positions are hard because few moves win**, not because of
  differences in cost among many winning moves. Predicting the cheap proof
  needs search information (probes, df-pn's numbers), which is what df-pn
  already uses. Static features do not carry it.

Verdict: negative. A cheap static predictor of proof cost does not beat the
existing ordering. The remaining headroom can only be bought with search.
