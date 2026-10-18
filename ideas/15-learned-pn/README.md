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
