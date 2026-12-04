# Idea 31 — Mirror and pairing strategies for O

Status: **done, negative as a strategy, informative about X.** No column
pairing works for O from the empty board. Statically at least 20 lines
stay open. With tactics, X wins in 6 moves. With a lookahead of 2 X
moves, X needs 7–8.

## Question

O answers every X move in the partner column of a fixed pairing of the
16 columns. A mirror image of the floor is one such pairing, for
example the point reflection (x, y) ↦ (3−x, 3−y). The move is always
legal, because paired columns stay equally high.

* Which lines can X still complete?
* What is the best pairing, and where exactly does it fail?
* Can the pairing be repaired locally?

Following the suggestion "also try other pairings of columns", not only
the geometric mirrors are tested but **all** pairings. A column may also
be its own partner. Then O plays on top of X's stone in that column
(claimeven): X gets layers 0 and 2, O layers 1 and 3. That gives all
46,206,736 involutions of the 16 columns.

## Part A: the static strategy (`pairings.rs`)

X picks one cell of every level pair and gets the lower cells of the
claimeven columns. A line stays **open** (X completes it against the
strategy) if it contains neither an O cell of a claimeven column nor a
whole level pair.

| strategy | open lines | flat | rising | vertical |
|---|---|---|---|---|
| point reflection | 68 | 32 | 20 | 16 |
| mirror x (or y) | 60 | 24 | 20 | 16 |
| diagonal (4 claimeven columns) | 40 | 18 | 10 | 12 |
| claimeven everywhere | 20 | 20 | 0 | 0 |
| best of all 46 million | **20** | 16–20 | 0 | 0–4 |
| best without claimeven columns (1,786 pairings) | 44 | 8 | 20 | 16 |

There are 40 flat lines (within one layer), 20 rising lines (through all
four layers, not vertical) and 16 vertical lines.

Why it must fail:

* **A level pair never blocks a vertical or a rising line.** Both cells
  of a level pair lie on the same layer, and a vertical or rising line
  has one cell per layer. So every pure pairing leaves all 16 vertical
  and all 20 rising lines open. Only claimeven columns block them, by
  their cells on layers 1 and 3.
* **Claimeven columns leave the flat lines of layers 0 and 2 to X.**
  Only a level pair can block those lines.
