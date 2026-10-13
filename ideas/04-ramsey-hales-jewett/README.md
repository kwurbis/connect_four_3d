# Idea 4 — Ramsey theory / Hales–Jewett: is the game decided by counting?

Run: `cargo run --release --example ramsey` (~1 min).

## Question

The Hales–Jewett theorem says that for every `n` and number of colours `r`
there is a dimension `d` such that every `r`-colouring of the cube `[n]^d`
contains a monochromatic combinatorial line. If the 4x4x4 board (`n = 4,
d = 3`, 76 geometric lines) were such a "Ramsey board", every full board would
contain a line for somebody and the game could never end in a draw — then the
standard strategy-stealing argument (in the gravity-free game) or a simple
parity count might already decide it.

## Results

| quantity | value |
|---|---|
| draw colourings found (32 X / 32 O, no monochromatic line) | 300 of 300 local-search runs |
| of those reachable by a legal gravity game (X first, alternating) | 300 / 300 |
| average X stones per layer in a draw colouring | 8.07, 8.01, 7.98, 7.94 (no structure) |
| blocking number τ (min. cells meeting all 76 lines) | **19** (e.g. 6/4/5/4 per layer) |

Example of a reachable drawn final position (layers top to bottom, rows separated by spaces):

```
z=3: ooXo oXXX XooX oXXo
z=2: oooX oXoo Xooo ooXX
z=1: XXoX XoXo ooXX XXXo
z=0: XoXX oXoo XXoX XooX
```

## What this means

* **4x4x4 is not a Ramsey board.** Draw colourings are plentiful (min-conflicts
  local search finds one in every run), and gravity does not exclude them
  (every one found can be produced by a legal alternating game). So the
  outcome can only be decided strategically; there is no counting shortcut.
* **τ = 19 > 16.** The 16 vertical lines are pairwise disjoint, so τ ≥ 16; a
  blocking set of size 16 would be a "diagonal Latin square" `z = L(x,y)`
  that also meets every plane diagonal and the space diagonals. The exact
  branch-and-bound shows none exists. A defender who wants to keep the
  attacker from *every* line must eventually own a blocking set of ≥ 19
  cells, i.e. only 13 of its 32 stones are free. The analogous number for a
  single layer (10 lines: 4 rows, 4 columns, 2 diagonals) is 4.
* **Hales–Jewett / Erdős–Selfridge weights.** The classical bound for a draw
  being forced (Breaker wins Maker–Breaker on a hypergraph with
  `Σ 2^{-|A|} < 1/2`) is far away: `76 · 2^{-4} = 4.75`. The empty board is
  "rich" in the Ramsey sense; any proof will need strategy (see idea 3 for
  potential functions inside the search).

## Status

Negative result (useful): no theorem of Ramsey type settles the game; it
justifies spending the effort on search plus strategy-based static rules
(ideas 2, 3, 6).
