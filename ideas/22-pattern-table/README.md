# Idea 22 — Generalized table entries (partition search with monotone patterns)

Code: `pattern_tt.rs` (example `pattern_tt`), a standalone solver for
measuring the idea; in the main solver `src/ptt.rs` and `Solver::ptt`
(`c43d dfpn --patterns MB`), off by default; `pattern_bench.rs` (example
`pattern_bench`) compares table variants in the main solver.

**Verdict: sound, but not a gain in the main solver.** The prototype's
1.7–2x was measured against an exact table. The main solver's table already
merges positions by dead stones and tempo moves, which covers most of the
same ground; on top of it patterns save 1.2–1.3x nodes on small problems and
nothing on larger ones, at 30–60 % more time per node. See "In the main
solver" below.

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

## In the main solver

`Solver::search` returns the stones of every result in `Solver::expl`
through all its paths: immediate wins, forced blocks, exhausted moves,
static rules (`ptt::rule_stones`: a cover set confirmed by a second rule
call on the weakened position), forcing sequences (`forcing_stones`), and
hits in the key table (which carry no set and count as all stones). The
pattern table (`ptt::PatternTT`, keyed by occupancy, `ways` win and `ways`
no-win entries per bucket, most recent first) is looked up before the key
table and at df-pn nodes. Options: `--patterns MB`, `--pattern-ways N`,
`--pattern-max STONES` (table used only below that stone count),
`--pattern-leaves`, `--pattern-rules-all`.

**Soundness.** Test `solver::patterns_are_sound`: 400 random positions
(30–49 stones), both attackers, five configurations (with and without the
key table, forcing sequences, no rules, plain rules): 4,000 runs agree with
the search without patterns, and 60,087 stored patterns hold on their
weakened positions (plain search, exact keys). With patterns off the search
is unchanged (same node counts and speed).

**Depth-first search, full rules and forcing sequences** (`pattern_bench`,
16 random positions at 26 stones, 4.5·10⁶ nodes each):

| table | nodes | time |
|---|---|---|
| key table with plain keys (what the prototype compared against) | 99.9 M | |
| key table with tempo keys (**the main solver**) | 71.2 M | 20.8 s |
| + patterns, 2 ways | 61.0 M (1.17x fewer) | 0.75x |
| + patterns, 8 ways | 56.0 M (1.27x fewer) | 0.86x |
| + patterns, 8 ways, table below 48 stones only | 69.9 M (1.02x fewer) | 0.78x |
| patterns only, 8 ways | 65.4 M (1.09x fewer) | 0.94x |
| patterns only, 32 ways | 58.8 M (1.21x fewer) | 0.85x |

Against plain keys, patterns save 1.5–1.7x, as in the prototype. The tempo
keys already save 1.40x of that.

**df-pn with probes against the current best settings**
(`--eps 2.0 --vcf-or 4 --vcf-sib`, sets of idea 19, three runs in parallel;
geometric means, more than 1 is better):

| set | setting | nodes | time | total time |
|---|---|---|---|---|
| small (23) | `--patterns 256` | 1.25x fewer | 0.95x | 1.01x |
| small | `--pattern-max 52` | 1.14x | 0.82x | 0.73x |
| small | `--pattern-max 48` | 1.10x | 1.02x | 1.18x |
| small | `--pattern-max 44` | 1.06x | 1.07x | 1.17x |
| small | `--pattern-max 48 --pattern-ways 4` | 1.11x | 1.06x | 1.18x |
| medium (11) | `--patterns 512` | 0.90x | 0.62x | 0.54x |
| medium | `--patterns 512 --pattern-ways 8` | 1.00x | 0.64x | 0.63x |

Single positions range from 8x fewer nodes to 5x more; all results agree.

**Where the time goes** (same tree, a table that never hits): stone sets
+9 %, the second rule call at rule results +20 %, reading and writing the
table (a second cache miss per node) +34 %.

## Why it falls short there

* **Overlap.** Dead-stone normalization and tempo pooling merge many of the
  positions a pattern would cover, and tempo pooling also merges positions
  with *different* occupancy, which patterns cannot.
* **Table hits without sets.** A hit in the key table counts as "all
  stones", and one such result below a node that needs all its children
  makes that node's pattern exact. Dropping the key table removes this but
  loses its merging.
* **Crowded buckets.** All positions with the same occupied cells share one
  bucket, while the key table spreads them over the whole table.
* **The gain sits deep.** Restricting the table to fewer than 48 stones
  removes nearly all hits: patterns match mostly in the cheap endgame
  positions, where a hit saves little.

## Not done

* Patterns over the *normalized* position in one table (tempo-pooled
  occupancy as key, stone sets over the live stones). That could combine
  both effects (at best about 1.5x nodes over the current table), but the
  per-node cost would still eat most of it.
