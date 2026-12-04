# Idea 25 — Region certificates and invariants (external package "invarianten-4x4x4")

An idea from another Claude session, handed over as a package (not stored
here): exact "region games" (Red = X moves first in a set of 1–3 columns,
Yellow = O answers in the same set), a catalog of all non-dominated Yellow
strategies for regions of 1–2 columns (335, 15 different in effect), SAT
certificates "Red does not win" (choose regions covering all columns and a
strategy per region so that every live Red line is blocked), three laws for
which cells Yellow can secure, and as an open task an automatic search for
global inductive invariants by SAT.

## Relation to this solver

* Law 1 ("Yellow secures cell (c, z) iff z ∈ {2, 4} and z ≠ b_c + 1") is
  Allis' claimeven: the upper cell of each pair in a column with an even
  number of free cells.
* Law 2 (two cells in different columns, Yellow gets one iff they have
  equal numbers of free cells below) is the horizontal pair of the zipping
  rule (`solver::zip_odd`, idea 2).
* The certificates are a "Red does not win" rule of the same kind as
  `pairing_ae_refutes` (claimeven + zipping + aftereven).

## Comparison on the package's 865 solved positions (`inv_compare.rs`)

The package's positions (28–48 stones, Red to move, from heuristic games)
with its values and certificates (`d0k2`: regions of 1–2 columns at the
position; `d2k2`: for every Red move a Yellow reply after which a
certificate exists):

* This solver's values agree with the package's on **all 865 positions**
  (523 Red wins, 340 Yellow wins, 2 draws): an independent check of both
  solvers.
* Of the 342 positions Red does not win:

| | package certificate | this solver's pairing rule | both |
|---|---|---|---|
| at the position | 16 | 37 | 13 |
| after one move pair | 65 | 95 | 62 |

The package's 3-column extension raises its counts to 18 and 70. The
region certificates settle **3 positions** at either depth that the
pairing rule misses; the pairing rule settles 24 (depth 0) and 33 (depth
2) that they miss, mainly through aftereven.

## Assessment of the open task (global invariants by SAT)

* Runs here: the package's C solver compiles, `python-sat` installs from
  PyPI.
