# Idea 12 — Merging isomorphic residual games (negative result)

Code: `experiment.rs` (`cargo run --release --example residual -- <stones> <levels> <samples>`),
results in `results.txt`.

## Idea

The value of a position depends only on its *residual game*:
* the empty cells and their order within each column;
* the live lines restricted to the empty cells, labelled by owner and number
  of stones;
* the side to move;
* the number of pooled tempo moves.

Two positions with isomorphic residual games have the same value, even when
no board symmetry maps one onto the other. With gravity only 8 board
symmetries remain (Qubic without gravity has 192). Late in the game, when few
lines are live, many more positions might be "the same game", and a
canonical form of the residual game could merge them in the transposition
table.

## Measurement

From random positions, enumerate every position reachable in k moves, one
level at a time. Count:
* distinct exact keys (the tempo-pooled, dead-stone-normalized key with
  symmetry, idea 1);
* distinct Weisfeiler–Leman hashes of the residual game (4 rounds of colour
  refinement on the cell–line incidence graph plus the column order). This
  merges at least as much as an exact canonical form would, so it is an
  upper bound on the gain.

| start | +1 | +2 | +3 | +4 | +5 | +6 |
|---|---|---|---|---|---|---|
| 36 stones | 1.00 | 1.00 | 1.00 | 1.00 | | |
| 44 stones | 1.00 | 1.00 | 1.01 | 1.01 | 1.02 | |
| 52 stones | 1.00 | 1.02 | 1.04 | 1.06 | 1.10 | 1.18 |

(Each entry is exact keys divided by residual classes.)

## Verdict

**Not worth implementing.** Up to about 50 stones, positions practically
never have isomorphic residual games unless they are already equal under the
existing key. Only in the last moves (56+ stones) does the ratio reach
10–20 %, and those subtrees are tiny. The 4x4x4 line structure is too dense
for non-geometric isomorphisms to occur: almost every empty cell lies on
several live lines in a pattern unique to its place on the board.
