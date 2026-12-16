# 53 The shape of a proof: a forcing corridor and one branching node

Idea 52 ended on the question the measurements kept pointing at: *why* does
no move-ordering change help? This note answers it by looking at where a
proof actually spends its nodes, instead of at aggregate node counts.

## The shape

Walk the move ordering's first choice for X, and ask after each X move how
many of O's 16 replies are real — a reply costs more than 1000 nodes, rather
than being refuted on the spot. On the 24 test positions (`shape.txt`,
`chain2.sh`):

| Forcing X moves before the first branching node | Positions |
|---|---|
| 1–2 | 2 |
| **3** | **11** |
| **4** | **9** |
| 5–6 | 2 |

| Real O replies at that node | Positions |
|---|---|
| 0 (X's move wins outright) | 2 |
| 2–4 | 9 |
| 5–9 | 7 |
| 11–16 | 6 |

**Twenty of 24 proofs open with a corridor of 3–4 X moves in which O has
exactly one legal answer.** X plays a threat, O must block it, X plays the
next threat. Then the corridor ends at a single node where O has a real
choice, at 19–20 stones.

## Why this makes move ordering irrelevant

Inside the corridor there is nothing to order: O has one reply, so the
branching factor is 1 and the subtree below each corridor node is the same
whatever order the moves were generated in. The ordering's only real decision
is *which corridor to enter* and *what to play at the node where it ends*.

That is exactly the split between the experiments that failed and the ones
that worked:

| | Changes | Result |
|---|---|---|
| ideas 48, 49, 51 (`--narrow`, `--interleave`, `--rule-gap`, `--dist-order`, `--pn-dist`) | the order *within* a node | neutral (idea 52) |
| idea 45 (LDS) | how many times the search may leave the corridor at all | 0.75 geo / 0.62 total |
| idea 50 (root split) | which corridor is entered | 0.47 geo / 0.61 total on 2 cores |

Reordering is a no-op where the branching factor is 1, and there is not much
left to reorder where it isn't.

## Where the nodes are

Solving each branch at the corridor's end separately
(`branch-costs.txt`), with a 2.5·10⁸ node cap:

* **`…75119c02fd`** (11 real replies, all X wins): costs 4.4·10⁷, 2.6·10⁷,
  7.2·10⁶, 4.2·10⁶, then seven replies at 3–6·10⁴. **Two replies of 11 are
  85 % of the work**, and their sum (8.2·10⁷) is most of the whole proof
  (1.39·10⁸).
* **`…79ac`** (9 real replies): six of them come back `Some(false)` — X does
  *not* win after them. **X's first-ranked move at the end of the corridor
  loses**, and two more replies are still unresolved at the cap. The corridor
  was a dead end, and the proof has to leave it.

So the tail of idea 52 is not a uniformly harder tree. It is one or two
sub-positions, or a corridor that ends in a refuted move.

## A lever that is real but small, and a heuristic that does not reach it

When the corridor's last move loses, the search must find one O reply that
refutes it. At `0fc3484b79ac44652e8` the refuting replies cost, solved alone:
5.9·10⁶, 1.6·10⁷, 1.7·10⁷, 2.2·10⁷, 4.1·10⁷, 1.3·10⁸. Picking the first one
instead of the last is a 22× difference, so there is a real lever in the
order of the *defender's* replies — which every experiment in ideas 44–51
left alone, since they all tuned the attacker's.

The lever turns out to be mostly already taken. Refuting that node costs
**2.16·10⁷** with the current ordering against an ideal of 5.9·10⁶, i.e. the
headroom is 3.7×, not 22×.

`move_score` ranks a defender's replies purely by the lines they build for
the *defender* and has no blocking term at all, so the obvious fix is to add
one. `--def-block W` adds `W/16` of what the cell is worth *to the attacker*
(`cell_value` in `src/solver.rs`, the idea-51 weighting applied to the other
side's stones). It makes things worse everywhere:

| | refuting `…79ac44652e8` | 79ac | 75119c02fd | 79a7 | 7a9d23cb80a8 |
|---|---|---|---|---|---|
| off | 2.16·10⁷ | 3.07·10⁸ | 1.39·10⁸ | 1.67·10⁸ | 5.97·10⁷ |
| `--def-block 4` | 1.39·10⁸ | 2.73·10⁸ | 1.79·10⁸ | 2.56·10⁸ | 9.59·10⁷ |
| `--def-block 16` | 8.20·10⁷ | 3.98·10⁸ | 2.07·10⁸ | 2.07·10⁸ | 1.55·10⁸ |

The reason is visible in the structure above: at an AND node inside a
*winning* subtree every defender reply has to be proven anyway, so reordering
them cannot save work — it only costs the extra scoring and disturbs the
table. The ordering matters only at the few AND nodes that refute, and those
are a small part of the tree. `--def-block` is off by default.

## A prediction that failed

If the corridor is what the discrepancy bound protects, then each position
should be fastest at `--rule-ddepth` equal to *its own* corridor length — a
3-move corridor wants D = 3, a 4-move corridor wants D = 4. It does not:
**6 of 24 positions match, against 4.8 expected by chance**, and setting
D per position from the measured corridor length (geo 0.98, total 1.07) is
no better than the fixed D = 3. The sweep is in
`ideas/52-cost-distribution/ddepth-sweep.txt`.

So the corridor explains why reordering *within* a node is a no-op, but it
does not explain how far the search should be allowed to leave the corridor.
An oracle over D is worth 0.68 geo, and this was the obvious candidate
predictor for it.

## What this says to try next

The corridor is chosen by "play a threat", and ideas 48 and 49 already showed
that most forcing moves do not win. A proof that walks 3–4 forcing moves and
then finds its last move refuted has paid for the whole corridor. The
promising direction is therefore not ordering but **corridor selection**:
deciding which forcing sequence to walk before walking it, which is what
idea 45's discrepancy bound and idea 50's root split both approximate from
outside. A direct version — scoring a whole forcing sequence rather than
single moves — has not been tried.

## Files

* `chain2.sh`, `replies.sh`, `run.sh`: walk the corridor, enumerate replies,
  solve one position with a cap.
* `shape.txt`: corridor length and branching width for the 24 positions.
* `branch-costs.txt`: each branch at the corridor's end, solved alone.
* `def-block.txt`: the `--def-block` runs.

## Caveats

* "Real reply" is a 1000-node threshold, which separates "refuted at once"
  from "needs a search" but is not a property of the game.
* The branch costs are capped at 2.5·10⁸ nodes; two branches of `…79ac` did
  not finish, so its concentration is a lower bound.
* The corridor is a property of *this* ordering, not of the position: it is
  what the solver walks first, which is the point.