* The induction check `∃s: P(s) ∧ ⋀_m ⋁_{m'} ¬P(smm')` (plus the exception
  for Red's immediate wins) is the right counterexample formula. With
  `Pre` as defined, a set that counts full boards (`M(s) = ∅`) as success
  proves only "Red does not lose"; without that clause, a closed set
  proves a Red win, because the game ends after 64 moves.
* Inductiveness is required for *all* positions in P, reachable or not.
  Predicates over global features (threat counts, the parity vector of the
  columns) therefore meet many artificial counterexamples, and the
  invariants that survive are close to the known local strategies
  (claimeven, zipping, the odd-threat rules), which this solver already
  has.
* The concrete measure of value is the one above: a new invariant is
  worth something only if it settles positions the existing rules do not,
  in the 40–48-stone range where the search spends its work.

## Exact winning regions by SAT (`fixpoint_sat.py`)

Notation as in the package: Red = X moves first; S_R = positions with Red
to move; `Pre(X) = {s : M(s) = ∅ ∨ ∃m [win_R(s,m) ∨ ∀m′ smm′ ∈ X]}`;
Q⁺ = no line of either colour and board not full; W = νX.(Q⁺ ∩ Pre(X)),
the positions from which Red wins.

For a root s_r, E_r = {s ∈ S_R : s agrees with s_r on its occupied cells}
is closed under moves (stones never disappear). The program computes
W ∩ E_r symbolically as P = E_r ∩ Q⁺ ∩ ¬[c₁] ∩ … ∩ ¬[c_k], [c] = positions
containing the cube c (a partial assignment of the free cells):

1. SAT: find s* ∈ P without a good move (no immediate win, and for every
   Red move some Yellow reply leaves P). Formula: one copy of the position
   after each move pair (≤ 16 × 16).
2. Generalize s* to a cube c ⊆ s* such that every s ∈ P ∩ [c] is bad
   (second SAT call with the cube as assumptions; shrunk by the UNSAT core,
   then literal by literal), and set P := P ∩ ¬[c].
3. Stop when no bad position is left: then P is closed, P = W ∩ E_r, and
   Red wins s_r iff s_r ∈ P. Stop early when a cube contains s_r.

Soundness: W ∩ E_r ⊆ P is invariant, because a position of W always has a
good move into W ⊆ P and is never excluded.

Roots: searched positions with X to move from the proof of `0fc3484b79a2`
(`dump_open.rs`); this solver's result for comparison.

| stones (free cells) | roots | agree with the solver | cubes for a proven win: median (range) | cube size (free cells fixed) | time |
|---|---|---|---|---|---|
| 52 (12) | 8 | 8 | 6 (1 win) | 3–6 | < 0.1 s |
| 48 (16) | 30 | 30 (27 wins, 3 not) | 184 (3–1,799) | mean 6–8 | 0.1–84 s |
| 44 (20) | 12 | 11 (1 over 900 s) | 811 (32–3,420) | mean 7–9 | 0.1–418 s |

**Which stones carry the win?** A set G of root stones is irrelevant if Red
wins for every colouring of G (the count condition is dropped for this;
Pre and W do not depend on it, and unbalanced positions are never successors
of the real root). On a 52-stone root with a win: 48 of the 52 stones are
irrelevant one at a time, but adding them up greedily (20 s per check)
reached only 20 before the checks ran out of time: the colourings multiply
the state space, and the win rests on combinations of stones, not on a few.

## Findings

* The method is exact and agrees with the solver on every finished root.
* **The winning structure is not compact**: the winning region of a single
  48-stone root needs a median of 184 excluded cubes, a 44-stone root 811,
  each fixing 6–9 cells; the number grows quickly with the free cells. No
  small invariant describes these endgames.
* As a search aid it is far too slow: the solver settles these positions in
  20–1,000 nodes (micro- to milliseconds), the fixpoint in 0.1–400 s.
* Its value is as a checkable certificate and analysis tool: the cube list
  is an explicit, independently verifiable description of the winning
  region of an endgame.

## Recurring structures in the cubes (`mine_cubes.py`, `mine_result.txt`)

Cubes of 200 roots (48–52 stones; from the proofs of `0fc3484b79a2`,
`75c21aeefdf19b0510` and `d39f78ed46d0abfd151f57`; 188 finished, all in
agreement with the solver, 12 over the time limit of 120 s): 95,327 cubes.
For a literal at cell x, d = free cells below x at the root (d = 0: x is
playable at the root).

* **Which cells cubes fix:** playable cells (d = 0) most often (51–64 %),
  higher cells less (30–41 %). The higher above the fill level, the more
  often the fixed value is Yellow (z = 4: 26 % Yellow at d = 0, 51 % at
  d = 3).
* **Line states:** of the live lines a cube touches, the most frequent
  states with the cube are Yellow 2 + one fixed empty cell (10 %), a Yellow
  threat with the open cell left open (7.6 %) or fixed empty (5.6 %): the
  cubes record Yellow's attacking lines.
* **Sub-patterns** (2–3 literals linked by lines, not all in one column,
  canonical under the 8 symmetries; lift = count / expected count for
  independent literals). The most widespread with high lift, in 15–29 % of
  the roots, lift 14–51:
  * Yellow on a cell, the cell above empty, and a neighbouring cell at the
    height of that upper cell empty and playable: after Yellow's stone both
    upper cells are playable at once (example: `b1/3 = G`, `b1/4` empty,
    `b2/4` empty and playable; lift 16–21 in 28–29 roots).
  * The same across two heights on a rising diagonal (`b1/2 = G` with `b1/3`
    empty, `a1/2` empty and playable; lift 51 in 21 roots).

  Both are Allis' baseinverse (two cells of one line playable at the same
  time: the defender gets one of them), in the form of law 2 (equal free
  cells below). The mining rediscovers the known building blocks and finds
  nothing beyond them; the most widespread patterns occur in under a third
  of the roots.
