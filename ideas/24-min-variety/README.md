# Idea 24 — The X strategy that forces the fewest distinct positions

Question: which strategy for X leaves the fewest distinct positions (orbits
under the 8 symmetries), whatever O plays? Idea 17 minimized the number of
O move *sequences*; here the target is the number of distinct *positions*,
so X can also profit from O's different moves leading to the same position.

Code: `variety.rs` (example `variety`). Level k is the set of distinct
positions with 2k stones and X to move that X's strategy cannot avoid. X
makes one move per position, every O reply gives a position of the next
level. Lines in which X can win at once end (not counted). X never lets O
win at once if it has another move; "X loses" counts positions where it has
no such move. `SOLVE=n` solves n positions of the last level (full rules,
forcing sequences, `LIMIT` nodes each).

## Strategies and results

| stones | all moves (no strategy) | best move by move ordering | follow-up | joint minimization | **joint minimization, started from move ordering** |
|---|---|---|---|---|---|
| 2 | 36 | 10 | 10 | 10 | 10 |
| 4 | 2,925 | 80 | 136 | 70 | 70 |
| 6 | 129,018 | 244 | 1,116 | 135–165 | 184 |
| 8 | 3,726,325 | 1,040 | 6,940 | 985–1,112 | 747 |
| 10 | | 2,977 | 36,802 | 2,757–3,104 | 1,697 |
| 12 | | 9,988 | | 13,708 | 5,058 |
| 14 | | 33,824 | | 41,257 | 10,676 |
| 16 | | 127,903 | | 111,532 | 22,483–28,580 |
| 18 | | 536,107 | | 325,732 | 79,877–98,496 |
| 20 | | | | | 303,792–340,125 |
| 22 | | | | | 1,199,578 |

(Ranges: repeated runs; ties between moves are broken by cell index, which
depends on the representative of an orbit, so runs differ slightly.)

