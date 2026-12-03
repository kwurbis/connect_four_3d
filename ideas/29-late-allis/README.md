# Idea 29 — Allis' rules only where they pay

Status: **negative.** Allis' rules rarely settle the expensive nodes.
Calling them late costs more time than it saves, and even a free call
everywhere would save only 5–10 % of the nodes.

## Why

Allis' rules are strong on the small boards of the game family (idea 28,
C2: a third of the early O wins). In the main solver one call costs
6–66 µs, about a thousand nodes. Called at every node, they saved 5–10 %
of the nodes but cost 2–3x the time (idea 9, idea 28 C2). Two ways out
were proposed:

1. make a call cheaper (carry the cover from move to move);
2. call the rules only where a large subtree is at stake.

Here 2 is built and measured. Its result also bounds what 1 could gain.

## The rule: late Allis calls (`Config::late_allis`, `--late-allis <n>`)

Once a node has spent more than n nodes on its children without a result,
the solver tries Allis' rules on it once, before the next child:

* X to move, attacker X: `allis::defender_holds` ("X cannot win");
* X to move, attacker O: `allis::controller_wins` ("O wins", idea 28);
* O to move: `allis::odd_threat_holds` ("X wins").

A call only follows at least n nodes of work, so its cost is bounded by
(cost of a call) / n. If it fires, the remaining children are skipped.
Off with the pattern table (its stones would be wrong). Sound because the
rules are (tests `allis_refutations_are_sound`, `allis_o_is_sound`);
`late_allis_changes_no_value` checks unchanged values for both attackers
on 300 positions (147,270 nodes settled late).

## Benchmark (`bench_late.rs`)

40 random positions per stone count, all other rules on (column pairs
included), fresh 64 MB table per position:

| stones | attacker | threshold n | calls | hits | nodes saved | time |
|---|---|---|---|---|---|---|
| 36 | X / O | 1,000 | 224 / 359 | 0 / 13 | 0 / 1 % | ±7 % (noise) |
| 32 | X | 1,000 | 4,056 | 62 (1.5 %) | 0.2 % | 1.09x slower |
| 32 | O | 1,000 | 4,694 | 103 (2.2 %) | 0.3 % | 1.11x slower |
| 32 | X / O | 10,000 | 387 / 447 | 0 / 0 | 0 % | ±5 % (noise) |
| 28 | X | 300 | 196,341 | 5,359 (2.7 %) | 2.6 % | 1.12x slower |
| 28 | X | 10,000 | 6,006 | 99 (1.6 %) | 0.9 % | 1.03x slower |
| 28 | O | 300 | 177,516 | 6,651 (3.7 %) | 2.4 % | 1.10x slower |
| 28 | O | 10,000 | 5,381 | 58 (1.1 %) | 0.5 % | 1.02x slower |

(The ring searches of idea 27 ran on three of the four cores at the same
time, so times carry a few per cent of noise.)

## What it shows

* The nodes that cost a lot are exactly those that Allis' rules cannot
  settle: at nodes that already spent 10,000 nodes, at most 1–2 % of the
  calls hit. Where the rules fire, the subtree is small anyway.
* So making a call cheaper (way 1) cannot help much either: even a free
  call at every node saves only the 5–10 % of nodes measured in idea 9 and
  idea 28 (C2). Way 1 is not worth building.
* The gap is not the cost of the rules but their reach: on the full board
  a cover of all X groups exists only late (from about 40 stones on).

`--late-allis` stays off.
