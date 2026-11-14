# Idea 22 — Generalized table entries (partition search with monotone patterns)

Code: `pattern_tt.rs` (example `pattern_tt`), a standalone solver for
measuring the idea. Not yet in the main solver.

## The idea

The transposition table only recognizes identical positions (after
dead-stone normalization). But a proof uses only part of a position:

* A proof that **X wins** uses X stones: the stones of X's winning and
  threatening lines, and one X stone on every line that O could otherwise
  complete at once. It never uses the fact that a stone is O's.
* A proof that **X does not win** uses O stones in the same way.

**Monotonicity.** Take two positions with the same occupied cells and the
same side to move. If X wins the first and the second has X stones on a
superset of cells, X wins the second: X plays the same strategy; every line
X completes in the first game it completes in the second, and O's stones
are a subset, so O completes nothing it did not complete in the first.
(Stone counts need not balance in this argument, and only lines completed
by a new stone count.)

So a result can be stored as a **pattern**: the occupancy plus a stone set.
`(win, R)` covers every position with that occupancy whose X stones include
R; `(no win, S)` every position whose O stones include S. A pattern is valid
exactly if the result holds in its *weakened position*: the kept stones
stay, every other stone goes to the opponent.

Every search result returns its stone set:

| case | stones |
|---|---|
| mover completes a line | the three stones of that line |
| opponent has two openings | their lines, plus blockers of the mover's immediate wins |
| forced block that fails | the child's set, the threat line, blockers |
| mover finds a good move | the child's set (minus the new stone) |
| every move fails | union of the children's sets, lines of the threats that exclude moves, blockers |
| parity rule fires | a reduced set for which the rule still fires **on the weakened position** (re-running the rule is the proof) |

"Blockers": one stone per line that is full except for a playable cell.

## Measurements

`pattern_tt` compares an exact table (hash map on the position) with a
pattern table (hash map on the occupancy, a short list of patterns each).
Both run the same search and move ordering. Node counts, summed over the
positions; "x fewer" is exact / pattern.

**Without parity rules**, searched positions of the proof of `0fc3484b79a2`:

| stones | 44 | 40 | 36 | 32 | 28 | 24 |
|---|---|---|---|---|---|---|
| pattern table | 1.16x | 1.46x | 1.36x | 1.59x | 1.72x | 1.98x |
| dead-stone / tempo keys of the main solver, for comparison | 1.05x | 1.01x | 1.04x | 1.05x | 1.04x | 1.07x |

A proof uses 13–15 of the 16–24 stones of the colour: about a third of the
stones do not matter.

**Without parity rules**, random positions, by patterns kept per occupancy
(the oldest is replaced):

| stones (nodes per position, exact) | 1 | 2 | 4 | 8 | 64 |
|---|---|---|---|---|---|
| 40 (4·10³) | 1.46x | 1.79x | 1.85x | 1.87x | 1.87x |
| 32 (2.5·10⁴) | 1.48x | 1.91x | 2.01x | 2.03x | 2.03x |
| 28 (1.1·10⁴) | 1.71x | 2.30x | 2.41x | 2.41x | 2.41x |
| 24 (6.7·10⁶) | 0.83x | 1.70x | 2.34x | 2.74x | 3.09x |

**With the parity rules** (pairing with aftereven, both odd-threat rules) as
leaves, random positions, 64 patterns per occupancy:

| stones (nodes per position, exact) | rule result uses all stones | cover set, verified by the rule | greedy minimal set |
|---|---|---|---|
| 40 (6·10²) | 1.21x | 1.24x | 1.27x |
| 36 (8·10³) | 1.41x | 1.48x | 1.52x |
| 32 (1.5·10⁴) | 1.47x | 1.62x | 1.67x |
| 24 (2.5·10⁶) | 1.52x | 2.02x (8 patterns: 1.79x, 4: 1.53x) | — |
| 20 (1.6·10⁶) | 1.37x | 1.69x (8 patterns: 1.59x) | — |

Rule results need most stones: the cover set keeps 82 % of them, the greedy
minimal set (one rule call per stone, too slow for real use) 75 %.

**Soundness check.** `CHECK=44`: every stored pattern with at least 44
stones is solved on its weakened position by the exact solver without
rules: about 50,000 patterns, including those from rule leaves, no failure.
All runs also assert that the pattern table returns the exact table's
result.

## Findings

* The gain **grows with the size of the tree** (1.2x at 10³ nodes, 2–3x at
  10⁶–10⁷), the only measure so far that does. The main solver's key
  normalization gains 1–7 % on the same positions, so the two are largely
  independent.
* The parity rules cost about a third of the gain, because a rule result
  depends on three quarters of the stones. A cheap cover set that the rule
  itself confirms gets most of what is possible.
* A few patterns per occupancy are enough for small trees; large trees want
  8 or more. One pattern per occupancy is worse than an exact table.

## Not done

* Integration into the main solver: stone sets through every return path
  (forcing sequences, probing), a fixed-size table keyed by occupancy with
  several patterns per bucket, tempo pooling, and patterns in the df-pn
  table. The per-node overhead (blocker stones, subset tests) is not
  measured.
* Expected there: 1.5–2x on the depth-first probes, possibly more at the
  df-pn level, where trees are far larger.
