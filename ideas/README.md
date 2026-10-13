# Ideas towards solving Connect Four 3D

Each folder holds one idea: statement, proof or argument, the code that
implements it, an experiment (`cargo run --release --example <name>`) and
measured results.

| # | idea | verdict |
|---|---|---|
| 1 | [Dead-cell normalization and tempo pooling](01-dead-cell-normalization/) | Proven sound; −23 % nodes (normalization), a further −5 % (tempo pooling). Constant factor. |
| 2 | [Pairing strategies and zugzwang rules](02-pairing-and-zugzwang/) | **The most productive direction.** Claimeven + zipping −37 % nodes; the new generalised odd-threat rule −35 %; aftereven on both sides a further −22 %. Theorem: no pairing strategy refutes X from the empty board. |
| 3 | [Erdős–Selfridge potentials](03-erdos-selfridge/) | Classical criterion is **unsound with gravity** (4 % counterexamples). New sound "flat" special case, but practically irrelevant. |
| 4 | [Ramsey / Hales–Jewett](04-ramsey-hales-jewett/) | Not a Ramsey board: drawn full boards are plentiful and reachable. Blocking number τ = 19. No counting shortcut. |
| 5 | [Strategy stealing and zugzwang](05-strategy-stealing/) | **Strategy stealing fails**: an extra stone can turn a win into a loss (6.8 % of tests). "X does not lose" is not a theorem. |
| 6 | [Maker–Breaker relaxation](06-maker-breaker/) | Very loose (X wins the relaxed game in ~90 % of positions it cannot win in reality): O defends by counter-threats, not by blocking. |

## The picture so far

* Counting arguments (Ramsey, Hales–Jewett, Erdős–Selfridge, Maker–Breaker)
  do **not** settle the game or its subtrees: 4x4x4 with gravity is
  "rich" (drawn boards exist), and defence works through threats and parity.
* What does settle whole subtrees is **parity / follow-up theory**
  (Allis-style rules adapted to 4 layers). Each sound rule we added removed
  20–40 % of the search tree, and the effect compounds.
* Strategy stealing fails, so both "X wins" and "O wins" searches are needed
  for a full solution.

## Next steps

1. More Allis rules (lowinverse, highinverse, baseclaim, before,
   specialbefore) in the 4-layer setting, and a VICTOR-style compatibility
   solver that combines rule applications to cover all lines.
2. X-side rules beyond the single zugzwang column (several odd threats,
   threats combined with aftereven).
3. Residual-hypergraph canonicalization (idea 1, "going further"): merge
   positions whose live structure is isomorphic, not just symmetric.
