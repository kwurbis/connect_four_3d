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

## In the real solver (df-pn with the job rules)

Two options (off by default):

* `--rule-first 1|2 --rule-budget8 B`: before every df-pn probe, a
  restricted probe (every second attacker move by the follow-up (1) or
  greedy (2) rule, counted from the probe's root) with B/8 of the probe
  budget. Only a win is taken; a restricted search never stores a failure
  in the table, so proofs stay sound. Otherwise the normal probe runs.
* `--rule-order 3|4`: the rule move is only tried first (nothing left out).

12-stone siblings `0fc3484b79aX` (a1, a3, a4, a7, a9, ab, ac, ad, af),
seeds 0/1/2, job rules, 64 MB tables (`run-real.sh`, raw data
`real-solver.txt`):

| variant | work, geo-mean vs off | work, total vs off | spread max/min over seeds |
|---|---|---|---|
| off | 1.00x | 1.00x | 2.7x |
| rule-first follow, ¼ budget | 1.10x | **0.89x** | 2.1x |
| rule-first follow, full budget | 1.43x | 1.25x | 1.9x |
| rule-first greedy, ¼ budget | 1.10x | 1.05x | 2.2x |
| rule-order follow | 2.88x | 3.03x | 2.4x |
| rule-order greedy | 2.54x | 2.94x | 2.3x |

Only ~10 % of the restricted probes prove a win: the real solver's
knowledge rules and table already find the easy wins that carried the gain
in the plain test solver. Per position, rule-first follow (¼ budget) saved
a third on a1 and ac (0.67x) and cost 0–60 % more on the other seven.
Using the rule only as move ordering is clearly worse (2.5–3x): the
solver's own ordering is much better than either fixed rule.

**Verdict:** the restriction does lower the spread (by ~25 %), as hoped,
but in the real solver it does not pay for itself on average. Kept as an
option; not for the jobs.

## Mixing restricted and free moves (more variants)

New restriction modes for the restricted first attempt (`--rule-first`):
5 / 6 / 7 keep only the solver's own best 1 / 2 / 3 attacker moves (its
usual move ordering), `--rule-period p` restricts every p-th attacker move
(1 = every one), `--rule-min n` only from n stones on. Same 9 positions × 3
seeds (`run-real3.sh`, raw data `real-solver-variants.txt`):

| variant (restricted attempt, then the normal probe) | work geo-mean | work total | spread |
|---|---|---|---|
| off | 1.00x | 1.00x | 2.7x |
| **top2-all**: every X move, solver's best 2 | **0.82x** | 0.95x | 1.9x |
| top2-half: every second X move, best 2 | 0.98x | 0.84x | 2.0x |
| top1-half: every second X move, best 1 | 0.98x | 0.87x | 1.9x |
| top1-all: every X move, best 1 | 1.00x | 0.93x | 3.0x |
| follow-up rule, every second X move, from 30 stones | 1.10x | 1.02x | 2.0x |
| follow-up rule, every third X move | 1.19x | 1.20x | 2.2x |

The solver's own best moves restrict better than any fixed rule. Budgets of
⅛, ¼ and ½ of the probe gave *identical* runs: the solver checks its node
limit only every 1,024 nodes, so any limit below that is effectively 1,024.

**Validation on 15 independent positions** (random no-blunder games after
`0fc3484b7` to 16–20 stones, X wins, `examples/posgen.rs`,
`validation-positions.txt`, `real-solver-validation.txt`), 3 seeds:
top2-all costs 0.87x (geometric mean; 0.69x in total), better on 7 of 15
positions, range 0.23x–1.53x; the spread over seeds is *not* lower there
(3.7x vs 3.9x).

Over all 24 positions: **top2-all 0.85x** (better on 14 of 24). A
2-core portfolio (both settings in parallel, first result wins) would take
0.73x of the wall time, but costs 1.45x the core time.

**Verdict:** a modest, real but noisy gain of ~15 % on average; the hoped-for
variance reduction did not hold up on independent positions. Worth turning
on for new jobs (`--rule-first 6 --rule-period 1 --rule-budget8 2`), not
worth restarting running ones.

### Round 3: budget and a ladder (24 positions × 3 seeds)

Restricted attempts now honour their node limit exactly (before, any limit
below 1,024 acted as 1,024). `--rule-ladder` tries the best 1, then the best
2 moves, then the free probe. Raw data: `real-solver-round3.txt`.

| restricted attempt | geo-mean | better on | total | spread (off: 3.3x) |
|---|---|---|---|---|
| best 2, 128 nodes | 0.93x | 10/24 | 0.79x | 2.8x |
| best 2, 512 nodes | 0.89x | 13/24 | 0.80x | 2.8x |
| best 2, ~1,024 nodes (round 2) | **0.85x** | 14/24 | 0.84x | 3.0x |
| best 2, 2,048 nodes | 0.87x | 12/24 | **0.73x** | 2.8x |
| ladder best 1 → best 2, 256 nodes each | 0.92x | 13/24 | 0.83x | 2.8x |

On the 8 largest positions (≥ 5·10⁷ nodes) the ~1,024-node variant gives
0.80x (better on 6 of 8, range 0.23x–1.32x).

**Overall verdict on mixing restricted and free moves:** the gain plateaus
at ~12–15 % less work on average (20–27 % in total work, which is dominated
by the large positions), and the spread over seeds drops only ~10–15 %.
Recommended setting for new jobs: `--rule-first 6 --rule-period 1
--rule-budget8 8` (best 2 moves at every attacker move, one probe budget).
It does not change the growth of the proof per move.
