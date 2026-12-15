# 50 Root split: one core per X move

**Question.** Racing several seeds of the same proof (idea 45) gives some
speed-up per extra core. Is it better to give each core one of X's best
moves at the root instead, and stop as soon as one of them is proven?

**Short answer.** Yes. At equal cores the split beats seed racing by about
10–15 %, and the best mix is the normal run plus one or two split members:

| Members (each one core) | Cores | Geo mean | Total |
|---|---|---|---|
| 1 run (seed 0) | 1 | 0.61 | 0.74 |
| race seeds 0, 1 | 2 | 0.57 | 0.69 |
| split: X moves 1, 2 | 2 | 0.50 | 0.64 |
| **seed 0 + X move 2** | 2 | **0.47** | **0.61** |
| race seeds 0–2 | 3 | 0.49 | 0.61 |
| split: X moves 1–3 | 3 | 0.43 | 0.52 |
| seeds 0, 1 + X move 2 | 3 | 0.45 | 0.57 |
| **seed 0 + X moves 2, 3** | 3 | **0.43** | **0.54** |
| race seeds 0–3 | 4 | 0.48 | 0.57 |
| split: X moves 1–4 | 4 | 0.42 | 0.52 |
| seeds 0, 1 + X moves 2, 3 | 4 | 0.42 | 0.52 |
| seeds 0–2 + X move 2 | 4 | 0.43 | 0.52 |
| seed 0 + X moves 2–4 | 4 | 0.42 | 0.54 |

