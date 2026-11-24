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
