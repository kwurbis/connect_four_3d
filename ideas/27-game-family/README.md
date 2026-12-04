# Idea 27 — The game family: smaller boards with the same 3D structure

Approach: solve smaller relatives of the game exactly and look for a
mechanism they share.

## Which family?

Floor plans 4×b (b < 4) are no good: lines need four cells in a direction,
so a 4×3 board has no lines in y and falls apart into independent 2D boards.

The family used here: the full 4×4×4 cube with gravity, but only a subset of
the 16 columns may be played, and only lines lying completely in those
columns count. A line's floor projection is one column (vertical line) or a
floor line (row, column or diagonal of the 4×4 floor plan). So a board is a
set of **planes** (vertical 4×4 slices over a floor line), each a 2D 4×4
Connect Four board with 10 lines, glued along shared columns.

`family.rs` is an exact solver for any column set: two searches ("can X
win?", "can O win?"), forced replies, never below an opponent threat, a
transposition table with plain keys and no symmetry.

```
cargo run --release --example family -- <hex columns> [mode] [table MB]
  mode: value | first-moves | after=<hex moves> | pv=<hex moves>
```

Symmetry: positions are canonicalised over the floor symmetries that map the
column set onto itself (L: 2, U: 2, triangle: 2), about half the nodes (L:
3.1·10⁷ instead of 6.1·10⁷, same values). `prove=X:<moves>` / `prove=O:<moves>`
runs a single search and checkpoints its table to `FAMILY_CKPT` every
`FAMILY_EVERY` nodes; a restarted run loads it and finds the solved subtrees
again (tested on the L: interrupted and resumed run gives the same result).
`run_u.sh` (re)starts the U-shape searches after X 0 (all decided now),
`run_ring.sh` the searches on the ring; both are safe to call again after
a container restart.

`after=` gives the value of every reply after the moves, `pv=` a principal
variation (winning side: cheapest winning move; losing side: most resistant
move) and the final board.

## Results

| Board | Columns | Cells | Lines | Value | First moves of X that hold |
|---|---|---|---|---|---|
| one wall (2D 4×4) | 0123 | 16 | 10 | draw | all 4 |
| L: two walls at a corner | 012348c | 28 | 19 | draw | 0 (shared corner), 3, c (free ends); 4 moves lose |
| wall + floor diagonal at a corner | 012305af | 28 | 19 | draw | 0, 3, f; same as L (the two boards are isomorphic) |
| T: walls sharing column 1 | 0123159d | 28 | 19 | draw | 1 (shared), 3; 5 moves lose |
| plus: walls sharing inner column 5 | 4567159d | 28 | 19 | draw | only 5 (shared); 6 moves lose |
| U: three walls | 0123478bcf | 40 | 28 | draw | only 0 and its mirror image 3 (shared corners); all middle columns lose (mirror symmetry: X 1, X 4, X 8 suffice; 4.9·10¹⁰, 3.5·10¹⁰, 1.5·10¹⁰ nodes); after X 8, O wins with the shared corner 0; the free end X c loses too (2.3·10¹⁰ nodes), unlike in the L; X 0: X cannot win (5.1·10⁹ nodes, 15 min) and O cannot win (decided by the run with the static rules of idea 28: 2.3·10¹⁰ nodes, 2.3 h, seeded with the table of the rule-free run, which had not finished after 1.39·10¹² nodes) |
| triangle: wall, wall, anti-diagonal in a cycle | 012348c69 | 36 | 27 | draw (2.8·10¹⁰ nodes, 81 min) | the 3 corners 0, 3, c (shared columns); all 6 middle columns lose (by symmetry two cases: X 0 draw, 2.7·10¹⁰ nodes; X 1 O wins, 1.3·10⁹ nodes) |
| ring: the four border walls | 0123478bcdef | 48 | 36 | running (`run_ring.sh`) | all 8 floor symmetries keep the ring, so X has two first moves: corner 0 and edge middle 1; running with the static rules of idea 28. **X cannot win:** after X 0 (proven, 2.7e11 nodes, about 22 h in total) and after X 1 (proven, 1.7e11 nodes, about 11 h in total), so the ring is a draw or an O win. Open: after X 0 and after X 1 "can O win?" (draw as soon as one of them says no); **paused** on 2026-12-04 at 2.3e11 / 2.1e11 nodes in favour of idea 11, checkpoints kept, `run_ring.sh` resumes |

Triangle replies after X 1 (complete): O wins with the three shared
columns 0, 3 and c (even with c, which is not in the plane X played in) and
with 1 on top of X's stone; the five other middle columns 2, 4, 6, 8, 9
only draw.
After X 0 (a corner) every one of O's nine replies draws: X cannot win, but
cannot lose either.

L-shape replies (`after=`): after X 1 or X 2, O's **only** winning reply is
the shared corner column 0; every other reply draws.

How O wins (`pv=`): all lines end in zugzwang, never in a tactical double
threat. Example after X 2, O 0: the board fills up until X must play c3 under
O's threat c4 (an even height), or must play under one of two O threats at
height 3 with every other column full.

The triangle has the symmetry group S3: each plane is glued to the two others
at its two end columns, so the three corners 0, 3, c are equivalent, and so
are the six middle columns.

## Observations so far

1. A single plane is a dead draw (every move holds).
2. Gluing two drawn planes at one column helps the **second** player: most
   first moves of X now lose. The column shared by both planes is the key
   square; if X does not take it (or a far end), O takes it and wins.
   The triangle confirms it sharply: exactly the shared columns hold for X,
   and after a middle first move the shared columns win for O (and the
   stone on top of X's).
3. The more central the shared column sits in both planes, the narrower X's
   path (L: 3 moves hold, T: 2, plus: 1).
4. O's wins are zugzwang wins: every column has even height, so with all
   other cells exhausted X must move below an O threat. This is the
   mechanism of idea 26 (the parity law), now visible on small boards.

## Tempo experiment: the draws hang on one tempo

`FAMILY_PASS=X1` (or `O1`) lets that side pass once instead of moving;
`FAMILY_PASS_ZZ=1` allows the pass only in strict zugzwang (every playable
cell lies directly below an opponent threat). The passes left are part of the
table key. `run_pass.sh` runs the small boards.

| Board | normal | X may pass once | O may pass once | X may pass once, only in zugzwang | O may pass once, only in zugzwang |
|---|---|---|---|---|---|
| wall 0123 | draw (all 4 first moves) | X wins (with 0, 3; 1, 2 draw) | draw | draw (all) | draw (all) |
| L 012348c | draw | X wins with **every** first move | O wins against **every** first move | draw (all first moves) | as normal: 0, 3, c draw, 1, 2, 4, 8 lose |
| T 0123159d | draw | X wins with every first move | O wins against every first move | draw (all) | as normal: 1, 3 draw, 5 lose |
| plus 4567159d | draw | X wins with every first move | O wins against every first move | draw (all) | O wins against every first move |
| triangle 012348c69 | draw | X wins (1.1·10⁸ nodes) | O wins (1.2·10⁹ nodes) | after X 1 (normally O wins): O cannot win | |
| U 0123478bcf | draw (only X 0 and X 3 hold) | X wins (4.3·10⁹ nodes) | O wins (4.5·10¹⁰ nodes) | after X 8 (normally O wins): O cannot win (2.4·10⁹ nodes) | |

Unlimited passes are meaningless: whoever may pass wins even the single wall
(the other side has to fill the board).

What it shows:

1. **Every coupled board is balanced on one tempo.** All the draws (L, T,
   plus, triangle) and the U turn into a win for whichever side gets a
   single free pass (L, T, plus: for every first move; triangle, U: value
   of the start position). The single wall is the exception: there O
   gains nothing from a pass, and X wins only from the end columns.
2. **Every O win is a strict zugzwang win.** If X may pass once, but only
   when every move is directly below an O threat, all of O's wins vanish:
   every first move draws (L, T, plus); the triangle after X 1 and the U
   after X 8 are draws. So O wins in these games only by forcing X to move under an O
   threat at the very end, never by a tactical double threat. This is now a
   proof over the whole game tree, not a reading of single variations.
3. The emergency pass does not make X win: X's wins with a free pass use the
   tempo earlier, to build threats, not at the end.
4. For O, an emergency pass helps only on the plus (the most central
   coupling): there X's only holding first move 5 then loses too. On L and T
   O's zugzwang pass changes nothing.

In the language of idea 26: the board value is decided by who owns the last
tempo of the final zugzwang. Hypothesis: X, who moves first on an even number of cells,
starts one tempo short; the shared columns are where X can win the tempo
back (or O can take it).
