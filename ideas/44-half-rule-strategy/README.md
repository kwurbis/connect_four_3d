# Idea 44: two-part X strategy (every second X move by a fixed rule)

Suggestion: let a fixed rule choose every second X move and the search only
the others. That is **sound**: a restricted X strategy that wins (or that
O cannot beat) is a proof for the real game, for "X wins" and equally for
"X ≥ draw". It can only lose proofs, never create false ones. Hoped-for
gains: fewer X choices → less work and less run-to-run variance.

`examples/halfrule.rs`: plain search of idea 38 (immediate win, forced
block, never below an opponent threat) with an exact 2^20 table whose key
includes the rule state (so each mode is an exact, path-independent
restricted game). Rules (forced blocks always first):

* **follow**: play directly on top of O's last stone (as in Allis' claimeven),
  else greedy;
* **greedy**: maximise Σ 4^own (lines free of O) + 2·4^opp (lines free of X).

`-odd` = rule on X's 2nd, 4th, … move (the search keeps the first choice),
`-even` = rule on the 1st, 3rd, … move. Positions: random no-blunder games
after `0fc3484b7` that X wins (real solver); 6 random column orders
("seeds") each (4 at 36 stones). Spread = max/min nodes over the orders,
compared with the full search **on the same positions**; "try-first" =
total cost of "restricted search first, full search if it fails" over all
positions, relative to the full search. Raw output: `results.txt`.

| stones | mode | wins kept | nodes where kept | spread rule / full | try-first cost |
|---|---|---|---|---|---|
| 44 | follow-odd | 28/30 | 0.52x | 63 / 115 | **0.36x** |
| 44 | greedy-odd | 28/30 | 0.48x | 44 / 116 | **0.39x** |
| 44 | follow-even | 26/30 | 0.09x | 3.4 / 127 | 0.67x |
| 44 | greedy-even | 27/30 | 0.10x | 3.1 / 119 | 0.67x |
| 40 | follow-odd | 22/30 | 0.27x | 638 / 1,321 | **0.52x** |
| 40 | greedy-odd | 21/30 | 0.25x | 998 / 1,712 | 0.89x |
| 40 | follow-even | 15/30 | 0.05x | 18 / 482 | 0.92x |
| 40 | greedy-even | 14/30 | 0.05x | 12 / 635 | 0.93x |
| 36 | follow-odd | 12/18 | 0.13x | 133 / 223 | **0.36x** |
| 36 | greedy-odd | 14/18 | 0.16x | 109 / 136 | 0.45x |
| 36 | follow-even | 10/18 | 0.01x | 16 / 287 | 0.68x |
| 36 | greedy-even | 9/18 | 0.01x | 9 / 464 | 0.75x |

(36 stones: 20 positions, 2 over the node limit in the full search.)

## Findings

* **Variance.** With the rule on the *first* X move the spread almost
  vanishes (3–18x instead of 120–480x), but mostly because X no longer
  chooses at the root, where a bad first try costs a whole disproof. In
  the proof jobs the first X move is free, so the relevant rows are `-odd`:
  there the spread roughly halves.
* **Work.** Where a restricted proof exists it is 2–100x cheaper, and the
  saving grows with the distance to the end (`-odd`: 0.52x at 44 stones,
  0.13–0.16x at 36).
* **Lost proofs.** The rule fails more often further from the end (`-odd`:
  7 % lost at 44 stones, ~25–30 % at 40/36; `-even`: up to 50 %), and it
  fails mostly on the *hard* positions, which carry most of the work.
* **Net.** As a first attempt with fallback, the follow-up rule on every
  second X move costs 0.36–0.52x of the full search at all three depths,
  i.e. about **2–3x faster** in this test solver; the greedy rule is less
  stable (0.39–0.89x).

## Caveats and next step

This is the plain test solver, not df-pn with the knowledge rules, whose
own move ordering already captures part of what a fixed rule gives. At the
10-stone job positions there would be ~13 rule moves on every line, and the
loss rate grows with that; a fixed rule all the way down is unlikely to
survive. The natural form for the real solver is a **cheap first attempt
inside the probes** (restricted search below some stone count, full search
if it fails), or the rule as a strong move-ordering hint instead of a hard
restriction. Worth measuring in the real solver next.
