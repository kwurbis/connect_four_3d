# Idea 15 — Learned initial proof numbers, randomization, and where probes spend their work

Code: `src/dfpn.rs` (`pn_features`, `Dfpn::heur`, `Dfpn::seed`, `Dfpn::dump`,
`Dfpn::hist`, `Dfpn::rule_hist`); `c43d dfpn` options `--heur FILE --heur-k K`,
`--seed S`, `--dump FILE`, `--hist`, `--rules-min N`, `--log FILE` (seed both
tables with proven results), `--keep` (one pair of tables for several
positions). Feature extraction: example `pn_features` (`features.rs`),
fit: `fit.py`.

## Where df-pn with probes spends its work

`0fc3484b79ac` (12 stones, ε = 2, mobility, probe 1024): 190,000 df-pn
calls and 170,000 probes. The df-pn tree reaches 46 stones. Probes on
positions with 14–32 stones succeed only 11–27 % of the time; from 37 stones
on, more than half succeed.

Inside the probes (`0fc3484b79a2`), almost all depth-first nodes lie at
44–56 stones: a probe from a 20-stone position dives 30 plies. The knowledge
rules fire from about 31 stones on: the odd-threat rules at 5–30 % of
the checked positions, pairing at 1–75 %. Below 30 stones they essentially
never fire, but there are so few checks there that skipping them
(`--rules-min`) saves nothing.

## Learned initial numbers (df-pn+ style)