Nodes until the first member finishes, relative to the mean LDS run (seeds
0–2) of the same position; 24 test positions (12 stones, X to move, the
same set as idea 45). All runs use LDS (`--rule-first 8 --rule-disc 2
--rule-ddepth 3`). Against the mean plain run (no LDS), multiply by about
0.74 for the geo mean and 0.62 for the total (e.g. "seed 0 + X moves
2, 3": 0.32 geo, 0.34 total).

## Method

* `examples/rootorder.rs` prints X's candidate moves in the solver's own
  order (move score, ties by cell): `root-order.txt`.
* For each position the top 4 moves were proven *alone*: the solver runs on
  "position + move" (O to move, X attacker), seed 0, with a node cap of 2×
  the full LDS seed-0 run of that position (`run.sh`, `results.txt`).
* A member that proves its move a win ends the race (X to move: one winning
  move proves the position). A member that refutes its move only stops itself.
* A position where no split member wins within the cap counts at the cap
  (2× the seed-0 run); this happened once (`…7e765c930cb0`).
* Racing values come from the 4 seeds of idea 45 (`rf/res21.txt` added
  seed 3).

## Findings

1. **The best move is often not the cheapest to prove.** Of X's top 4
   moves, move 1 won within the cap in 21 of 24 positions, move 2 in 14,
   move 3 in 15, move 4 in 10. Counting costs within 5 % as equal (and
   crediting the higher-ranked move), the cheapest proof came from move 1
   in 10 positions, move 2 in 8, move 3 in 4, move 4 in 1, none in 1.
   Equal costs are common: the top moves are nearly all threats (score
   ≥ 1000), and two threats that force the same O blocks reach the same
   position in either order (e.g. `…79a1`, `…79ad`, `…79af`: moves 1 and 3
   cost the same to within 0.5 %).
   *Can duplicate members be spotted in advance?* `rootorder` now also
   marks moves that commute with an earlier one (both single threats; either
   order with its forced block gives the same position, `commute.txt`).
   Nearly all top threats commute, and among commuting pairs where both
   members won, 11 had equal costs (within 5 %) and 14 did not (up to
   1,600×). Commuting does not predict a duplicate proof, so it is no
   filter for members.
2. **Proving one move alone can be much cheaper than the full run, even for
   move 1.** `…79a4`: move 1 alone 3.1·10⁷ nodes, full run 1.1·10⁸. The full
   run spends effort on the other moves while move 1's proof numbers are
   high. Big split wins: `…75119c02fd` (move 3: 3.8·10⁷ vs 1.4·10⁸),
   `…79a7` (8.0·10⁷ vs 1.7·10⁸), `…7a9d23cb80a8` (1.8·10⁷ vs 6.0·10⁷),
   `…7830aea88d` (3.1·10⁶ vs 3.2·10⁷).
3. **A pure split can miss.** In `…7e765c930cb0` move 1 loses after 13
   nodes and moves 2–4 were not proven within the cap; the full run needs
   1.1·10⁶. The normal run as one member is the safety net: "seed 0 + moves
   2, 3" is as fast as the pure split and never worse than the run itself.
4. **Seed 0 is the best single run.** The noisy seeds multiply move scores
   by a random factor in [0.5, 1.5). That makes the order worse:

   | | geo | total | seed 0 faster on |
   |---|---|---|---|
   | seed 0 / seed 1 | 0.53 | 0.63 | 16 of 24 |
   | seed 0 / seed 2 | 0.74 | 0.68 | 15 of 24 |
   | seed 0 / seed 3 | 0.68 | 0.69 | 17 of 24 |

   So a seed race pays for its diversity with weaker members; split members
   are diverse *and* keep the good order. The 4th seed added almost nothing
   (race 0–2: 0.49, race 0–3: 0.48).

## Other kinds of diversity

Instead of noisy seeds, a portfolio can mix *different settings*, all at seed
0 (the variants of ideas 45, 48 and 49 that were run on all 24 positions,
`portfolios.txt`). Averaged over all choices of partner settings (no
cherry-picking):

| Members | Cores | All 24: geo / total | 8 largest: geo / total |
|---|---|---|---|
| dds3 seed 0 | 1 | 0.61 / 0.74 | 0.57 / 0.73 |
| + 1 other setting | 2 | 0.48 / 0.70 | 0.54 / 0.70 |
| + X move 2 | 2 | 0.47 / 0.61 | 0.44 / 0.62 |
| + 2 other settings | 3 | 0.44 / 0.68 | 0.52 / 0.68 |
| + X moves 2, 3 | 3 | 0.43 / 0.54 | 0.38 / 0.54 |
| + X move 2 + 1 other setting | 3 | 0.38 / 0.58 | 0.42 / 0.60 |
| race seeds 0–3 | 4 | 0.48 / 0.57 | 0.45 / 0.57 |
| + X moves 2–4 | 4 | 0.42 / 0.54 | 0.38 / 0.54 |
| + X move 2 + 2 other settings | 4 | 0.35 / 0.56 | 0.40 / 0.58 |

Different settings help the small and middle positions (best geo mean),
split members help the large ones (best totals, best on the 8 largest). The
proof jobs are far larger than any test position, so split members come
first. Several single settings are better than dds3 *at seed 0* in the geo
mean (dds5 with alt-killer 0.47, dds3 with alt-killer 0.49), but worse in
the total and over seeds 1–2 (idea 45 chose dds3 on all three seeds).

## What it means for the proof jobs

* **Racing costs core time.** "Seed 0 + moves 2, 3" needs 3 × 0.43 = 1.3
  core-units against 0.61 for one run. It pays only when there are more
  cores than open positions. With 10 open replies (idea 11) and 16 cores,
  the extra 6 cores should go to split members; with fewer cores than
  replies, one run per reply is best.
* **Scheduler support.** A split member is a queue entry named `NAME.mC`
  on "reply + C". `results/line/scheduler.sh` now stops every job on a
  position that a logged X win of one of its moves decides, and stops a
  split member once its parent is decided. `results/line/check10.py` already
  accepts a reply verified "through one verified X move after it".
* **0fc3484b7a** has a forced X move (O threatens, X must play column 9),
  so a split at its root has nothing to choose; split it one move later, or
  run it alone.

Orders at the open replies (`rootorder`, X to move):

```
0fc3484b75 450c782e3f16adb9    0fc3484b7b 4560c7812de9a3fb
0fc3484b76 460c781d3f259eba    0fc3484b7c 45670812dec9a3bf
0fc3484b77 4560c812de9a3f7b    0fc3484b7d 4650c78d2e3f1ab9
0fc3484b78 564870c12de3f9ab    0fc3484b7e 4560c781d3f29bea
0fc3484b7a 9 (forced)          0fc3484b7f 45608c712def9a3b
```

## Caveats

* 24 positions of 12 stones with up to 3·10⁸ nodes per run; the open replies
  have 10 stones and need about 10¹² nodes or more. Whether the move order
  is as good near the root of those, and whether "move 2 is often as good as
  move 1" holds there, is not measured.
* Split members ran with seed 0 only, the seed races include the weaker
  noisy seeds; part of the split's advantage is just "no noise".
* The cap (2× the seed-0 run) hides how long a slow split member would run;
  it never decides a race except in the one position counted at the cap.

## Files

* `run.sh`: one split member (position, move, cap).
* `results.txt`: 96 split runs (position, move, result, nodes, cap).
* `root-order.txt`: X's moves in order with their scores.
* `examples/rootorder.rs`: prints the order.
* `portfolios.py`, `portfolios.txt`: portfolios of seeds, settings and split
  members (reads the scratch result files of ideas 45, 48, 49 and this one).
