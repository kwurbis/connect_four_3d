# Idea 28 — Tempo rules tested on the game family

Status: **in progress.** Steps 1 and 2 are done. Step 3 has a first new
rule (column pairs for O), sound on all data. Step 4: in the family solver
it cuts the nodes 2.5–2.7x and decided the U-shape (draw); in the main
solver it cuts the nodes of "can O win?" searches 1.3–1.6x.
Open: early O wins. "O cannot win" has no pairing rule (parity, see A);
early O wins lie 6–8 O moves before any rule (B). A new rule, the Allis
cover with an Aftereven of O (C2), sees 30–53 % of the early O wins on L
and plus, but on the full board it fires only from about 40 stones on and
costs more time than it saves.

## Why

Idea 27 solved small members of the game family exactly: subsets of the 16
columns, i.e. vertical planes glued at shared columns. The full 4×4×4 board
is the largest member: every one of its 76 lines lies in one of the 10
vertical planes (4 rows, 4 columns, 2 floor diagonals; the space diagonals
lie in the diagonal planes). Three findings carry over as working
hypotheses:

1. Every decision is a zugzwang at the very end. No O win in the family
   comes from a tactical double threat.
2. Every board is balanced on a single tempo. One free pass turns each draw
   into a win for the side that gets it.
3. The shared columns are the key squares.

The work so far suggests that the main problem is not won by more search:

| Cells | Nodes |
|---|---|
| 28 | 10⁸–10¹⁰ |
| 36 | 3·10¹⁰ |
| 40 | > 1.39·10¹² (U-shape, rule-free run, unfinished) |

At this growth rate the full board with 64 cells is out of reach by search
alone.

## What already exists

The main solver already has parity rules:

* claimeven, pairing, zipping, the odd-threat rule and aftereven (idea 2);
* Allis' rules (idea 9);
* the zugzwang law, as move ordering and initial estimate (idea 26).

Its move ordering counts the open lines through a cell, so the corner and
centre columns, which lie in 3 planes, are already preferred. Finding 3 is
therefore no new lever by itself.

What is missing: the rules settle positions only late. The law of idea 26
counts existing threats only. It is exact for the static game, but 23–42 %
of the X wins come from threats still under construction. The family shows
where exactly the tempo is won or lost, on boards whose values are known.

## Plan

1. **Coverage on the family.** Apply the existing rules (pairing,
   odd-threat, aftereven, zugzwang law) to family positions with known
   values. Check soundness: no rule may claim a wrong value. Measure the
   share of positions they settle, by number of stones, separately for
   draws, X wins and O wins.
2. **Gap analysis.** Take positions that the rules do not settle and whose
   value the family solver knows. Find out where the deciding tempo comes
   from:
   * from an existing threat;
   * from a threat under construction;
   * from the parity of the free cells.

   The pass experiment of idea 27 gives the test: does one pass for one
   side flip the value?
3. **Candidate rule.** From the gap analysis, state a sufficient condition
   for "X cannot win" or "O cannot win" that sees the tempo earlier. It
   must be proven or exhaustively checked on the family, with no false
   claims allowed.
4. **Benchmark.** First on the family solver, with the open U-shape case
   (X 0, "can O win?") as the hard test. Then in the main solver, on the
   usual suites.

Success means a sound rule that cuts the nodes on family boards by a large
factor and carries over to the main solver.

## Step 1: coverage of the existing rules (`coverage.rs`, `summarize.py`)

Data: tactical random play (win, block, never below an opponent threat,
otherwise random weighted by move score) up to k stones, quiet positions
only (no playable threat), 300 distinct positions per k. The exact value
comes from the family solver.

Embedding: the main solver's rules know only the full board. The family
position is put into it and the other columns are filled completely, so
parity and playability do not change.

* A rule that looks only at X's lines (claimeven, pairing, pairing2,
  es-flat) gets the outside filled with O stones. Then X's lines are
  exactly the family's.
* A rule that looks only at O's lines (oddthreat, oddthreat2 without ae)
  gets X stones there.
* Rules that look at both sides (pairing+ae, Allis, oddthreat2+xae,
  two-odd) need a filling in which every outside line holds both colours.
  Such a filling exists for the wall, L and plus. For T, triangle and U an
  exact search shows that none exists, so these rules are skipped there.
* O-win rules: "claimeven-O" and "pairing-O". X is refuted by
  claimeven/pairing and O has a complete family line in its stones plus the
  cells it surely gets (the upper cell of each follow-up pair).

