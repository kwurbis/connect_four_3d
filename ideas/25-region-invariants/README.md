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