* **Joint minimization**: X's moves for all positions of a level are chosen
  together (local search: each position in turn takes the move that adds the
  fewest new positions, given the others' choices, until nothing changes).
* **Follow-up is the worst strategy here** (36,802 at 10 stones): answering
  on top of O makes no threats, so O stays free. Threats are what narrow the
  game: the move ordering scores moves that create threats highest, and the
  best result starts from it.
* **Growth**: with the best strategy the number of positions grows about
  3.5–4x per move pair from 16 stones on, against about 30x without a
  strategy. A forced reply counts once, so threats cut O's 16 choices to a
  few, and transpositions merge part of the rest.
* **Funnel of idea 17 for comparison**: at 10 stones 6,634 O sequences
  (minimum over strategies of the sequence count); the best strategy here
  needs 1,697 distinct positions.

## Does X still win?

Samples of the last level, 40 positions each, 5·10⁷ nodes per position:

| stones | positions | X wins | X does not win | unresolved |
|---|---|---|---|---|
| 20 | 303,792 | 13 | 7 | 20 |
| 22 | 1,199,578 | 32 | 4 | 4 |

The strategy only narrows the game; it does not look at the result. About
80–90 % of its positions at 22 stones are X wins, 10–18 % are not (the
"X loses" column of the runs: 141–581 positions per level in which O has a
double threat). So it is not a winning strategy as it stands.

## What it would mean

If X's choices were repaired so that every position is a win, a proof of
the game would be: about 1.2·10⁶ positions at 22 stones at about 10⁷ nodes
each (the solved samples), about 10¹³ nodes, the low end of the earlier
estimates (10¹³–10¹⁶), and a task that splits into a million independent
jobs. The open question is the cost of the repairs: each non-win sends the
choice back to an ancestor, where another X move adds positions.

## Repair: the fewest positions among winning strategies

`variety greedy-win`: as before, but X may only choose moves that are
proven to win (each candidate after X's move is solved; full rules and
forcing sequences, one shared 2 GB table, 4 threads; budget `LIMIT` at 28+
stones, doubling per stone below; candidates in move order, at most
`MAXWIN` winning ones kept per position). Every position the strategy
reaches is then an X win, and the checks together are a proof of the root.
The cost of the repair is the difference to the unconstrained strategy
(`greedy-score`) from the same root.

Root `75c21aeefdf19b0510` (18 stones, X wins; df-pn needs 4.5·10⁷ nodes):

| stones | 20 | 22 | 24 | 26 | 28 | 30 |
|---|---|---|---|---|---|---|
| unconstrained | 1 | 1 | 1 | 14 | 52 | 166 |
| … of which X wins (all solved) | | | | 9 | 38 | 148 |
| winning only, `MAXWIN=3` | 1 | 1 | 15 | 79 | 275 | 1,039 |
| winning only, `MAXWIN=8` | 1 | 1 | 15 | 79 | 245 | 963 |

Root `d39f78ed46d0abfd151f57` (22 stones, X wins):

| stones | 24 | 26 | 28 | 30 | 32 |
|---|---|---|---|---|---|
| unconstrained | 1 | 1 | 1 | 12 | 22 (19 X wins) |
| winning only, `MAXWIN=3` | 1 | 1 | 1 | 12 | 52 |

Findings:

* **The unconstrained strategy is not winning**, not even from won
  positions: 5 of 14 positions at 26 stones, 14 of 52 at 28 and 18 of 166
  at 30 are not X wins. The narrowest forcing line runs into positions X
  does not win.
* **Repair costs a factor of 2.4–6 in positions over 10–12 stones of
  depth**, mostly at one point: where the forcing line fails, the winning
  move leaves O more replies (here 1 → 15 at 24 stones). After that both
  grow at about the same rate, 3.5–4x per move pair. More winning
  candidates per position (`MAXWIN=8`) help little (−7 %).
* **As a proof method it is expensive**: building the winning strategy for
  `75c21aeefdf19b0510` to 30 stones took 6.5·10⁸ nodes of checks, against
  4.5·10⁷ for a complete df-pn proof. Checking every candidate separately
  is wasteful; df-pn shares that work.

Extrapolation (rough): if the repair factor compounds per ~10 stones as
measured, the winning strategy from the empty board would need about
6–40x the 1.2·10⁶ positions at 22 stones, so 10⁷–5·10⁷ positions, or
10¹⁴–5·10¹⁴ nodes at about 10⁷ nodes each. That is inside the earlier
range of 10¹³–10¹⁶, not below it. And the X moves near the top can only be
chosen with proofs of 10–14-stone positions, which is the hard part
anyway.

## Heuristic funnel, solve, repair (`funnel_repair.rs`)

Instead of repairing a blind funnel, the funnel is guided from the start:
every candidate X move gets a short probe of the solver (`HEUR` nodes at
30+ stones, doubling per stone below, at most 10⁷). A refuted move is
dropped; a proven move leaves no positions behind; among the rest the moves
of a level are chosen together to keep the next level small. Then every
position of the last level is solved exactly, and failures are repaired
bottom-up (other moves of the position solved directly; if none wins, the
failure moves up). All solves share one 2 GB table, 4 threads. Total cost
against a direct df-pn proof (`--eps 2.0 --vcf-or 4 --vcf-sib`):

| root (df-pn nodes) | funnel to | `HEUR` | positions at the last level (X wins) | nodes: probes + leaves + repairs | vs df-pn |
|---|---|---|---|---|---|
| `75c21aeefdf19b0510` (4.5·10⁷) | 30 | 0 | 166 (148) | 0 + 1.1·10⁷ + 1.2·10⁸ = 1.3·10⁸ | 2.8x more; the repair went up to the root |
| | 30 | 2,000 | 2,768 (2,052) | 0.8 + 8.4 + 3.3 = 12.5·10⁸ | 28x more |
| | 30 | 20,000 | 57 (49) | 1.8 + 0.4 + 0.2 = 2.4·10⁸ | 5.4x more |
| | 34 | 20,000 | 408 (344) | 1.8 + 0.4 + 0.5 = 2.7·10⁸ | 6.0x more |
| | 30 | 100,000 | 0 (the probes proved everything) | 1.7·10⁸ | 3.8x more |
| `d39f78ed46d0abfd151f57` (5.2·10⁷) | 32 | 20,000 | 0 (proved by probes) | 3.9·10⁷ | 0.74x |
| | 32 | 100,000 | 0 (the root's first move proved) | 5.4·10⁶ | 0.10x |
| `0fc3484b79ac` (2.8·10⁸, 60 s) | 22 | 20,000 | 60 (57, 1 unresolved) | 9.5·10⁸ + 7.2·10⁹ + > 1.7·10⁹ (stopped after 20 min) | > 35x more |

* **Weak probes make it worse**: they refute exactly the narrow forcing
  moves, and what is left admits more O replies (2,768 instead of 166
  positions).
* **Strong probes make the funnel disappear**: they prove the subtrees
  themselves, and the method becomes a budgeted depth-first search. The one
  case that beats df-pn (`d39f…`, a single probe at the root) is the known
  heavy-tail luck of probe order, not the funnel.
* **On a hard root it loses clearly.** A fixed funnel expands every O reply
  to a fixed depth and solves each leaf on its own; df-pn spends its
  effort where the proof is hard and settles most of the tree with short
  probes. 60 leaves at 22 stones cost 7·10⁹ nodes, 25 times the whole df-pn
  proof.

Verdict: the funnel structure is useful to split a proof into independent
jobs, but it costs several times the nodes of df-pn. A better use would be
the other way round: cut a finished df-pn proof into its leaves for
parallel verification.

## Positions per level and the cost of solving them

`STATS=10:8:1e9,12:8:1e9,14:8:1e9,16:12:5e8,18:16:3e8,20:24:2e8,22:40:1e8 variety greedy-score 11`
(output in `stats_greedy_score.txt`): the strategy from the empty board,
and at each level a sample (spread evenly) solved by df-pn (full rules,
probes 1024, ε = 2, mobility, forcing sequences, 512 MB tables), four at a
time on four cores. Statistics over the solved positions only, so they are
lower bounds when positions stay unresolved.

| stones | positions | sample | X wins | not | unresolved (limit) | nodes median / mean / max | seconds median / mean / max |
|---|---|---|---|---|---|---|---|
| 10 | 1,551 | 8 | 0 | 0 | 8 (10⁹) | – | – |
| 12 | 4,493 | 8 | 1 | 0 | 7 (10⁹) | 3.1·10⁸ | 95 |
| 14 | 10,013 | 8 | 3 | 1 | 4 (10⁹) | 3.8·10⁶ / 6.3·10⁶ / 2.1·10⁷ | 4.4 / 3.4 / 9.3 |
| 16 | 28,467 | 12 | 5 | 1 | 6 (5·10⁸) | 5.2·10⁷ / 5.6·10⁷ / 1.5·10⁸ | 17 / 18 / 47 |
| 18 | 104,145 | 16 | 6 | 1 | 9 (3·10⁸) | 2.5·10⁶ / 4.3·10⁷ / 1.2·10⁸ | 1.0 / 13 / 39 |
| 20 | 384,284 | 24 | 13 | 4 | 7 (2·10⁸) | 1.8·10⁶ / 2.4·10⁷ / 1.3·10⁸ | 1.3 / 8.6 / 42 |
| 22 | 1,308,507 | 40 | 25 | 6 | 9 (10⁸) | 3.1·10⁶ / 1.9·10⁷ / 1.0·10⁸ | 1.2 / 7.0 / 36 |

Lower bounds for solving a whole level (solved mean for the solved share,
the limit for the unresolved share): 18 stones ≥ 2·10¹³ nodes, 20 stones
≥ 3·10¹³, 22 stones ≥ 5·10¹³. Not a proof of the game: 10–25 % of the
solved positions are not X wins and would need repairs.

### Run time to solve a whole level by enumeration

Per level: positions × mean cost per position, with the solved share at its
measured mean and the unresolved share at its node limit (so a lower
bound), at the measured 2.8·10⁶ nodes per second per core:

| stones | positions | nodes per position ≥ | total nodes ≥ | core-days ≥ | 4 cores, days ≥ | 32 cores, days ≥ |
|---|---|---|---|---|---|---|
| 10 | 1,551 | 10⁹ (measured); 1.8–5.9·10¹¹ (10-stone line positions) | 1.6·10¹²; est. 2.8–9.2·10¹⁴ | 6; est. 1,150–3,800 | 2; est. 290–950 | 0.2; est. 36–120 |
| 12 | 4,493 | 9.1·10⁸ | 4.1·10¹² | 17 | 4 | 0.5 |
| 14 | 10,013 | 5.0·10⁸ | 5.0·10¹² | 21 | 5 | 0.7 |
| 16 | 28,467 | 2.8·10⁸ | 7.9·10¹² | 33 | 8 | 1.0 |
| 18 | 104,145 | 1.9·10⁸ | 2.0·10¹³ | 81 | 20 | 2.5 |
| 20 | 384,284 | 7.5·10⁷ | 2.9·10¹³ | 120 | 30 | 3.7 |
| 22 | 1,308,507 | 3.8·10⁷ | 4.9·10¹³ | 203 | 51 | 6.3 |

The bounds are weakest at the shallow levels, where most positions stayed
unresolved; there the true cost is likely orders of magnitude higher (the
10-stone estimate uses the measured costs of the 10-stone line positions).

### Share of X wins per level

From the samples (exact where solved). Share among the solved positions
with a 95 % Wilson interval; "range" counts the unresolved ones as all
losses or all wins. "Both runs" pools the two runs at 20 and 22 stones
(slightly different tie-breaking; depth-first and df-pn solver).

| stones | solved | X wins among solved (95 % interval) | range over the whole sample |
|---|---|---|---|
| 12 | 1 of 8 | (1 of 1) | 12–100 % |
| 14 | 4 of 8 | 75 % (30–95 %) | 38–88 % |
| 16 | 6 of 12 | 83 % (44–97 %) | 42–92 % |
| 18 | 7 of 16 | 86 % (49–97 %) | 38–94 % |
| 20, both runs | 37 of 64 | 70 % (54–83 %) | 41–83 % |
| 22, both runs | 67 of 80 | 85 % (75–92 %) | 71–88 % |
