# 55 A learned value function: can a CNN say whether a position is won?

Yes, it can be trained — the solver labels positions exactly, so the data is
free — and the answer looks excellent until you control for what the solver
already knows. Then most of it disappears, and what is left is weakest
exactly where the search spends its nodes.

Idea 15 did this with logistic regression on 12 hand-crafted features
(test AUC 0.83–0.85) and found no gain when the prediction was used for
initial proof numbers. This note redoes it with raw board input and a small
3D CNN, on 10× more data and with a leak-free split.

## Data

`c43d dfpn --dump FILE` writes every settled df-pn node as
`x o moves result work` (hex bitboards). Running the 24 test positions of
ideas 45–54 with the job configuration (`gen.sh`) gives **381 342 distinct
positions, 12–48 stones, attacker wins 41 %**. Labels are exact: these are
positions the solver *proved*.

**The split must hold out whole runs.** One proof's dump is full of sibling
positions one stone apart, so a random 80/20 split lets the model memorise
neighbourhoods. All numbers below hold out 4 of the 24 proof runs
(43 152 test positions, 338 190 training).

## What the model scores, and what it is really using

| Model (held-out runs) | test AUC |
|---|---|
| stone count alone, as a raw score | 0.448 |
| **stone count + parity, logistic** | **0.919** |
| the 128 cell occupancies, no stone count | 0.901 |
| cells + stone count + parity | **0.945** |
| 3D CNN (2 conv layers, 24 channels, same input) | 0.920 |

0.945 looks much better than idea 15's 0.85 — but **stone count and parity
alone already give 0.919**. Almost all of the apparent skill is the zugzwang
parity law, which the solver has had as a rule since idea 26. The board
itself adds about 0.03.

The confound is visible directly in the data: at *even* stone counts (the
attacker to move) the attacker wins 71–95 % of the settled positions, at
*odd* counts 3–8 %. A dump of settled df-pn nodes is not a sample of
positions; it is a sample of *decisions the search made*, and that sampling
correlates with the result far more strongly than the stones do.

## The honest question: fixed stone count

At a fixed stone count, parity and count are constant, so the AUC is purely
"given these stones, does the attacker win?" (`exact.py`):

| stones | test n | attacker wins | AUC |
|---|---|---|---|
| 23 | 1087 | 3.5 % | 0.950 |
| 27 | 2771 | 4.7 % | 0.849 |
| 31 | 4306 | 3.4 % | 0.799 |
| 35 | 2900 | 3.8 % | 0.756 |
| 37 | 2464 | 5.2 % | 0.779 |
| 39 | 1980 | 5.5 % | 0.695 |
| 41 | 1409 | 6.9 % | 0.567 |
| 42 | 618 | 77.7 % | 0.512 |
| 43 | 849 | 8.0 % | 0.619 |
| 44 | 470 | 85.7 % | 0.599 |
| **weighted mean** | **42 086** | | **0.786** |

**The skill decays with the stone count and is near chance by 41–44 stones.**
Idea 15 measured that almost all depth-first nodes lie at 44–56 stones. So
the value function is weakest exactly where the nodes are, and strongest near
the root, where there are only a few thousand nodes and the solver's exact
rules already fire.

## The CNN does not beat logistic regression

Given one stone band (36–41), where it can only use spatial structure
(`band.py`, 157 836 training positions, 32 channels):

| | test AUC |
|---|---|
| logistic regression on cells | **0.908** |
| 3D CNN, epoch 0 | 0.855 |
| 3D CNN, epoch 1 | 0.854 |

The CNN is flat and behind. This is a plain numpy implementation with SGD, no
momentum, mean+max pooling, so a tuned network (Adam, residual blocks, more
epochs) would very likely pass 0.908 — the claim here is *not* that a CNN
cannot fit this. It is that the ceiling it would be climbing towards is the
0.786 of the previous section, and the gap to close is small.

## Where it could be afforded, and why that does not help

Cost matters more than accuracy here. One proof of `0fc3484b79a1`: 2 750
df-pn nodes and 4 055 349 probe nodes in 1.34 s, i.e. about 330 ns per node.
A 2-layer 32-channel net on a 4×4×4 board is roughly 3.5 M multiply-adds,
some microseconds per position even when optimised:

* at the 2 750 **df-pn nodes**: about 30 ms, a 2 % overhead — affordable;
* at the 4 M **probe nodes**: about 40 s, a 30× slowdown — impossible.

So a network can only run where idea 15 already put the learned model, and
that is where idea 15 measured "no consistent gain", for the reason it
states: *predicting who wins is not the same as predicting how expensive the
proof is*. This session reproduced that independently — idea 51's
`--pn-init-dist`, which feeds an exact win-distance into the initial proof
numbers, is one of the worst changes measured (geo 1.45, total 2.06).

## Conclusion

Training the net is easy and the data is free. The obstacles are all
downstream:

1. Most of the measurable accuracy is parity, which the solver already knows
   exactly rather than approximately.
2. What remains decays to near chance at 40+ stones, where the nodes are.
3. It is only affordable at df-pn nodes, which are 0.07 % of the search.
4. At those nodes it would feed proof numbers, and better win-prediction has
   twice been measured not to help them.

A policy network for move ordering avoids objection 4, but idea 53 found that
ordering inside the forcing corridor cannot matter (O has one reply there),
and idea 15 already fitted a conditional-logit policy on 13 features.

The one use not blocked by any of the four is as a **portfolio member**: a
differently-reasoning run is worth a core even when it is not better on
average (ideas 50, 51, 54), and a net-ordered run would be about as
independent as it gets. That is a real but modest prize, and it needs the
inference written in Rust first.

## Files

* `gen.sh`: generate labelled positions from a proof run.
* `train.py`: loader, 4×4×4 planes, numpy 3D CNN with backprop, logistic
  baseline, run-held-out split.
* `control.py`: the stone-count and parity controls.
* `exact.py`: AUC at a fixed stone count.
* `band.py`: CNN against logistic regression inside one stone band.

Raw dumps are ~16 MB per 24 runs and are not committed; `gen.sh` regenerates
them in about 20 minutes on 6 cores.
