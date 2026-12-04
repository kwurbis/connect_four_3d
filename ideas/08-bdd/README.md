# Idea 8 — Symbolic search with BDDs

Code: `src/bdd.rs` (BDD package and 4x4x4 board encoding),
`ideas/08-bdd/experiment.rs` (run with
`cargo run --release --example bdd -- validate|terminal|local|scale`).
Tests: `bdd::tests` (including `local_solve_matches_brute_force`).

Literature (read in full, see `ideas/07-literature`): Edelkamp & Kissmann
(AAAI 2011) on BDD sizes for Connect Four, Edelkamp, Kissmann & Rohte (2014)
on BDD-based perfect hashing, and Böck (2025), who strongly solved 7x6 Connect
Four with BDDs in 47 hours on one core (128 GB, peak 1.1 G nodes).

## What was built

* A small BDD package: unique table with open addressing, a computed table for
  `ite`, `and/or/not`, cofactors via `restrict`, `satcount` and
  garbage collection by compaction (roots are passed in and renumbered).
* **Böck's compressed column encoding**: each column of height `h` uses `h+1`
  variables. The highest true variable is a marker for the column height and
  the variables below it are the stone colours. 4x4x4 needs `16·5 = 80`
  variables instead of 128 for 2 bits per cell. A position set is a BDD over
  these variables; the side to move follows from the layer (stone count).
* Layered **forward images** (all positions after one more move) and a
  **backward pass** (retrograde: win/draw/loss per layer), both column by
  column, so no transition relation BDD is needed.
* `solve_local(x, o)`: symbolic solve of a single position. The forward pass
  builds all positions reachable from it, then the backward pass gives
  win/draw/loss for every one of them. Only lines that are still live in the
  start position enter the win test.

## Results

### 1. Validation (2D, `validate`)

Forward reachability on w x 4 Connect Four reproduces Böck's position counts
exactly: 4x4 161,029; 5x4 3,945,711; 6x4 94,910,577.

### 2. The win test is the bottleneck (`terminal`, `terminal_orders.txt`)

The BDD of "X has a line" (the termination criterion) for 4x4x4, adding the
76 lines one at a time, row-major column order:

| lines added | 8 | 16 | 24 | 32 | 40 | 48 | 56 |
|---|---|---|---|---|---|---|---|
| BDD nodes | 253 | 598 | 920 | 3,317 | 76,031 | 1.40 M | 28.4 M |

It grows by about 20x for every 8 lines. Extrapolating that rate, all 76 lines
would need roughly 10^10–10^11 nodes. The next order tried (snake) filled
the 2^27-entry node table and the run was aborted. This is Edelkamp &
Kissmann's lower bound: the BDD has at least `2^(c/7)` nodes, where `c` is the
number of line edges cut by any balanced split of the variable order. In 2D
(7x6) the lines are short and local, so a column order cuts few of them. In
4x4x4 every column is in 7 lines on average, and the lines run through both
board axes and the space diagonals. No column order is local in both `x` and
`y`, so every balanced split of the 16 columns cuts many lines. **A global
symbolic solve along Böck's lines is out of reach.** The win test alone would
need far more than all of his 7x6 BDDs together.

### 3. Local symbolic solving (`local`, `local_vs_search.csv`; `scale`, `scaling.csv`)

In a subgame only the lines that are still live matter, and in an endgame
position few lines are left. `solve_local` uses that. Every value is checked
against the explicit solver.

| stones | BDD seconds | peak BDD nodes | max layer nodes | max layer positions |
|---|---|---|---|---|
| 48 | 0.8–2.8 | 14 k–41 k | 4 k–15 k | – |
| 44 | 4.9–27 | 67 k–253 k | 19 k–72 k | – |
| 40 | 8.9–129 | 135 k–936 k | 44 k–212 k | – |
| 36 | 73–503 | 0.57 M–2.50 M | 139 k–271 k | 1.4·10^8–5.5·10^8 |
| 34 | 1379 | 7.30 M | 1.42 M | 2.2·10^9 |

* **Compression works for the reachable sets.** At 36 stones, a layer of up to
  5.5·10^8 positions fits in under 3·10^5 BDD nodes, about 2,000 positions per
  node. The peak is set by the win/draw/loss sets in the backward pass, not by
  the reachable sets.
* **Growth.** From 48 to 36 stones the peak grows by about 1.45x per stone
  removed, and 36 → 34 continues at about 2.6x per stone (peak 1.2–2.5 M → 7.3 M). Extrapolated naively to the empty board (36 more stones), that is
  around 10^12 nodes. The real figure is likely lower, because more empty cells
  also means more live lines and so a larger win test (section 2).
* **Against the explicit solver.** The explicit boolean search with pairing
  rules, odd-threat rules and transposition table solves these random
  positions in 1–16,000 nodes and well under a second. The BDD instead
  computes the exact value of *every* position in the subtree: a strong
  solution where search gives a weak one. That only pays off when the subtree
  is needed many times.

## Conclusion

* A global BDD solve of 4x4x4 cannot be done: the win test BDD is exponential
  in the number of cut lines, and the 3D geometry gives no good variable order.
* Local symbolic solving is correct and compresses the reachable sets very
  well, but it is orders of magnitude slower than the pruned boolean search on
  single positions.
* Where it could still help:
  1. **Endgame tables.** Solve all positions with ≥ 44–48 stones that
     share a set of live lines in one symbolic pass, and use the result as a
     leaf oracle. About 85 % of the search nodes have 44–58 stones
     (idea 1, "Where the nodes are").
  2. **BDD as a perfect hash** (Edelkamp, Kissmann & Rohte 2014). Rank the
     positions of a layer through the BDD and store 2 bits per position. This
     replaces the transposition table in a retrograde pass, but the 4x4x4 state
     space is about 10^8 times that of 7x6, which rules it out globally.
