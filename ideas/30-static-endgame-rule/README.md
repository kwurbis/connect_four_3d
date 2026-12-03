# Idea 30 — A sound endgame rule from the column games

Status: **negative.** Both rules are sound (tested). The strict rule
fires only in the last 8–10 stones, where it saves nothing. The relaxed
rule saves 1.3–6x nodes, but its own small search costs far more time
than it saves (2–6x slower overall).

## Starting point

Idea 26 showed that the end of the game is mostly a sum of independent
column games. If only the existing threats count, the "static game" is
decided by a formula (96–98 % of its X-win claims are right in real
play). But a formula that is right in 97 % of cases cannot be a rule
in an exact solver. Here we build a version that is never wrong, and
measure it in the main solver.

## The rules (`src/zstatic.rs`, `--static-min`, `--static-budget`, `--half-static`)

A player F is **frozen** if every line without a stone of the other
player has at most one empty cell. F can then never get a new threat:
its wins are exactly its current threat cells.

The **half-static game** for a beneficiary B is the real game, except
that B wins only on its current threat cells; B's new threats do not
count. The other player F plays the real game. If F is frozen, this is
exactly the static game of idea 26.

Soundness, for attacker A and defender D:

* **B = A, and A wins the half-static game ⇒ A wins.** D's wins are
  the same in both games. A's wins in the half-static game are real
  wins, so the same strategy works.
* **B = D, and A does not win the half-static game ⇒ A cannot win.**
  A's wins are the same in both games, and D is only weaker in the
  half-static game. D's strategy that holds there also holds in the
  real game, where the game can only end earlier, with a win for D.

The half-static game is solved exactly by a small search with memory
(`Static::value`):

* **Pooled columns.** Columns without a cell on a live line of F and
  without a threat cell of B are pooled. Their cells are
  interchangeable tempo moves, so only their number counts.
* **Memory.** The state is the occupancy, F's stones on live cells,
  and the pool size. It is kept in a direct-mapped table.
* **Budget.** The search gives up after a fixed number of nodes.

The **strict rule** applies the half-static game only when the relevant
side is frozen. That is the static game of idea 26, so its value is
exact without any lookahead. The **relaxed rule** (`--half-static`)
applies it at every node with at least `static-min` stones.

The test `static_rule_is_sound` checks the rule directly against the
plain solver on 1,500 random positions with 40–60 stones. The relaxed
rule fired 1,291 times and the strict rule 116 times, with no wrong
claim. It also compares the values of complete searches with and
without the rule (520 searches, identical).

## How often is a side frozen? (`freq.rs`, 2,000 random positions per row)

| stones | X frozen | O frozen | median lines with ≥ 2 empty cells (X / O) |
|---|---|---|---|
| ≤ 48 | 0.0 % | 0.0 % | 34 / 34 (24 stones) … 8 / 8 (48 stones) |
| 52 | 0.1 % | 0.1 % | 5 / 5 |
| 56 | 4.2 % | 3.7 % | 2 / 2 |
| 60 | 41.6 % | 35.6 % | 1 / 1 |

A side is practically never frozen before 56 stones. The static game of
idea 26 is therefore exact only where the search is trivial anyway.

## In the main solver (`bench.rs`)

Random positions, both attackers, all other rules on (column pairs
included), fresh 64 MB table per position. Variants are written
min:budget:strict.

Strict rule (40:2000:1). The node count is unchanged (1.00x) at 36 and 40
stones; it fires only 3–1,208 times. The time differences are noise.

Relaxed rule, 150 positions with 32 stones:

| attacker | variant | nodes | factor nodes | static nodes | factor time |
|---|---|---|---|---|---|
| X | off | 1.22e7 | 1.00x | – | 1.00x (2.9 s) |
| X | 40:20 | 9.19e6 | 1.32x | 1.37e8 | 0.44x |
| X | 40:50 | 7.83e6 | 1.55x | 2.67e8 | 0.33x |
| X | 44:200 | 5.92e6 | 2.05x | 6.36e8 | 0.16x |
| O | off | 1.44e7 | 1.00x | – | 1.00x (3.5 s) |
| O | 40:20 | 1.07e7 | 1.35x | 1.54e8 | 0.45x |
| O | 40:50 | 9.00e6 | 1.60x | 2.97e8 | 0.33x |
| O | 44:200 | 6.71e6 | 2.15x | 7.01e8 | 0.18x |

At 36 stones (20 positions) with a budget of 2,000, the relaxed rule
saves 5.7x (X) and 6.7x (O) of the nodes, but it is 25x slower.

## What it shows

* **Upper bound.** A free, exact evaluation of the half-static game
  would save 2–6x of the nodes from 32–36 stones on. That is the most
  this route can give.
* **Cost.** The half-static game is itself a game search without the
  solver's rules and move ordering. It needs about 45–100 of its own
  nodes for each real node it saves. One of its nodes costs about
  30 ns, and one solver node about 240 ns. Even the best variant would
  have to be about 6x cheaper per saved node just to break even.
* **Pattern from ideas 28 and 29.** The nodes it settles have small
  subtrees: about 9 real nodes per hit at 36 stones. The search handles
  these cheaply already. Only the formula of idea 26 would be cheap
  enough, and it is exact only where a side is frozen, that is from
  about 56 stones.

The rules stay in the code, switched off by default.