**Soundness:** no rule claimed a wrong value on any of 32,100 positions
(L, T, plus: 5,700 each; triangle: 7,500 with 8–32 stones; U: 7,500 with
12–36 stones).

Share of positions settled (X to move: "X cannot win" among the non-X-wins
and "O wins" among the O wins; O to move: "X wins" among the X wins):

| board | stones | X cannot win | O wins | X wins |
|---|---|---|---|---|
| L | 6–9 | 77 % | 2 % | 0 % |
| L | 14–17 | 87 % | 33 % | 23 % |
| L | 22–24 | 100 % | 81 % | 60 % |
| plus | 6–9 | 73 % | 7 % | 0 % |
| plus | 14–17 | 92 % | 48 % | 34 % |
| T | 6–9 | 15 % | 7 % | 0 % |
| T | 14–17 | 70 % | 36 % | 33 % |
| T | 22–24 | 95 % | 77 % | 63 % |
| triangle | 8–11 | 5 % | 0.4 % | 0 % |
| triangle | 14–17 | 32 % | 13 % | 8 % |
| triangle | 22–25 | 67 % | 42 % | 34 % |
| triangle | 30–32 | 92 % | 77 % | 78 % |
| U | 12–15 | 7 % | 2 % | 2 % |
| U | 20–23 | 47 % | 24 % | 13 % |
| U | 28–31 | 81 % | 65 % | 36 % |

The rules handle defence well: "X cannot win" is often seen early. Wins are
seen only late, and O wins early almost never. The more strongly a board is
coupled (T, triangle, U), the later even the defence is seen. On the
triangle and the U, below 16 stones the rules see almost nothing. The
zugzwang law (idea 26) is barely better there than always guessing "X does
not win" (U, 12–15 stones: 80 % against 77 %).

## Step 2: where the tempo comes from (`gap.rs`, `explore.rs`)

For every win the loser gets one pass: either at any time ("free pass"),
or only in zugzwang. Counts on L, T and plus together:

| winner | stones | wins | survive a free pass | winner has no threat yet |
|---|---|---|---|---|
| O | ≤ 11 | 914 | 0 | 777 (85 %) |
| O | 12–19 | 1,259 | 49 (4 %) | 454 (36 %) |
| O | ≥ 20 | 838 | 69 (8 %) | 77 (9 %) |
| X | ≤ 11 | 88 | 24 (27 %) | 34 (39 %) |
| X | 12–19 | 596 | 227 (38 %) | 58 (10 %) |
| X | ≥ 20 | 344 | 89 (26 %) | 0 |

Triangle and U (stone bands ≤ 15, 16–23, ≥ 24) agree:

| board | winner | ≤ 15: survive / wins | 16–23 | ≥ 24 |
|---|---|---|---|---|
| triangle | O | 6 / 534 | 64 / 483 | 92 / 533 |
| triangle | X | 46 / 131 | 151 / 311 | 108 / 306 |
| U | O | 2 / 273 | 35 / 501 | 112 / 783 |
| U | X | 20 / 56 | 122 / 225 | 171 / 465 |

1. **O wins are one-tempo wins.** Up to 11 stones not a single O win
   survives one free pass for X. Later, 92–96 % do not.
2. **Early O wins have no threat yet.** Up to 11 stones, O has no threat in
   85 % of its wins. The zugzwang law of idea 26 counts existing threats
   only, so it cannot see these wins.
3. **X wins are more robust.** A quarter to two fifths of them survive a
   free pass for O.
4. **Mechanism** (principal variations, `explore.rs`): in early O wins, O
   gets the whole top layer. X has to move first in every column pair, so O
   takes the last cell of every column. O wins with a horizontal line on
   layer 4. The old O-win rule sees this only when every column already
   has even height.

## Step 3: the column-pair rule for O (`pairs.rs`)

X to move. The number of columns of odd height is even, 2k. O pairs them
up and plays this strategy:

* X plays in a column of even height (on layer 1 or 3): O plays directly
  above (follow-up).
* X plays in an odd column A (on layer 2 or 4): O plays the next cell of
  A's partner B (also on layer 2 or 4). From then on A and B have even
  height, and the follow-up covers them.

So X gets the free cells on layers 1 and 3 plus exactly one of the two
next cells of each pair. O gets all other free cells on layers 2 and 4.

* **pairs-noX:** if no X line fits in X's cells for any choice of X, X
  cannot win.
* **pairs-O:** if moreover O has a complete line in its cells for every
  choice, O wins. The board fills up, O's line with it, and X never
  completes a line.

