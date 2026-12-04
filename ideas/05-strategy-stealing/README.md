# Idea 5 — Strategy stealing and zugzwang

Run: `cargo run --release --example stealing` (~1–3 min). Exact 3-valued
minimax with memoisation on late positions (46–51 stones).

## Question

For gravity-free games such as Qubic or tic-tac-toe, *strategy stealing*
proves the first player cannot lose: if the second player had a winning
strategy, the first player could make an arbitrary move and then follow it,
because **an extra stone never hurts**. Does that monotonicity hold with
gravity? If yes, X ≥ draw would be a theorem and the search could be
restricted to "X wins vs. draw".

## Results (3000 random reasonable positions)

| effect | count |
|---|---|
| zugzwang: the side to move would rather pass | 61 (2.0 %) — 43 of them flip a **loss into a win** |
| extra stone for the side to move (24,439 tested) | **1663 made the result strictly worse** (6.8 %) |

Example: X to move wins, but with an *extra* X stone at column 1, z = 2 (and
still X to move) X loses: the stone opens z = 3 above it for O, which
completes an O line, or wrecks the parity of a column.

```
z=3: O... O..O X... ..XO
z=2: X.OO X.XX O.XX ..XO
z=1: XXOX X.OO O.XO X.OO
z=0: XOXX OXXO XOOO OXOX
```

## What this means

* **Strategy stealing is not available** for Connect Four 3D: an extra stone
  can hurt (it unlocks the cell above it and flips column parity), and
  zugzwang is real. There is no free theorem "X does not lose". Romen's
  pruning assumption "X wins" is a working hypothesis only; a full solution
  must either prove an X win or settle draw vs. O win with a second search
  (attacker O), which the solver supports (`--attacker 1`).
* The same phenomenon is what makes the parity rules of idea 2 (claimeven,
  odd threats) strong: tempo, not material, decides many positions. Any
  potential-function argument (idea 3) has to account for it.
* Algorithmic consequence: "null-move" style pruning (pretend the opponent
  passes) is **unsound** here and must not be used.
