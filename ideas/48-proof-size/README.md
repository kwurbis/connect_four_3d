# Idea 48 — How much does X's choice among winning moves cost?

Question: a proof is one X move at every X node and every O reply at every O
node. When X has several winning moves, the proof below can be small or
large. How far is a proof that follows the solver's move ordering from the
smallest proof, and does the gap grow with depth? This is the other half of
idea 47 (a cheap opening policy) and of idea 45 (LDS trusts the ordering).

## Method (`examples/proofsize.rs`)

* **Roots:** 206 positions with X to move that X wins, at K = 36 (36
  roots), 38 (60) and 40 stones (110), from cheap playouts (tactics, else
  the move score with a little noise). Roots whose exact solve needed more
  than 2·10⁷ positions were skipped.
* **Exact solve** of the whole game below each root, positions merged up to
  the 8 symmetries. Simple tactics only: a side that can win at once is a
  leaf, a side that must block has only the block, two open threats decide.
  No knowledge rules, so every proof runs to the completed line.
* **X policies.** All of them play only winning moves; they differ in which
  one X takes:

  | policy | X's winning move |
  |---|---|
  | min | the one with the smallest proof tree below (exact DP) |
  | order | the first in the solver's move ordering (move score) |
  | vcf | the first in order that wins within 2 more X moves, else order |
  | narrow | the one that leaves O the fewest replies, ties by order |
  | fast | the one with the quickest forced win, ties by order |
  | rand | a random one (fixed per position) |
  | zlaw | the first that the zugzwang law of idea 26 calls an X win |

* **Sizes.** Tree = all nodes of the policy's proof tree; DAG = its distinct
  positions. Win depth d = X moves until the line is complete when X hurries
  and O delays.
* **Pooling.** For every winning X position inside the solved trees (not
  only the roots), the policy's tree is compared with the smallest tree;
  geometric means per win depth (`#D` lines). DAG sizes are compared with
  the DAG of the min-tree strategy on a sample (up to 30 positions per depth
  and root, `#G` lines). `pool.py` pools the three data files
  (`raw-v1.txt` is an earlier run with only order, vcf and rand).

## Results

Proof tree / smallest proof tree (geometric mean over all winning X
positions with win depth d):

| d | positions | order | vcf | narrow | fast | rand | zlaw |
|---|---|---|---|---|---|---|---|
| 3 | 1.3·10⁷ | 1.35 | 1.21 | 1.13 | 1.03 | 2.19 | 2.22 |
| 5 | 5.9·10⁶ | 1.40 | 1.25 | 1.12 | 1.11 | 2.10 | 2.19 |
| 7 | 1.0·10⁶ | 1.56 | 1.37 | 1.16 | 1.26 | 2.96 | 2.97 |
| 9 | 64,190 | 2.11 | 1.63 | 1.29 | 1.41 | 6.80 | 5.71 |
| 11 | 1,091 | 2.77 | 1.99 | 1.61 | 1.56 | 16.8 | 14.0 |
| 12 | 60 | 2.82 | 2.23 | 1.93 | 1.77 | 19.4 | 21.8 |

Distinct positions (DAG) / those of the min-tree strategy (sample):

| d | positions | order | vcf | narrow | fast |
|---|---|---|---|---|---|
| 3 | 1,889 | 1.22 | 1.14 | 1.11 | 1.02 |
| 5 | 1,634 | 1.20 | 1.16 | 1.08 | 1.08 |
| 7 | 1,188 | 1.35 | 1.26 | 1.11 | 1.17 |
| 9 | 604 | 1.60 | 1.47 | 1.15 | 1.34 |
| 10 | 219 | 1.78 | 1.61 | 1.25 | 1.45 |
| 11 | 50 | 1.85 | 1.52 | 1.26 | 1.28 |

Growth of the gap per X move (tree from d = 5 to 11, DAG from d = 5 to 10):

| | order | vcf | narrow | fast | rand | zlaw |
|---|---|---|---|---|---|---|
| tree | 1.12 | 1.08 | 1.06 | 1.06 | 1.41 | 1.36 |
| DAG | 1.08 | 1.07 | 1.03 | 1.06 | | |

The roots themselves show the same picture with more noise: for the 30 roots
with d ≥ 8, grouped by d, order's proof tree is 3.4–9.6x the smallest (DAG
1.4–4.7x), narrow's 1.3–6.2x, fast's 1.2–2.9x.

## How often does the ordering's first move win?

`#F` lines of `raw-v4-k40.txt` and `raw-v4-k36.txt` (30 roots each; every
winning X position inside the solved trees that has a real choice, i.e. no
forced block). "First" = the ordering's first move wins; "share" = winning
moves / all candidate moves:

| d | 40 stones: first | share | a winner in the first 2 | 36 stones: first | share | a winner in the first 2 |
|---|---|---|---|---|---|---|
| 2 | 75 % | 65 % | 96 % | 71 % | 66 % | 93 % |
| 3 | 69 % | 69 % | 91 % | 64 % | 57 % | 88 % |
| 5 | 67 % | 65 % | 86 % | 63 % | 48 % | 80 % |
| 7 | 67 % | 61 % | 86 % | 68 % | 44 % | 81 % |
| 9 | 80 % | 67 % | 95 % | 70 % | 41 % | 80 % |
| 11 | | | | 77 % | 35 % | 82 % |

Close to the end most X moves win and the ordering is hardly better than a
random move. Further from the end (36 stones, longer wins) fewer moves win
(35–48 %) while the first move still wins about 70 % of the time: there the
ordering has real skill. This matches idea 20 (about 85 % of X's *safe*
moves win at 29–41 stones) and idea 21 (in hard positions at 20–30 stones
only 28 % win, often just one).