The best pairing is tried for each claim; the board has at most 8 odd
columns, so at most 105 pairings.

| board | stones | O wins seen, old rules | with pairs-O |
|---|---|---|---|
| L | 12–15 | 22 % | 36 % |
| L | 16–19 | 47 % | 62 % |
| T | 12–15 | 28 % | 47 % |
| T | 16–19 | 51 % | 69 % |
| plus | 12–15 | 33 % | 55 % |
| triangle | 16–19 | 22 % | 32 % |
| triangle | 20–23 | 37 % | 50 % |
| U | 16–19 | 8 % | 15 % |
| U | 20–23 | 24 % | 35 % |

* No wrong claim on any board.
* pairs-noX adds nothing: the zipping inside the existing pairing rule
  already covers it.
* pairs-O is new. The main solver has no O-win rule at all, and it needs
  "can O win?" searches too, because strategy stealing fails (idea 5).

Still open: early O wins, below about 12 stones. There X is often already
refuted (up to 78 % on L), but no fixed pairing strategy guarantees O a
complete line, although O wins in the end.

## Step 4: rules inside the family solver (`FAMILY_RULES`)

`family.rs` can apply static rules at quiet nodes. `FAMILY_RULES` is a bit
mask:

* 1 = pairing with zipping: "X cannot win", X to move, attacker X;
* 2 = column pairs: "O wins", X to move;
* 4 = generalised odd threat: "X wins", O to move.

The main solver's rules run on the one-sided embedding of step 1. All
values are unchanged.

| board, question | nodes without | with all rules (7) | factor | time |
|---|---|---|---|---|
| L, value of the empty board (draw) | 3.10·10⁷ | 1.13·10⁷ | 2.7x | — |
| T, value (draw) | 6.95·10⁷ | 2.73·10⁷ | 2.5x | 12.5 → 6.9 s |
| plus, value (draw) | 4.98·10⁷ | 1.94·10⁷ | 2.6x | — |
| triangle after X 1, "can O win?" (yes) | 1.00·10⁹ | 3.94·10⁸ | 2.5x | 177 → 96 s |

Which rule brings the gain (T after X 1, draw; nodes for the whole value):

| rules | none | 1 pairing | 2 column pairs | 4 odd threat | all |
|---|---|---|---|---|---|
| nodes | 6.52·10⁷ | 6.40·10⁷ | 2.95·10⁷ | 6.22·10⁷ | 2.67·10⁷ |

The new column-pair rule does nearly all of the work (2.2x alone). The old
rules add 2–5 % each. The rule pays off even for draws: it ends the
refutation of bad X moves early.

The open U-shape question (X 0, "can O win?") was run with all rules
(`run_u.sh`, `out/U0_O_rules.txt` of idea 27), in parallel with the
rule-free run. It started from a copy of the rule-free table, which stays
valid because its entries are exact values. **Result: O cannot win, so the
U-shape is a draw.** The run with rules finished after 2.3·10¹⁰ nodes
(2.3 h); the rule-free run had not finished after 1.39·10¹² nodes (about
3 days) and was stopped. The two numbers are not a clean factor: the rule
run profited from the rule-free table. But the rules decided the one case
that search alone did not finish.

## Step 4b: the column-pair rule in the main solver (`--pairs-o`)

`Config::pairs_o` (CLI `--pairs-o`, off by default) applies
`solver::pairs_o_wins` at X-to-move nodes inside the rule window: "O wins".
It is used for both attackers; for attacker X it means "X does not win".

Soundness (`cargo test --release --lib pairs_o_is_sound`):

* on 346 random positions where the rule fires, a plain search confirms
  O's win;
* on 400 positions, the values for both attackers are the same with and
  without the rule, while the rule fires 2.1 million times inside the
  searches.

Benchmark (`bench_main`; random positions, all other rules on, fresh 64 MB
table per position; `out/bench_main.txt`):

| stones | attacker | positions | nodes without | nodes with | factor | time without → with |
|---|---|---|---|---|---|---|
| 40 | O | 100 | 1.13·10⁵ | 8.08·10⁴ | 1.40x | 0.2 → 0.2 s |
| 36 | O | 100 | 1.77·10⁶ | 1.14·10⁶ | 1.55x | 0.5 → 0.5 s |
| 32 | O | 100 | 1.63·10⁷ | 1.17·10⁷ | 1.40x | 2.6 → 2.7 s |
| 28 | O | 100 | 4.97·10⁸ | 3.83·10⁸ | 1.30x | 90.5 → 76.9 s |
| 24 | O | 40 | 7.53·10⁸ | 4.78·10⁸ | 1.57x | 143 → 100 s |
| 24–40 | X | 40–100 | unchanged | unchanged | 1.00x | unchanged (± 3 %) |