* **The minimum is 20 open lines, and 289 involutions reach it.** All of
  them are mostly claimeven: 8–16 claimeven columns and at most four
  column pairs (by number of claimeven columns 8 / 10 / 12 / 14 / 16:
  4 / 64 / 180 / 40 / 1 involutions). This is Theorem 6 of idea 2 ("no pairing
  strategy from the empty board") in numbers: the best static strategy
  still leaves 20 lines.

## Part B: pairing with tactics and local repair (`strat.rs`)

O plays dynamically:

1. win if possible;
2. block a playable X threat;
3. otherwise the partner cell of X's last stone, if it is not directly
   below an X threat;
4. otherwise the safe cell with the best move score.

**Local repair with lookahead k:** O tries the partner cell first, then
the other cells. It takes the first one after which X cannot force a
win within k X moves. X's opponent inside that check is the same
strategy with lookahead k − 1.

Against each strategy, the fewest X moves that force a win
(iterative deepening; O is deterministic, so this is a one-player
search):

| strategy | k = 0 | k = 1 | k = 2 | k = 3 |
|---|---|---|---|---|
| claimeven | 6 | 6 | 7 | 6 |
| point reflection | 6 | 6 | 8 | 8 |
| mirror x | 6 | 6 | 8 | 8 |
| diagonal | 6 | 6 | 7 | 7 |
| best mixed (pair ab, ef; claimeven otherwise) | 6 | 6 | 7 | 6 |
| best pure (01 26 37 45 8b 9c af de) | 6 | 6 | 8 | – (out of memory) |

(k = 1 only sees threats that are already playable, which rule 2
already blocks. So it changes nothing. The k = 3 run of the best pure
pairing was killed for lack of memory, while the ring searches of
idea 27 held 8 GB of tables.)

**More lookahead does not help.** With k = 3, claimeven and the best
mixture lose faster than with k = 2: 6 instead of 7 moves. The
deterministic choices change, and the new ones lose beyond the horizon.
The mirror pairings stay at 8 moves.

Winning games (columns, X first, O's replies in between):

* **Claimeven, k = 0:** `0011669932c`. X plays 0, 1, 6, 9 on the
  bottom layer, and O puts its stones on top. Then X 3 threatens both
  the row 0-1-2-3 at cell 2 and the diagonal 3-6-9-c at cell c. This is
  a double threat on the bottom layer, which claimeven leaves to X.
* **Point reflection, k = 0:** `0f3c5a9612d`. X 0, 3, 5, 9, 1 on the
  bottom layer, O mirrored. Then X threatens row 0-1-2-3 at cell 2 and
  column line 1-5-9-d at cell d.

## What it shows

* Pairing strategies give O nothing from the empty board. Statically,
  20 lines stay open in the best case. With tactics, X wins in 6
  moves with a double threat on the bottom layer.
* **What X must exploit:** the flat lines of the even layers (0 and 2)
  in columns where O plays claimeven, and the vertical and rising lines
  in paired columns. No pairing closes both kinds at once.
* Local repair helps only by the depth of the lookahead, and not
  reliably: k = 2 buys 1–2 X moves, while k = 3 buys nothing more and
  sometimes loses that gain again. The mirror pairings (point reflection, mirror x, best pure)
  survive one move longer than claimeven. So the best "symmetry" is
  not a fixed pairing but search, which is the real game.

## Part C: the best pairing of the bottom layer, exactly (`plane_pairing.rs`)

All 2,027,025 perfect matchings of the 16 bottom cells are enumerated.
On the bottom layer every matching is legal for O, since every cell is
playable from the start. A line is destroyed if it contains a pair.
Only the 10 flat lines of the layer (4 rows, 4 columns, 2 diagonals) can
be destroyed: every other line has just one bottom cell.

* **The maximum is 8 of 10 lines, reached by 1,786 matchings.** This is
  also an upper bound: 8 pairs, and each pair lies in at most one line.
  So no pairing of the bottom layer destroys all its lines.
* The two lines left open can be 37 of the 45 possible pairs of lines,
  including two parallel lines that share no cell, for example the
  rows y = 0 and y = 3:

```
        x=0  x=1  x=2  x=3
  y=0    A    B    C    D    <- open
  y=1    E    F    F    G
  y=2    E    H    H    G
  y=3    D    B    C    A    <- open
```

  Pair A destroys the diagonal, D the anti-diagonal, B, C, E, G the four
  columns, and F, H the rows y = 1 and y = 2.
* Histogram over all matchings of the number of destroyed lines (0 to 8):
  7,588 / 64,672 / 241,765 / 485,824 / 589,738 / 428,848 / 174,532 /
  32,272 / 1,786.

For comparison, the wall of columns 0–3 (a vertical plane, with
gravity) admits only 25 legal matchings, and the best destroys 6 of
its 10 lines. Both diagonals always stay open there.

### Open lines that share a cell

Among the 1,786 best matchings, 1,168 leave two open lines that share a
cell. That cell is always one of the 8 cells on the two diagonals (146
matchings each), because only these cells lie on three lines of the
layer. Example (shared cell `*`; its open lines are the row y = 0 and
the anti-diagonal):

```
        x=0  x=1  x=2  x=3
  y=0    A    B    C    D*
  y=1    E    F    F    D
  y=2    E    G    C    G
  y=3    H    B    H    A
```

### Consequence: O destroys the whole bottom layer

X's first move is always on the bottom layer. O answers on such a
shared cell s and pairs the other 14 cells (`after_first`, exact
search). The 3 lines through s are dead, and the other 7 lines each get
one of the 7 pairs. This works after every first move of X. By the
symmetry of the layer, three first moves cover all cases:

| X's first move | O's answers that destroy all 10 lines |
|---|---|
| corner (0, 0) | the other 7 diagonal cells |
| edge (1, 0) | all 8 diagonal cells |
| centre (1, 1) | the other 7 diagonal cells |

Example, X on the corner:

```
        x=0  x=1  x=2  x=3
  y=0    X    A    B    O
  y=1    C    A    B    C
  y=2    D    E    F    E
  y=3    D    G    G    F
```

So if O answers every later bottom move of X inside the pairing, X never
completes a line of the bottom layer. The pairing covers only this
layer: X's moves above it need other answers. This is why the bottom
layer is no weakness of O by itself. The bottom-layer double threats of
part B only arise because the claimeven and mirror strategies answer
there on top or in the mirrored column, and not with this pairing.

## Part D: X's first stone, then a column pairing for X (`first_pairing.rs`)

Question: X plays a bottom cell s first, which kills every line
through it, and then answers each O move by a fixed column pairing.
Does that close all of O's lines?

The rules of the strategy:

* **Two different columns c and d:** level pairs (c, z)–(d, z), answered
  at the same height.
* **A column c paired with itself:** O moves first in it and X plays on
  top, so X owns z = 1 and 3.
* **Column s paired with itself:** X owns (s, 0) and (s, 2).
* **Column s paired with a column t:** s is one stone ahead, so the
  pairs are shifted, (s, z+1)–(t, z). This keeps h(s) = h(t) + 1, so
  every answer is legal. (t, 3) stays unpaired.

After X's first stone 63 cells are left, an odd number. So exactly one
free move of X is unavoidable, and it may break the pairing.

A line is **open** if it holds no X cell and no complete pair. Then O
can complete it while X follows the strategy. All 46,206,736 pairings
are enumerated for each first cell, which takes 2 s in total.
`out/first_pairing.txt` lists the open lines.

| first stone | min open | of which flat / rising / vertical | best with one ideal free stone | s shifted (best) | no "on top" columns besides s | pure point mirror |
|---|---|---|---|---|---|---|
| none (check, = part A) | 20 | 20 / 0 / 0 | – | – | – | – |
| corner (0,0) | **14** (54 pairings) | 14 / 0 / 0 | 11 | 18 | 40 | 62 |
| edge (1,0) | 16 (93) | 16 / 0 / 0 | 13 | 19 | 43 | 64 |
| centre (1,1) | **14** (54) | 14 / 0 / 0 | 11 | 18 | 43 | 64 |

* **The first stone saves exactly 6 lines.** The best is "X on top"
  in every column. X then owns layers 1 and 3 everywhere, plus (s, 0)
  and (s, 2). Open are the flat lines of layers 0 and 2 that avoid s:
  20 − 3 − 3 = 14 for a diagonal cell. All 54 minimal pairings play
  "on top" in column s and in 9–15 other columns.
* **Point symmetry is the worst choice.** Answering at the same height
  never closes a vertical or rising line. The point mirror closes only
  the two diagonals of each layer and leaves 62–64 lines open. Without
  any "on top" column, the best leaves 40 open; with one, the best
  symmetric pairing is the plain "on top everywhere".
* **Even an ideally placed free stone leaves 11 open lines.** So no
  pairing strategy of X proves a draw. X needs tactics against the
  flat lines of layers 0 and 2, which is the zugzwang fight of idea 26.

## Part E: mixed column types (`mixed_pairing.py`, CP-SAT)

Each column gets its own **type**: the bottom k layers are level pairs
(H) with a partner column of the same type, answered at the same
height. Above them O plays first and X answers directly on top (V). H
must lie below V. Two partner columns grow together only while both
are in their H part, so the reverse order would make answers illegal.

If the V part has odd length, one cell is left over: a **lone cell**.
If O takes it, X gets a free move, which the static count does not
use.

Owner strings, from the bottom layer up:

| type | strings |
|---|---|
| k = 0 | `OXOX` |
| k = 1 | `HLOX` or `HOXL` |
| k = 2 | `HHOX` |
| k = 3 | `HHHL` |
| k = 4 | `HHHH` |

Column s (with X's first stone at the bottom) is either `XOXL` or
`XLOX`, or it is shifted against a partner t as in part D, for 1–3
layers.

**Decision variables of the model:**

* one variable per column for its type;
* one variable per pair of columns for "partners";
* the shift partner of column s.

**Constraints:**

* every column has exactly one type;
* partners have the same k ≥ 1;
* every column with k ≥ 1 has exactly one partner.

A line counts as closed if it holds an X cell, a level pair inside an
H layer of both columns, or a shifted pair. The objective is to
maximise the closed lines and then to minimise the lone cells. Part D
is the special case `OXOX`/`HHHH`; restricted to it, the model again
gives 14 and 16 (check). Every solution is recounted by an
independent function. All results are proven optimal, in seconds.

| first stone | min open (any number of lone cells) | ≤ 1 lone cell | ≤ 3 | ≤ 5 | ≤ 7 |
|---|---|---|---|---|---|
| corner (0,0) | **2** (7 lone cells) | 8 | 4 | 3 | 2 |
| edge (1,0) | **2** (7 lone cells) | 9 | 5 | 3 | 2 |
| centre (1,1) | **2** (5 lone cells) | 8 | 5 | 2 | 2 |

There is always at least one lone cell: 63 cells are left after the
first stone, an odd number. Every open line that remains is flat.
Mixing the types spreads O's layers over the columns, so O no longer
owns a whole layer.

**Example: centre, 2 open lines, 5 lone cells.** `*` marks column s.
Level pairs: 04 13 2e 7b 89 cf.

```
  HHOX   HHOX   HOXL   HHOX
  HHOX   XOXL*  OXOX   HHOX
  HOXL   HOXL   OXOX   HHOX
  HHOX   OXOX   HOXL   HHOX
```

Open (layers counted 1–4 from the bottom): the anti-diagonal of layer 1 and the column x = 3 of layer 3.

**Caveat:** this is a static count. Each lone cell gives X a free move.
A free stone in a V part or an H part changes who plays first there,
so it can break the scheme. Whether X can always place them
harmlessly, and whether X can defend the last 2–8 open lines by
tactics, is open.

## Part F: playing the tables against a free O (`table_play.rs`, `table_search.py`)

The tables of part E are only static. Here X really plays them: after
X's first stone, X answers every O move with its table partner. If the
partner is occupied or not playable, X has a free move, and the search
tries every free move. O plays freely. The question is whether O can
still win. The search is an AND/OR search with a memo and iterative
deepening on the number of O moves.

* **Strict table play loses at once.** For the centre table of part E,
  O just plays the open bottom anti-diagonal and wins with its 4th move.
* **With tactics (`TACTICS=1`):** X first wins at once if it can, else
  blocks a playable O threat, else follows the table. O still wins in
  5 moves. O plays the two open lines and a closed row so that X's
  block of the anti-diagonal takes the place of a table answer. The
  game: X 51, O 31, X 11, O c1, X f1, O a1, X a2, O b1, X 71, O 91
  (double threat at 61 and 81), X 61, O 81 wins.
* **`table_search.py`:** CP-SAT supplies up to 4 different optimal
  tables per setting. Settings: first stone in the centre, corner or
  edge; at most 1, 3, 5 or 7 lone cells; with or without the extra
  rule "every line through the bottom layer is closed". Each table is
  played with tactics. **All 80 tables lose.** O wins within 5–8 O
  moves (`out/table_search.txt`).

| first stone | bottom lines may be open | all bottom lines closed |
|---|---|---|
| centre | 2–8 open lines, O wins in 5 | 4–9 open lines, O wins in 7 |
| corner | 2–9 open lines, O wins in 5 | 5–10 open lines, O wins in 6–8 |
| edge | 2–9 open lines, O wins in 5 | no table exists |

How O wins against a table with closed bottom lines: O takes lone cells
early, so X has to make free moves. O then builds threats whose blocks
take the place of table answers. Every block breaks a pair, and the
broken pairs give O a double threat (example game in
`out/table_search.txt`).

**Conclusion:** a fixed answer table with tactical blocking does not
hold. The open lines and the free moves are not a small leftover to
patch. They are exactly where the tempo fight of idea 26 decides the
game.

## Part G: an H/V table for O (`o_table.py`)

O is the second player, so the parity problem of X disappears. 64
cells, and with the types `XOXO`, `HHXO`, `HHHH` there is no lone cell
at all. X plays first in every V pair and O on top. Every X move has an
answer, and the answer is always legal. A table with 0 open X lines
would prove that X cannot win.

CP-SAT, all results proven optimal:

| table types for O | min open X lines | lone cells |
|---|---|---|
| `XOXO`, `HHHH` only (check = part A) | 20 | 0 |
| `XOXO`, `HHXO`, `HHHH` (no lone cells) | **13** (all flat) | 0 |
| the same, point-symmetric | 13 | 0 |
| all types, at most 2 lone cells | 8 | 2 |
| all types | 4 | 6 |

So no H/V table proves a draw for O. Without lone cells, 13 flat lines
of layers 1 and 3 stay open, which are the layers X gets in the V
pairs. Played with `table_play` (roles swapped, `-` = no first stone;
in its output "O" is the free first player), X wins quickly against
O's best tables. Against the 13-line table and the 4-line table, X wins
with its 4th move if O follows the table strictly. If O also blocks,
X wins with its 6th move, by a double threat in the bottom layer.

## Part H: learning loop (`cegar.py`)

CEGAR (counterexample-guided refinement) for X's table, first stone in
the centre:

1. CP-SAT proposes a table (part E model, fewest open lines).
2. `table_play` (with tactics) plays it against a free O.
3. If O wins, `table_play` prints the **core** of O's win: the table
   entries (cell O played, its partner) that O's winning strategy uses.
   Every table that agrees on all of them loses in the same way, so the
   combination is forbidden.
4. Back to step 1.

The loop would end with a table O cannot beat, or with no table left.

**Result: stopped after 2,125 rounds (90 min), no progress.**

* O won every logged round in exactly 5 moves.
* Every core had exactly 4 entries: X's answers to O's 4 preparatory
  moves.
* The static quality of the proposed tables got worse (2, then 3, then 4
  open lines), and O's win did not get longer.

Each nogood removes only the tables with those 4 answers. The solver
simply moves on to a table with the same weakness elsewhere. Signs of
progress would have been longer O wins (6, 7, 8 moves); none appeared.
This matches parts F and G and idea 33: against any fixed answer table,
the attacker builds a double threat.
