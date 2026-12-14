# Idea 42: cycle-count model of an FPGA search engine (and a one-sided Bloom table)

Question: would an FPGA with fast, large memory speed up the proof? The
smart parts of the solver (df-pn, knowledge rules, big table) do not map to
a circuit, but the simple endgame search of idea 38 does: immediate win,
forced block, never below an opponent threat, fixed column order, all pure
bit logic. `examples/fpga.rs` writes that search the way a circuit would run
it, as a state machine with an explicit stack and one step per clock cycle,
and counts the steps:

* **ENTER**: evaluate a node (wins and threats over all 76 lines, legal
  moves) and descend into the first child, or find that it is terminal;
* **RETURN**: hand a result to the parent, which cuts off or descends into
  its next child.

Optionally each engine has a small exact table (on-chip block RAM), a large
one (HBM), or an exact table for X wins plus a Bloom filter for non-wins.
Positions come from random no-blunder games after `0fc3484b7` (X to move,
nothing immediate; real solver needs ≥ 200 nodes, except at 52/56), and
every engine result is checked against the real solver (probe settings of
the proof jobs, 64 MB table).

## Steps per node

2.00 steps per node in the plain form; 1.48–1.77 when a terminal child is
evaluated in its parent's step (needs a second copy of the threat logic).
The stack never exceeded 28 frames. So one engine does ~1 node per 1.6
cycles once a few independent searches are interleaved to hide the
pipeline and table latency.

## Engine nodes per real-solver node

`fpga 0fc3484b7 30 7 1000000000 200 …` (ratio of the sums; geometric mean in
brackets). `T` = exact table with 2^T entries (~12 bytes each), `11b19` =
2^11 exact entries for X wins + a Bloom filter of 2^19 bits (64 KB) for
non-wins.

| stones | no table | 2^13 (~98 KB) | 11b19 (~90 KB) | 2^16 (~786 KB) | 2^22 (~50 MB) |
|---|---|---|---|---|---|
| 56 (all positions) | 13x (6x) | 9x (6x) | | 9x (6x) | |
| 52 (all positions) | 123x (35x) | 33x (22x) | | 33x (22x) | |
| 48 | 80x (40x) | 7.9x (6.7x) | 7.4x (6.5x) | 7.7x (6.6x) | 7.7x (6.6x) |
| 44 | 1,280x (150x) | 30x (12x) | 18x (11x) | 18x (10x) | 17x (10x) |
| 40 | 33,700x (2,100x) | 1,480x (100x) | 4,840x (82x) | 4,610x (56x) | 247x (37x) |
| 36 | | 7,270x (6,200x), 3 of 20 over 3·10⁸ | | | 597x (469x) |

(48–36: an earlier smaller run, seed 3, 12–15 positions, gave the same
picture: at 44 stones 2,310x without and 49x with a 2^16 table.) The sums
at 40 are dominated by single positions, so the geometric means are the
better guide there.

Findings:

* **A tiny table removes most of the gap of idea 38.** 8,000 entries per
  engine bring the simple search from 1,280x to 30x the real solver at 44
  stones; 65,000 entries to 18x; more memory adds almost nothing (17x with
  4 million). The 41–2,800x of idea 38 were mostly the missing table, not
  the missing rules.
* **Far from the end it stays hopeless**: at 40 stones 37–100x (geometric
  mean) and at 36 stones ~500x even with 4 million entries.
* **One-sided Bloom table.** Storing X wins exactly and non-wins in a Bloom
  filter is sound for win proofs (a false "not a win" only makes X skip a
  move; it can never prove a false win), and symmetric for "O cannot win".
  With slightly less memory than the 2^13 exact table it matches the 2^16
  exact table (44 stones: 18x vs 30x). The price: it is incomplete. At 40
  stones 1–2 of 30 wins were missed (the program checks that no false win
  ever appears; none did). The variants 12b19 and 10b20 behave the same
  (44: 17.6x, 19.6x; 40: 75x, 71x geometric mean).

## What a board would deliver (estimate, not measured)

Assumptions for a large data-centre FPGA (~1.3 M LUTs, ~40 MB on-chip RAM,
8 GB HBM): an engine costs ~2–4 k LUTs plus ~90 KB of table, so 200–300
engines at 200–250 MHz, one step per cycle with 2–4 interleaved searches
each: **~2.5·10¹⁰ engine nodes/s** (range 10¹⁰–5·10¹⁰). A CPU core does ~5·10⁶
real nodes/s (idea 41).

| offload from | engine/real (2^13 or Bloom) | worth in CPU cores |
|---|---|---|
| 48 stones | 7.4–7.9x | ~650 |
| 44 stones | 18–30x | ~170–270 |
| 40 stones | 37–100x geo., 250–5,000x sums | ~3–20 at best |

A shared table in HBM does not change this: 2.5·10¹⁰ probes/s × 32 bytes
is more than the ~460 GB/s HBM gives, and at 40 stones even 4 million
entries leave 37x (geometric mean).

Ideal overall gain with the cut at 44 stones (94 % of the probe work lies at
≥ 44 stones, idea 37): with 4 host cores ~16x (the Amdahl limit: the 6 %
above 44 stones remain on the host), with a 32-core host ~6–9x on top of
the 32 cores.

## The catch

These numbers need **500–1,000 positions in flight at once** to keep the
engines busy. The solver's depth-first probes hand over one leaf at a time
and need its answer before going on; ten proof jobs would keep ~1 % of the
board busy (worth a few CPU cores). The FPGA only pays off after rebuilding
the search into a batched, asynchronous one (as for the GPU, idea 38),
plus the hardware design itself. This repository has no FPGA to test on.

## Verdict

An FPGA is a better fit than a GPU for the endgame search (independent
engines, no lock-step), and the model shows the decisive design choice is a
small on-chip table per engine, ideally exact for wins plus a Bloom filter
for non-wins. Worth ~170–270 CPU cores for positions with ≥ 44 stones, so
up to ~6–9x on top of a 32-core PC, but only after a batched rebuild of the
search; it does nothing for the growth of the proof per move higher up.

For the CPU solver the Bloom filter is not recommended: more table room
buys almost nothing there (ideas 39, 41), the real pressure is on df-pn
entries with proof numbers (which a filter cannot hold), and "not a win"
results would become unreliable.