* Attacker O: 1.3–1.6x fewer nodes. Time falls by up to 1.4x with fewer
  stones, where the nodes are expensive; with many stones the cost of the
  rule eats the gain.
* Attacker X: the rule never fires before the pairing rule, which already
  refutes X in these positions (pairs-O implies pairs-noX, and zipping
  covers that).
* The gain is smaller than in the family solver (2.5x), because the main
  solver has more rules and its "can O win?" searches have other
  bottlenecks (X's threats on the full board).

## Open points: early O wins

Below about 12 stones the rules see almost no O win. The reason: under
the fixed column-pair strategy X gets every empty cell on layers 1 and 3.
Early on whole rows are still empty there, so X would have a line and the
rule fails. In the real game O first breaks these rows with its own stones
and only then switches to the follow-up. No rule sees these first O moves.

### A. "O cannot win" as a rule: not possible in this form

The idea was to give the family solver the pairing rule from O's side as
well. That does not work, and the main solver does not have it either:
`pairing_refutes`, `pairing2_refutes` and `pairing_ae_refutes` fire only for
attacker X. The reason is parity. Both boards have an even number of
cells. With O to move an odd number of stones lies, so the number of empty
cells is odd. A follow-up strategy for X answers every O move inside a
fixed pair; with an odd count one cell stays unpaired. When O plays it, X
has to open a pair itself, and in a vertical pair O then gets the upper
cell. So the zugzwang control belongs to O. X can take it back only with an
odd threat, and then the existing odd-threat rule already proves an X win,
not a draw. A draw in which O cannot win therefore has no static proof so
far. This explains why the "can O win?" proof of the U after X 0 was the
hardest case: almost every branch has to be searched to the end.

### B. How far is an early O win from a rule? (`depth.rs`)

For every O win with X to move: the smallest d such that O forces, within
d O moves and against every X reply, a win or a position where a static
O-win rule holds (column pairs, claimeven-O, pairing-O). L, T, plus (28
cells), positions of step 1 with up to 15 stones:

| board | stones | O wins | d ≤ 2 | d = 3–5 | d = 6–8 | d > 8 | rule takes over at (median stones) |
|---|---|---|---|---|---|---|---|
| L | 4–7 | 84 | 1 % | 11 % | 48 % | 40 % | 22 |
| L | 8–11 | 214 | 23 % | 24 % | 37 % | 16 % | 20 |
| L | 12–15 | 190 | 52 % | 29 % | 19 % | 0 % | 18 |
| T | 4–7 | 90 | 14 % | 4 % | 43 % | 38 % | 21 |
| T | 8–11 | 208 | 33 % | 20 % | 33 % | 14 % | 18 |
| T | 12–15 | 226 | 64 % | 18 % | 18 % | 0 % | 14 |
| plus | 4–7 | 112 | 21 % | 3 % | 32 % | 45 % | 18 |
| plus | 8–11 | 206 | 40 % | 19 % | 26 % | 15 % | 16 |
| plus | 12–15 | 212 | 73 % | 15 % | 12 % | 0 % | 14 |

| triangle (36 cells) | 8–11 | 60 | 8 % | 2 % | 18 % | 72 % | 22 |
| triangle | 12–15 | 268 | 20 % | 16 % | 24 % | 40 % | 22 |

(The median counts only positions with d ≤ 8; "d > 8" takes over at 22
stones or later on L, T, plus. Triangle: the run was stopped after 25 min;
the rows hold the 328 positions finished by then, so they are a partial
sample.)

* Early O wins are far from the rules: from 4–7 stones, 77–88 % need 6 or
  more O moves, and the rule takes over at about 18–22 of 28 stones, i.e.
  at two thirds to four fifths of the board.
* So better move ordering for O does not close the gap. O's win is a long
  manoeuvre, not a short step into a known pattern. A new rule (C or D) is
  needed.
* On the triangle (36 cells) the gap is larger still: from 8–11 stones,
  72 % of the O wins are more than 8 O moves away from any rule.
* The distribution is split: a share of the positions is settled at once
  (d ≤ 2), the rest only near the end. The more central the coupling
  (plus > T > L), the earlier the rules take over.

### C. More flexible pairs: done, two variants (`zip.rs`)

**C1, zipped columns (`zip.rs`).** O pairs the empty cells of two columns
from the bottom ("zipping", the i-th empty cell of A with the i-th of B),
now also for columns of even height, above that vertical pairs. Valid
under gravity: when X plays A_i, the cells below it are filled, and with
them their partners below B_i, so B_i is playable. This barely helps: on
L, T, plus at most +3 percentage points over column pairs (12–15 stones),
nothing early. Early on, the pairing rules do not even refute X; what
refutes X there is Allis' rule set (allis-def: 256 of 298 early O wins on
the L).

