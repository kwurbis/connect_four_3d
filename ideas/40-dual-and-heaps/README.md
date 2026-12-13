# Idea 40: dual hypergraph and the "heap of pieces" algebra

Two structural ideas from the user, explored with measurements instead of
being dismissed on arguments.

## A. The dual positional game (points ↔ lines)

The dual H* of a hypergraph H swaps cells and lines: every line becomes a move,
every cell becomes the winning set "own every line through this cell".
For 4×4×4: 76 moves, 64 winning sets (48 of size 4, 16 of size 7; 76·4 = 304 =
48·4 + 16·7). Gravity has no meaning in the dual (it lives on the cells).

`examples/dual.rs` solves strong game and Maker-Breaker (Maker first / second)
on H and H* (negamax + table + forced moves, no gravity).

| H | H strong | H* strong | H* Maker-Breaker (Maker 1st / 2nd) |
|---|---|---|---|
| 3×3 | draw | 1st wins | Maker / Maker |
| 4×4 | draw (lit.) | 1st wins | Maker / Maker |
| 5×5 | draw (lit.) | 1st wins | Maker / Maker |
| AG(2,3) | 1st wins | draw | Breaker / Breaker |
| Fano (self-dual) | 1st wins | 1st wins | Maker / Breaker |
| 3×3×3 | 1st wins | ? (>2·10⁷ nodes) | ? |
| 4×4×4 | 1st wins (lit., no gravity) | ? | ? (>3·10⁷ nodes, plain search) |

600 random hypergraphs (8–12 points, sets of size 3–4), strong-game values:

| H \ H* | 1st wins | draw |
|---|---|---|
| 1st wins | 194 | 44 |
| draw | 198 | 164 |

Result: **no value transfer** between H and H*, in either direction. Reason:
duality swaps the two parameters that decide these games, line size k and
point degree D (|set in H*| = degree in H, degree in H* = line size in H).
Small k / large D favour the first player in H, but give large sets / small
degrees in H*. The useful duality for the draw goal is the other one
(Maker-Breaker ↔ blocker/transversal): X ≥ draw ⇐ X wins as Breaker against
Maker O, which is what the `--attacker 1` jobs compute.

## B. Commuting moves: heaps of pieces, trace monoids, Artin groups

A game record is a word of moves. Two moves of the same player in different
columns commute (same board); moves in one column never do (order = height).
"Some letters commute, others not" is a trace monoid (Cartier–Foata); gravity
stacking is exactly Viennot's heaps of pieces; its group is a right-angled
Artin group. Braid groups are Artin groups too: far-apart crossings commute
(σ₁σ₃ = σ₃σ₁) like our columns, but braids add σ₁σ₂σ₁ = σ₂σ₁σ₂, which
gravity moves do not have. With alternating colours, X moves are swapped only
across one O move: X a, O b, X c ≡ X c, O b, X a.

`examples/heaps.rs` measures, after `0fc3484b7`, on random no-blunder positions
(table-free "dumb" solver of idea 38, limit 5·10⁶ nodes):

| stones | nodes / distinct boards (geo-mean, max) | board splits into ≥2 independent column groups |
|---|---|---|
| 32 | 1.5, 29 | 0 % |
| 36 | 7.9, 108 | 0 % |
| 40 | 12–32, 85–221 | 0 % |
| 44 | 4.6–8.8, 47–114 | 5–8 % |
| 48 | 2.6–3.1, 19–26 | 12–20 % |
| 52 | 1.9, 5 | 40 % (mostly single dead columns = tempo) |

So commutation explains a large part (up to ~30x) of the table-free solver's
gap at 40 stones; true independence (game sums) appears only from ~44 stones.

**New pruning rule (normal form for X only).** If X played a, then O played b
(b not on top of a), X may not play c < a (cell index): the board after
(c, b, a) is the same. Removing only X options keeps every found proof valid
(sound), but loses proofs where O's reply depends on X's order (incomplete).
80 positions per level, table-free solver:

| stones | X proofs kept | node saving where kept | variant "only after unforced O moves": kept / saving |
|---|---|---|---|
| 40 | 25/36 (69 %) | ~51x | 28/36 / ~32x |
| 44 | 40/58 (69 %) | ~23x | 42/58 / ~20x |
| 48 | 40/55 (73 %) | ~5x | 41/55 / ~5x |

Open: the effect inside the real solver, whose table already merges
transpositions; the natural use is a cheap first proof attempt (probe) with
the rule, falling back to the full search when it fails.

Literature: Beck, *Combinatorial Games: Tic-Tac-Toe Theory* (2008); Hefetz,
Krivelevich, Stojaković, Szabó, *Positional Games* (2014); Cartier & Foata,
*Problèmes combinatoires de commutation et réarrangements* (1969); Viennot,
*Heaps of pieces I* (1986); Charney, *An introduction to right-angled Artin
groups* (2007).
