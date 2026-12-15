# 49. Where X's move ordering errs: score gaps and move classes

LDS (idea 45) spends discrepancies by rank: the second move costs 1, the
third 2. Two questions about where the ordering is wrong:

1. Is the ordering less reliable when the top scores are close? Then ties
   should cost no discrepancy (`--rule-gap P`).
2. Most top moves are forcing (they leave X a threat on a playable cell).
   The solver's forcing search (`--vcf-or 4`) has already tried them
   before the ordering is used. Should quiet moves come first there
   (`--interleave`)?

## Method

Exact model: `examples/proofsize.rs K N SEED LIMIT gap` solves N X-win
roots at K stones exactly (as in idea 48), then looks at every winning
X-to-move position of the solves that has at least two candidate moves
(no forced block): 2.7 M positions from 60 roots at 40 stones, 14.9 M from
60 roots at 36 stones (13 more 36-stone roots needed over 2·10⁷ nodes and
were dropped). Order and scores as in the solver (`move_score`). d = X
moves to the win with best defence. Raw output: `model-k40.txt`,
`model-k36.txt`.

## Results: exact model

**How often the first move wins, by the lead of the top score over the
second:**

| top-two gap | 40 stones, d 2–3 | d ≥ 4 | 36 stones, d 2–3 | d ≥ 4 |
|---|---|---|---|---|
| tie | 64 % (a tied move wins: 95 %) | 59 % (89 %) | 72 % (96 %) | 60 % (89 %) |
| up to 10 % | 75 % | 70 % | 76 % | 74 % |
| 10–30 % (rare) | 98 % | 78 % | 72 % | 62 % |
| over 30 % | 69 % | 65 % | 60 % | 51 % |

Only a small lead (up to 10 %) is fairly reliable. Ties are weak (and
then a tied move nearly always wins), and so are big leads, which almost
always mean a forcing move on top: at 36 stones a big lead is the least
reliable case (51–60 %).

**Discrepancy schemes:** share of positions where a winning move costs 0
(and at most 1) discrepancies, with the mean number of moves the scheme
allows at cost 0 (and at most 1):

| scheme | 40 stones, d 2–3 | d ≥ 4 | 36 stones, d 2–3 | d ≥ 4 |
|---|---|---|---|---|
| rank (LDS) | 69 / 92 % (1 / 2 moves) | 65 / 80 % (1 / 2) | 68 / 91 % (1 / 2) | 58 / 81 % (1 / 2) |
| ties free (P = 0) | 77 / 96 % (1.3 / 2.5) | 73 / 89 % (1.5 / 2.7) | 74 / 94 % (1.4 / 2.5) | 64 / 86 % (1.3 / 2.5) |
| within 10 % free | 82 / 96 % (1.7 / 2.7) | 77 / 89 % (1.8 / 2.8) | 79 / 95 % (1.9 / 2.8) | 68 / 87 % (1.6 / 2.7) |
| best of each class free | 91 / 99 % (1.9 / 3.6) | 81 / 96 % (2.0 / 3.7) | 87 / 99 % (2.0 / 3.8) | 81 / 96 % (2.0 / 3.8) |

At the same number of allowed moves, no scheme beats the plain rank: rank
with 2 moves covers 80–92 %, the class scheme with 2 moves 81–91 %, and
"ties free" lies on the rank curve between 1 and 2 moves.

**After a failed forcing search** (no X win within 4 threats, where the
probes fall back to the ordering): first move wins / a winner among the
first two:

| order | 40 stones, d 2–3 | d ≥ 4 | 36 stones, d 2–3 | d ≥ 4 |
|---|---|---|---|---|
| solver (forcing moves mostly first) | 58 / 81 % | 65 / 80 % | 54 / 77 % | 58 / 81 % |
| quiet moves first | 86 / 99 % | 63 / 88 % | 83 / 96 % | 64 / 85 % |
| interleaved (quiet, forcing, quiet, …) | 86 / 92 % | 63 / 81 % | 83 / 89 % | 64 / 81 % |

In the model, once the forcing search has failed, the best quiet move is a
much better first guess for short wins (54–58 % → 83–86 %); for longer
wins it is mixed (40 stones 65 → 63 %, 36 stones 58 → 64 %).

## Results: real solver

`--xcls` counts the attacker children the probes search, by class
(`probe-classes.txt`, three positions, plain settings, seed 0):

| child | tried | won | nodes per try |
|---|---|---|---|
| quiet, first child | 0.8–1.2 M | 38–51 % | 9–12 |
| quiet, later child | 1.5–2.0 M | 10–12 % | 13 |
| forcing, first child | 0.5–0.6 M | 18–42 % | 9–10 |
| forcing, later child | 0.4–0.5 M | 10–12 % | 10–12 |

`--interleave 1` (quiet before forcing, alternating), seed 0 of the 24
test positions of idea 44 (`real-solver-interleave.txt`): **1.89x** work
on average (total 2.44x), better on 4 of 24. Quiet moves strictly first
(`--interleave 2`, 7 positions): 1.78x, better on 1 of 7. The model's
better first guess does not carry over to the real search.

Where the extra work goes, on `…763eeea8a1` (4.6x, `probe-classes-interleave.txt`):
the cost per tried child stays at 4–13 nodes, but df-pn needs 3.7x more
of its own nodes (39,863 against 10,649) and the probes try 4.6x more X
children. The probes fail more often, so df-pn has to expand more. The
quiet first child wins as often as before (38 %), but the children after
it win less often (quiet 5 % instead of 12 %). Most probe nodes also lie
far from the 36–40 stones of the model.

`--rule-gap 0` (LDS D = 2 in the first 3 X moves, ties free), seed 0 of
the 24 positions (`real-solver-gap.txt`): 1.02x against the same LDS by
rank (total 1.05x, better on 9 of 24). As the model said, no gain.

## Findings so far

* **The ordering errs at ties and at large leads** (forcing moves); only
  small leads are fairly reliable.
* **Freeing ties buys nothing over rank at equal width** in the model, and
  nothing in the real solver (1.02x).
* **Quiet-first is a better first guess in the model but 1.9x worse in
  the real solver.** Accuracy of the first move is not the cost of the
  search.