**C2, Allis cover with an Aftereven of O (`allis::controller_wins`).**
X to move, even number of empty cells. O wins if a compatible set of
Allis' rule instances refutes every X group and contains an Aftereven:
an O group whose empty cells are all Claimeven upper cells. Under Allis'
strategy X completes no group, the board fills up, and O gets the upper
cells of every Claimeven of the set, so its whole group. In the code the
cover search gets a pseudo problem that only an Aftereven solves.

| board | stones | O wins seen: old rules + column pairs | + zip | + Allis-O |
|---|---|---|---|---|
| L | 4–7 | 0 % | 0 % | **32 %** |
| L | 8–11 | 11 % | 11 % | **53 %** |
| L | 12–15 | 36 % | 39 % | **74 %** |
| L | 16–19 | 62 % | 63 % | **92 %** |
| plus | 4–7 | 8 % | 8 % | **30 %** |
| plus | 8–11 | 22 % | 22 % | **52 %** |
| plus | 12–15 | 55 % | 56 % | **77 %** |
| plus | 16–19 | 72 % | 73 % | **95 %** |

* Allis' rules look at the lines of both sides, so they need the
  two-coloured filler of step 1, which exists only for L and plus (not for
  T, triangle, U).
* No wrong claim: Allis-O fired on 677 (L) and 775 (plus) of 3,000
  positions each, always on O wins.
* Main solver: `cargo test --release --lib allis_o_is_sound` confirms all
  82 root firings on random positions with a plain search; the values are
  unchanged for both attackers, with 495,000 firings inside the searches.
  `Config::allis_o_max` (CLI `--allis-o <stones>`, 0 = off) applies it at
  X-to-move nodes with fewer stones.

**C2 on the full board.** There it hardly helps:

How often the O-win rules hold on random positions of the full board with
X to move (`fire_main.rs`, 2,000 positions per stone count, all values, not
only O wins), and the cost per call:

| stones | column pairs | Allis-O | Allis-O, not column pairs | µs per call: column pairs | Allis-O |
|---|---|---|---|---|---|
| 16–24 | 0 % | ≤ 0.1 % | ≤ 0.1 % | < 0.1 | 35–66 |
| 28–36 | ≤ 0.1 % | 0.1–0.3 % | 0.1–0.3 % | < 0.1 | 19–28 |
| 40 | 0.8 % | 1.5 % | 1.3 % | < 0.1 | 15 |
| 44 | 2.0 % | 3.4 % | 2.5 % | < 0.1 | 10 |
| 48 | 6.2 % | 5.5 % | 2.4 % | 0.1 | 6 |

Benchmark (`bench_main`, 40 positions, nodes and time):

| stones | attacker | none | column pairs | + Allis-O (below 64 stones) |
|---|---|---|---|---|
| 32 | O | 9.83·10⁶, 2.0 s | 7.38·10⁶, 1.8 s | 6.65·10⁶, 5.8 s |
| 36 | O | 7.41·10⁵, 0.3 s | 5.97·10⁵, 0.3 s | 4.85·10⁵, 0.7 s |
| 28 | O | 1.22·10⁸, 21.7 s | 8.38·10⁷, 17.1 s | 8.38·10⁷, 17.5 s (below 32 stones) |

* On the full board the rules hold only from about 40 of 64 stones on; at
  28–31 stones Allis-O did not fire once in the search.
* A call costs 6–66 µs, about a thousand nodes. Wherever it fires it
  saves some nodes, but it costs about three times the time.
* So the leap of the family does not carry over yet. The family boards
  have 19 lines on 28 cells; the full board has 76 lines on 64 cells,
  with lines in every direction. A cover of all X groups is found only
  late. `--allis-o` stays off.

### D. A rule for the top layer

Roughly: O can break X's rows on layers 1 and 3 in a few moves without
losing the tempo; after that the fixed strategy applies. No simple sound
form is known yet. B suggests that the number of breaking moves is large
(6–8 O moves), so D would have to describe a long phase.