A plain depth-first search with the move-score order and an exact table
spends only 1.2–2.4x the nodes of its own proof's DAG (`#S` roots of
`raw-v3.txt`), against 20–200x for the real solver (idea 15).

## Where does the real solver's extra work go? (`--alt-class`)

`dfpn --proof-size --alt-class --alt-out FILE` walks the finished proof and
splits the stored work of X's unused alternatives at proof nodes by their
own table entry: proven, disproven, or left open. The open ones with the
most work were then solved alone (budget 4·10⁷ nodes, `alt-class.txt`):

| position | all work | alternatives proven | disproven | left open | open work checked | open: win | lose | unresolved |
|---|---|---|---|---|---|---|---|---|
| `0fc3484b79a1` | 9.7 M | 3 % | 6 % | 128 % | 85 % (10 moves) | 35 % | 19 % | 31 % |
| `0fc3484b79a3` | 11.5 M | 0.2 % | 21 % | 118 % | 83 % (40 moves) | 49 % | 12 % | 21 % |

(Work is stored as powers of two, so the shares add up to more than 100 %.)

The extra work is spent on X moves the search starts and then leaves open.
About half of it lies in moves that win; solved alone they cost 0.1–36 M
nodes (median 2.9 M), as much as a large part of the whole run. A fifth is
in losing moves, a quarter in moves that 4·10⁷ nodes could not settle. This
confirms idea 20 from the other side: the waste is hedging between winning
moves of very different cost (committing harder made it worse there), plus
the search for a winning move where few exist.

## Real solver: proof-size ordering in the probes (`--narrow W`)

The probes order X's moves by move score. `--narrow W` adds W × (16 − O's
replies after the move) for the attacker (O's replies counted as in the
DP: 0 after a double threat, 1 after a single threat, else every move not
directly below an X threat). 24 test positions of idea 44 (9 of them are
O replies below `0fc3484b79a`, the same kind of position as the open proof
jobs), settings of the proof jobs, relative to the same seed without the
option. Raw data for W = 2 and 10: `real-solver-narrow.txt`.

| W | runs | geo-mean | better on | total | 79a family (geo, total, better) | others (geo, total, better) |
|---|---|---|---|---|---|---|
| 1000 | 7 | 3.07x | 3/7 | 6.89x | | |
| 200 (narrow dominates) | 7 | 1.95x | 3/7 | 2.19x | | |
| 10 (tie-break), seed 0 | 24 | 1.04x | 13/24 | 0.89x | 0.70x, 0.68x, 8/9 | 1.32x, 1.36x, 5/15 |
| **2 (tie-break)**, 3 seeds | 72 | 0.93x | 40/72 | 1.40x | **0.77x**, 1.78x, 21/27 | 1.05x, 0.86x, 19/45 |

(W = 1000/200 count a run stopped at the node limit as 3·10⁹ nodes.) The
W = 2 total is spoiled by one run: `…79ac` seed 2 took 5.2·10⁹ nodes, 8.7x
the plain run (without it: total 0.69x, 79a family 0.56x). The tie-break
helps most runs below `0fc3484b79a` but adds a heavy tail. Combined with
LDS it adds nothing (idea 45, round 6).

**Re-measured on the endgame benchmark (idea 51).** The verdict above comes
from 24 proof positions, which cannot resolve an effect of a few per cent
(idea 52). On 1000 benchmark positions per difficulty `--narrow 4` gives
0.948 of the nodes at difficulty 33, and together with idea 51's
`--dist-order 4` it gives 0.931 — the two are nearly independent. So a weak
narrow term *is* a real improvement; it was the instrument, not the idea,
that said otherwise. Strong narrow ordering (W = 200, 1000) remains bad.

Strong narrow ordering puts forcing moves first, and most of them do not
win: the search pays more for refuting them than it saves on smaller
proofs. The plain search of `proofsize.rs` (`#S` lines, few roots) shows
the same: narrow-first is 0.4x on wins within 2 X moves, 2x on wins of 8–10
X moves.

## Findings

* **X's choice compounds.** Even with an oracle for winning moves, a proof
  that follows the move ordering grows 8–12 % per X move faster than the
  smallest proof, a random winning move 41 % per X move. Over the 20–25 X
  moves of a proof from 10 stones that is roughly 5–10x for the ordering and
  thousands for random choice.
* **Small proofs come from forcing play.** narrow (fewest O replies) and
  fast (quickest win) stay within 3–6 % per X move of the smallest proof.
  df-pn at the top is close to narrow (an AND node's proof number counts the
  open replies); the probes are close to order and vcf.
* **Cheap opening policies are expensive in proofs** (idea 47): a choice that
  ignores proof size (rand, zlaw) costs about 1.4x per X move.
* **Finding a winning move matters more than picking a small proof.** As a
  dominant ordering term, narrow made the real search 2–7x more expensive.
  As a tie-break (W = 2) it helps on the positions below `0fc3484b79a`
  (0.70x, 21 of 26 runs better) and on large positions, and is neutral on
  the rest.
* **Not a change of growth.** With a perfect choice the proof would be
  about 5–10x smaller; the growth per ply comes from O's replies.

## Caveats

* No knowledge rules: real proofs stop earlier, often at a zugzwang rule.
* min is the smallest tree, not the smallest DAG.
* The policies know which moves win; the real search has to find them.
* Measured at 36–40 stones; the opening may behave differently.