Data: every position settled during three df-pn runs (88,000 positions,
`--dump`): stones, result, work. Features (X's view): candidate moves, X
threats on X's rows (z = 0, 2) and on O's rows, O threats on both, threats
directly above a playable cell, live lines with 1 and 2 stones for each side.

Logistic regression per side to move, 80/20 split:

| side to move | positions | X wins | test AUC |
|---|---|---|---|
| X | 37,186 | 86 % | 0.83 |
| O | 46,411 | 14 % | 0.85 |

The strongest single features are X threats on X's rows (AUC 0.61–0.64),
X lines with two stones (0.62–0.65), and O lines with two stones (against
X). So the model predicts outcomes well.

Used as initial numbers, pn = 1 + K·(−ln p), dn = 1 + K·(−ln(1 − p)),
alone or multiplied with the mobility numbers (`test1.txt`, M nodes):

| position | mobility | heur K=1 | heur K=3 | mob×heur K=0.5 | mob×heur K=1 |
|---|---|---|---|---|---|
| `0fc3484b79a1` | 6.2 | 9.6 | 14.9 | **2.6** | 6.6 |
| `0fc3484b79a2` | 5.2 | **2.8** | 10.6 | 3.1 | 3.0 |
| `c4518ec6050c7b73643b` | **7.1** | 7.7 | 29.5 | 121.7 | 21.9 |
| `1836787f365ed977a48d` | **54.5** | 212.4 | 109.8 | 119.7 | 148.3 |

No consistent gain. Predicting *who wins* is not the same as predicting
*how expensive the proof is*, and df-pn's cost hinges on the latter.

## Randomization: the costs are heavy-tailed

`--seed S` multiplies each move's ordering score by a factor in [0.5, 1.5)
hashed from (position, move, S), so revisits see the same order. Eight
seeds each (`seeds.txt`, M nodes):

| position | costs over 8 seeds | max / min |
|---|---|---|
| `0fc3484b79a1` | 7.0 25.9 20.2 11.0 22.3 11.3 17.5 11.0 | 3.7 |
| `0fc3484b79a2` | 49.8 5.1 2.6 33.8 115.3 13.5 4.9 39.6 | 44 |
| `c4518ec6050c7b73643b` | 7.0 8.5 19.5 35.0 9.0 30.9 6.5 7.0 | 5.4 |

The cost of a df-pn proof is a heavy-tailed random variable, and the
spread at a single node is as large as the effect of any tuning parameter.
Consequences:

* Parameter comparisons on a few positions are mostly noise; earlier
  "best settings" (idea 14) should be read with that in mind.
* For hard positions, racing several seeds or settings (a portfolio) or
  restarting with growing budgets (Luby et al.) bounds the expected cost by
  a small factor of the good runs. It cannot give orders of magnitude.

## Sharing tables between sibling positions

Proving `0fc3484b79ac` first and then `0fc3484b79a0` in the same tables
(`--keep`) did not finish `a0` faster than a fresh run (the run was cut at
the 30-minute limit, past the fresh time). Transpositions between O's
sibling replies are too few to matter.

## Replacement policy of the proof-number table

`C43D_PN_POLICY=1` ranks entries by work only (proven entries get one extra
unit) instead of always keeping proven entries. With a 2 MB table on
`0fc3484b79ac`: 6.0·10⁸ nodes against 1.4·10⁹; with 4 MB: 7.2·10⁸ against
3.5·10⁸. No clear winner (see the variance above).

## How much of the work ends up in the proof?

`--proof-size` walks the finished proof in the table: at X nodes the first
proven child, at O nodes all children; positions settled by a probe are
leaves, costed by their stored work (2^w, an overestimate of up to 2x).

| position | all work | df-pn nodes in proof | leaves | probe nodes in leaves | share of all work |
|---|---|---|---|---|---|
| `0fc3484b79a2` | 5.2 M | 395 | 177 | 25 k | 0.5 % |
| `0fc3484b79a1` | 6.2 M | 991 | 596 | 295 k | 4.8 % |
| `c4518ec6050c7b73643b` | 7.1 M | 299 | 198 | 39 k | 0.6 % |
| `0fc3484b79ac` | 259 M | 9,996 | 5,538 | 2.3 M | 0.9 % |

**More than 95 % of the work is search outside the final proof.** Almost all
of it goes into X's alternatives at proof nodes: the stored work of the
unused X moves at proof X-nodes adds up to about the whole run (122–158 %,
inflated by the 2^w rounding). The current move ordering ranks the proof move
first at only 28–50 % of the proof X-nodes (`0fc3484b79ac`: rank
histogram 778, 460, 321, 210, 189, …).

### Upper bound: an oracle X policy

Re-proving each position with its own proof's X moves as hints
(`--hints proof.txt --hint-factor 1000`: the hinted child first, the
others' initial proof numbers ×1000):

| position | normal | with the oracle policy | gain |
|---|---|---|---|
| `0fc3484b79a1` | 6.2 M | 1.13 M | 5.5x |
| `c4518ec6050c7b73643b` | 7.1 M | 0.39 M | 18x |
| `1836787f365ed977a48d` | 54.5 M | 9.2 M | 5.9x |
| `0fc3484b79ac` | 259 M | 17.2 M | 15x |

So knowing X's moves is worth 5–18x per position. That is the
headroom; the question is how to get such a policy without the proof.

### Attempts at a policy (all negative)

* **Learned policy** (`policy.py`, conditional logit over the candidates
  at 4,239 proof X-nodes): top-1 accuracy 53 % against 24 % for the
  current ordering, mean rank 1.3 against 3.0 on held-out nodes. The
  strongest features are forcing moves: a new immediately playable threat
  (+2.5) and a move directly below one's own threat (+3.0, forcing O to
  block). Used as ordering (`--policy`) the proofs get *more* expensive:
  in df-pn only 0.9–2x worse, also inside the probes (`--probe-policy`)
  1.3–7x worse. The labels are the moves the baseline happened to prove
  first, not the moves with the cheapest proofs, and forcing-first sends the
  search into expensive forcing lines.
* **Transfer from a sibling proof** (positions differing only in O's 12th
  move; `--hints` with the two differing columns masked): exact matches
  hit only 42–91 nodes and change nothing; nearest-neighbour matches
  (`--hint-dist 2..6`) make `0fc3484b79a1` 1.2–7x more expensive. After a
  few plies the sibling trees want different X moves.

## X at least draws vs X wins

Proving "O cannot win" (attacker O) is not cheaper than "X wins":
`0fc3484b79a1` 6.8 M vs 6.2 M, `0fc3484b79a2` 5.7 M vs 5.2 M,
`0fc3484b79ac` 1.23 G vs 0.26 G (`draw_vs_win.txt`). The pairing rules only
help when X is the attacker.

### Oracle hints at both levels, and proof skeletons

`--record-out FILE` writes every winning X move found by the probes plus the
df-pn proof moves; `--probe-hints` makes the probes try hinted moves first.

* **Oracle at both levels** (hints from the position's own run):
  `0fc3484b79a1` 0.77 M against 1.12 M with df-pn-level hints only and
  6.2 M without: inside the probes, hints add only 1.45x.
* **Proof skeletons.** Prove X wins against a weakened O that may only play
  its k best moves (`--defender-limit k`, unsound, only used to generate
  hints; the skeletons cost 10³–10⁶ nodes), then prove the real position
  with the skeleton's X moves as hints (`skeleton.txt`):

  | position | normal | k = 2 | k = 3 | k = 5 |
  |---|---|---|---|---|
  | `0fc3484b79a1` | 6.2 M | 903 M | 6.2 M | 6.2 M |
  | `c4518ec6050c7b73643b` | 7.1 M | 5.0 M | 0.66 M | **0.55 M** |
  | `1836787f365ed977a48d` | 54.5 M | 49 M | 110 M | 65 M |

  (strong hints, factor 1000). With soft hints (factor 2–4) the costs
  equal the unguided ones within ±2 %, except a 2.9x loss on `1836787…`.
  A weakened O loses to moves that the real O refutes. When the
  skeleton's moves happen to be right, the gain approaches the oracle
  (13x). When they are wrong, df-pn commits to them and loses up to 150x.
  Unusable as a general method; at most one member of a portfolio.
