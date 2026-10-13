# Idea 6 — Maker–Breaker relaxation

Run: `cargo run --release --example maker_breaker` (~15 min). Solver flag:
`--maker-breaker` (the defender's lines are ignored; it can only block).
Results: `results.txt`.

## Theory

If X wins the real game, X wins the Maker–Breaker game on the same board
with X as Maker: X's winning strategy never lets O complete a line before X,
so ignoring O's lines cannot hurt X. Contrapositive: **if Breaker wins the
relaxed game, X cannot win the real game.** The relaxed search has no
defender threats, no forced blocks for X, and all Breaker potential
arguments (Erdős–Selfridge, pairings) apply directly. Is it a useful prover
for "X cannot win"?

## Results (200 random positions per row)

| stones | X wins real | X wins relaxed | gap (X can't win real, but wins relaxed) |
|---|---|---|---|
| 44 | 115 | 175 | 60 of 85 |
| 40 | 132 | 192 | 60 of 68 |
| 36 | 129 | 195 | 66 of 71 |
| 32 | 133 | 197 | 64 of 67 |
| 28 | 128 | 194 | 66 of 72 |

The relaxation was never violated (`assert`), but it is **very loose**: in
about 90 % of the positions where X cannot win the real game, X wins the
relaxed game. In other words, O almost never holds X by blocking alone; O's
defence consists of **counter-threats** (X has to answer O's openings and
must not play under O threats) and **zugzwang**.

Search cost: on positions X wins in both games, the relaxed search needs
2–4x fewer nodes (no defensive branches), but that proves only a necessary
condition. From the empty board and from Romen's 9-stone position the
relaxed game is unresolved after 120 s (~2.8 · 10⁸ nodes each).

## Conclusion

* As a prover for "X cannot win", Maker–Breaker is nearly useless:
  Breaker almost never wins without its own threats.
* It explains why Erdős–Selfridge-type arguments (idea 3) fail: they are
  Breaker-only. Any static refutation must model the defender's
  counter-threats, which is exactly what aftereven (idea 2) and the
  odd-threat rules do: the defender wins *first*.
* Possible use: a cheap *upper bound* — positions where X loses the relaxed
  game are rare, but when they occur they are settled without any defender
  threat analysis.
