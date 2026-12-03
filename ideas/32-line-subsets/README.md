# Idea 32 — Which lines make the game hard?

Status: **done (exploratory).** Only very small line sets can be
solved on the full board. With only the 4 space diagonals, O wins
(verified independently). With the 8 floor diagonals, with or without
the space diagonals, the game is a draw. X can never win when only
vertical and rising lines count (claimeven). Every set with the flat
rows, or with vertical or slanted lines together with flat lines, stays
open after 300 s per question.

## Question

Play the normal game, gravity and all 64 cells, but let only some
classes of lines count for a win. Which classes make the game easy or
hard to solve for the best solver?

Line classes:

| class | lines |
|---|---|
| v | 16 vertical |
| xy (`x` and `y`) | 32 flat rows |
| f | 8 floor diagonals, one per layer and direction |
| s | 16 slanted lines in vertical planes |
| d | 4 space diagonals |

On the small boards of idea 27, h = x, y, f and r = s, d.

The solver takes an active-line mask, `set_active_lines(classes)`, which
must be set before the geometry is built. Only unions of whole classes
are allowed, because the transposition table uses the 8 floor
symmetries. The default speed is unchanged (bench30: same node count
and time).

## Soundness checks

* **`check.rs`:** random positions, both attackers, all static rules
  on, compared with a plain minimax over the active lines. 10 class
  sets × 360 searches: all 3,600 agree.
* **`verify.rs`:** an independent checker for the O win with only the
  space diagonals. The solver only proposes O's moves. The checker
  walks every X move and decides wins itself, from the line list,
  without tables or rules. Result: `O wins against every X play: true`
  (7,120,516 positions, 508 s).

## Small boards (idea 27 family, exact)

Every line subset is a draw on every board. The cost varies only by a
factor of 2–4.

| board | all (vhr) | hr | vr | vh | v | h | r |
|---|---|---|---|---|---|---|---|
| wall 0123 | 6.9e3 | 6.7e3 | 6.3e3 | 1.1e4 | 7.8e3 | 7.5e3 | 1.1e4 |
| L 012348c | 3.1e7 | 2.0e7 | 1.9e7 | 2.6e7 | 1.7e7 | 3.0e7 | 3.5e7 |
| T 0123159d | 7.0e7 | 5.7e7 | 7.7e7 | 3.9e7 | 2.8e7 | 5.3e7 | **1.25e8** |
| plus 4567159d | 5.0e7 | 6.2e7 | 3.9e7 | 2.6e7 | 1.6e7 | 2.9e7 | 5.1e7 |

(nodes; all values: draw). The rising lines alone are the most
expensive on T and L, the vertical lines alone the cheapest.

## Full board (`run_full.sh`, 300 s per question, `out/full.txt`)

| line set | lines | X can win? | O can win? |
|---|---|---|---|
| d | 4 | no (1 node) | **yes** (4.1e6 nodes, 1.1 s, verified) |
| f | 8 | no (3.0e7, 5 s) | no (1.1e8, 21 s) → **draw** |
| fd | 12 | no (4.2e7, 9 s) | no (3.4e8, 73 s) → **draw** |
| v, s, vs, vd, sd, vsd | 16–36 | no (1 node, claimeven) | open |
| all other 22 sets (with xy, or f with v or s) | 24–76 | open | open |

* **X cannot win with vertical and rising lines only.** O answers on
  top of X in every column (claimeven). Then O owns layers 1 and 3 of
  every column. Every vertical, slanted and space-diagonal line passes
  through layer 1, so X never completes one. The solver's claimeven
  rule sees this at the root.
* **With the space diagonals alone, O wins.** The second player wins
  a game with only 4 lines. Moving first does not help X, since X can
  never complete a space diagonal (claimeven, as above).
* **Open sets run 1–1.6e9 nodes in 300 s** without a result. Adding
  the flat rows (xy) makes every set hard. A cross-check of the d result
  with the plain family solver did not finish in 2,800 s (3.2e10 nodes),
  which shows how much the static rules and the tempo table help.

## Files

* `run.sh`: small boards via the family solver of idea 27
  (`FAMILY_LINES`).
* `run_full.sh`: full board; all 31 unions of v, xy, f, s, d.
* `lines.rs` (`lines32`): main solver with an active-line set.
* `check.rs` (`check32`): brute-force comparison.
* `verify.rs` (`verify32`): independent check of an O win.
