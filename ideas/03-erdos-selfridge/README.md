# Idea 3 — Erdős–Selfridge potential functions

Run: `cargo run --release --example erdos_selfridge` (~5 min).
Solver rule: `es_flat_refutes` in `src/solver.rs`, flag `--es`.

## Theory

Maker–Breaker reduction: if X wins the real game, X also wins the
Maker–Breaker game on the same board (O only blocks, O's lines don't count),
because X's real strategy never lets O complete a line first. Hence
"Breaker wins the Maker–Breaker game" ⇒ "X cannot win" (draw or O win).

Erdős–Selfridge (1973): in a Maker–Breaker game on hypergraph `H`, Breaker
wins if `Φ = Σ_{A ∈ H} 2^{-|A|} < 1/2` (Maker moves first), or `< 1` (Breaker
moves first). Proof: Breaker always takes the cell of maximum weight
`w(c) = Σ_{A ∋ c} 2^{-|A \\ claimed|}`; each (Breaker, Maker) round does not
increase `Φ`, and a completed Maker set would contribute 1.

Mid-game, `H` = X's live lines (no O stone), `|A|` = empty cells of the line.

### Gravity breaks the proof

The round argument needs "Maker's next cell was available to Breaker". With
gravity, Breaker's move `y` *unlocks* the cell above `y`, which Breaker could
not have taken. **Computationally confirmed:** among 27,098 random late
positions where the classical criterion claims "X cannot win", **1,084 (4 %)
are X wins.** Example (O to move, `Φ_X = 0.5 < 1`, yet X wins — every O move
opens a cell for X):

```
z=3  X O X .   . X O .   O . . .   X . . O
z=2  O X O .   . O X .   X O . O   X O X X
z=1  O X O X   O O X X   X X . O   O X O X
z=0  O X X O   X O O O   X X O X   O X O X
```

A natural "gravity-aware" fix that discounts deep cells (each empty cell
below a line cell halves its weight) is **also unsound** (82 wrong out of 660
claims).

### A sound special case (new)

**Theorem (flat Erdős–Selfridge).** Let `R` be the set of empty cells of X's
live lines. If every cell of `R` is currently playable, then
`Φ < 1/2` (X to move) or `Φ < 1` (O to move) implies X cannot win.

*Proof.* A cell becomes playable only when the cell below it is filled. Every
cell of `R` is already playable, so no future move unlocks a cell of `R`, and
cells outside `R` never matter for X's live lines (X's lines through them
are dead or already contain only X stones). Restricted to the live lines the
game is therefore exactly the gravity-free Maker–Breaker game, where Breaker's
greedy move is always legal; when Breaker's greedy cell is outside `R` (no
weight left) any legal move will do. Apply Erdős–Selfridge and the reduction
above. ∎

Verified: 6,935 claims on late positions, **0 wrong**; also part of the
brute-force-checked unit test.

## Measurements

| | X to move | O to move |
|---|---|---|
| positions (28–51 stones) | 2000 | 2000 |
| X cannot win | 743 | 1330 |
| classical ES claims (unsound) | 1 | 8 |
| pairing rule (idea 2) catches | 57 | – |

`log2 Φ_X` is almost always between −1 and 2 for both outcomes (the potential
hardly separates wins from non-wins). Inside the search (300 positions at
difficulty 32) the sound flat rule fires 20k times but saves only 0.1 % of
the nodes: where it applies, the subtrees are tiny anyway.

## Conclusion

* Erdős–Selfridge as such is **unsound with gravity**, and the threshold
  1/2 is far below typical potentials (4.75 on the empty board).
* The sound flat version is a nice theorem but practically irrelevant.
* The gravity-compatible analogue of a Breaker potential strategy is the
  *pairing / follow-up* family (idea 2), which is 50x more effective.
* Open direction: a potential that tracks parity (who will be forced to
  fill each column) — essentially a weighted claimeven. That is where the
  4 % counterexamples come from.
