# Idea 35 — A draw for X: "O cannot win" from the opening

Status: **open (loop running since 2026-12-04).** Goal: prove that X, the
first player, does not lose Connect Four 3D, i.e. after some first move of X,
O cannot force a win.

## What is already known

* **No static draw rule for X exists in the known form** (idea 28, A). With
  O to move an odd number of cells is empty, so a follow-up (pairing)
  strategy of X leaves one cell unpaired. When O plays it, X must open a
  pair itself, and the zugzwang control passes to O. X can take it back
  only with an odd threat, and then the odd-threat rule already proves an
  X win.
* **Fixed answer tables for X fail** (idea 31, D–F and H): 80 tables lose
  in 5–8 O moves, and a CEGAR loop made no progress in 2,125 rounds.
* **Blind (height-profile) tables** (idea 34): on the full board even 4 O
  moves exceed the memory of the prototype.
* **"O cannot win" is not cheaper to prove than "X wins"** (ideas 11 and
  15): 0.9–1.1x at `0fc3484b79a1/a2`, 1.5x at 14 stones, 4.7x at
  `0fc3484b79ac`.

## Consequence: the cheapest draw proof is mostly a win proof

An X-win proof also proves "O cannot win". A draw proof for X therefore
uses X-win proofs wherever X wins, and needs real "O cannot win" searches
only where X holds but does not win. The line of idea 11 is the start of
such a proof tree. Every result in `results/line/log.txt` counts.

## Cost estimate from the opening

From the 9-stone node `0fc3484b7` back to the empty board, O moves at
stones 1, 3, 5 and 7. Every O reply must be covered (minus symmetry), while
X needs one move per X node.

* One 9-stone node costs about 16 × (2–7)·10¹¹ ≈ 10¹³ nodes.
* With all 16 replies per O node that is about 3·10⁴ such nodes, or
  10¹⁷ nodes: thousands of core-years at 4.4·10⁶ nodes/s.
* If bad O replies are cheap and only 3–5 per O node cost real work:
  about 10¹⁶ nodes, about 70 core-years.

Out of reach for 4 cores. Reaching it needs a change in the growth per
ply, not a constant factor.

## Plan of the loop

1. Keep the line proofs of idea 11 running. `results/line/progress.sh`
   logs nodes, root numbers and the root's X moves (see the correction
   below: there is no reliable progress signal besides the node count).
2. Look for ideas that change the growth per ply, and test each with a
   short, bounded measurement:
   * a draw rule for X with a "tempo reservoir": dead columns or dead
     top runs that absorb X's forced free moves (idea 1 tempo pooling,
     idea 28 A);
   * dual searches: inside "can O win?" a cheap X-win probe at X nodes,
     so the draw search costs min(win, draw) per node;
   * sharing settled entries between sibling proofs (`--share-in`).
3. Record every measurement here, positive or negative.

## Round 1 (2026-12-04): a draw rule with a "tempo reservoir"?

Thought experiment, no code. With O to move, X answers inside pairs
(claimeven) and keeps one lone cell. When O takes it, X makes a free move
into the bottom cell of some column. That flips the column: X then gets
the other layers there, and the new lone cell sits on top of that column.
O decides when, X decides where. With claimeven, O keeps the flat lines of
layers 0 and 2 (20 lines, idea 31 A). So such a rule can only fire late,
where the solver is fast anyway. It would be a constant factor at the
leaves, not a change in the growth per ply. Not built.

## Round 1: dual probes (`--dual N`, `--dual-mb M`)

In a "can O win?" search (`--attacker 1`), every new position first gets a
depth-first "can X win?" probe with N nodes on its own table. An X win
settles it as "O cannot win". Sound by definition. Off by default.

Also new: with `--log`, a logged win of the other side now seeds the table
as "no" for this attacker. An X win means O cannot win, and the other way
round. This is sound and changes nothing for the line runs, because the
log holds no O wins.

Measurements, one core, df-pn with probes, ε = 2, mobility. Total nodes
include the dual probes.

| position | X wins? | O wins? | O wins? + dual 256 | + dual 1024 | + dual 4096 |
|---|---|---|---|---|---|
| `0fc3484b79a1` | – | 6.8·10⁶ | 1.0·10⁷ (0 of 3,154 solved) | – | 2.2·10⁷ (565 of 3,454) |
| `0fc3484b79a2` | – | 5.7·10⁶ | 8.4·10⁶ (3 of 2,688) | – | 1.7·10⁷ (84 of 2,566) |
| `0fc3484b79ac` | 2.5·10⁸ | 3.1·10⁸ | – | 6.4·10⁸ (3,313 of 154,707) | – |

**Negative: 1.5–3x more nodes.** The df-pn part does not shrink: the dual
probes settle only nodes that the search settles cheaply anyway. With
these options "O cannot win" costs only 1.25x "X wins" at `0fc3484b79ac`
(idea 15 measured 4.7x with other settings).

## Round 2 (2026-12-04): literature, portfolios, a hedge rule

**Literature (web search).** Nothing new on Connect Four 3D; it is still
listed as open. Relevant methods:

* Expected Work Search (Randall et al., IJCAI 2024): picks moves by win
  rate *and* estimated proof size. That is the open problem of ideas 15
  and 21 (which X move has the cheapest proof); candidate for round 3.
* Breakthrough 6×6 (Björnsson et al., ICGA Journal 2026): tablebases,
  race patterns, parallel proof-number solvers and a neural-network job
  scheduler.
* Massively parallel PNS (Čížek, Balko, Schmid, 2025): scales to many
  CPUs, which does not help on 4 cores.

**Portfolios of seeds**, estimated from the 8-seed costs of idea 15: the
expected cost of racing k seeds on k cores is k · E[min of k].

| position | 1 seed | 2 seeds | 3 seeds |
|---|---|---|---|
| `0fc3484b79a1` | 15.8 M | 23.6 M | 30.1 M |
| `0fc3484b79a2` | 33.1 M | 25.5 M | 21.5 M |
| `c4518ec6050c7b73643b` | 15.4 M | 18.1 M | 21.9 M |

It helps only on the most heavy-tailed position (1.3–1.5x), and costs up
to 2x on the others. Not used.

**Hedge rule for the line.** The open replies 75–78 already ran to
6.6–7.0·10¹¹ nodes once (checkpoints lost), more than every proven reply
(1.8–5.9·10¹¹). If one of them is a draw, the X proof never ends there,
but "O cannot win" would. Rule: if an X proof passes 7·10¹¹ nodes without a result, a
"can O win?" run (`--attacker 1`) takes over that reply's core.
(The first version also asked for a falling count of open X moves; that
count does not exist, see the correction below.)

## Round 3 (2026-12-04, 20:35)

**Expected Work Search, not re-tested.** Its core, choosing the move by
win probability per expected proof work, was already measured here.
Idea 15 used learned initial proof numbers from a win-probability model
(AUC 0.83–0.85), and idea 21 predicted the cheapest proof. Neither made
df-pn cheaper. An oracle X policy would be worth 5–18x, but no
predictor came close.

**Progress of the line.** About 1.2·10¹⁰ nodes per hour and proof. No
result yet. (The "open X moves" first reported here were wrong; see the
correction below.)

**The biggest remaining lever is more compute, not a new trick.** Every
further core speeds the line (and with it the draw proof) up linearly.
`results/line/RUNNING.md` describes how to run the queued replies 7a–7f
on another computer.

## Round 4 (2026-12-04, 21:35), withdrawn: reading the root children

This section first claimed that X moves dropping out of the root report were
refuted and that reply 75 looked like "X cannot win". **Wrong, see the
correction below.** The report lists only the moves whose entry is in the
proof-number table at that moment. A move drops out when its entry is
replaced or collected (`--gc-above 0.8`). A refuted move would stay in the
list with pn = inf, and no report of the four runs ever showed one.

## Correction (2026-12-05, 03:52)

* The root report of df-pn (`children pn/dn`) shows only the root's X moves
  that currently have a table entry. Dropping out means replaced, not
  refuted. Refuted shows as pn = inf, proven as dn = inf. Across all
  reports of r5–r8 there is **no** inf, so no X move at any of the four
  roots has been refuted or proven yet.
* Root pn/dn change only when df-pn returns to the root, which with ε = 2
  happens rarely, so they stay the same for hours.
* So the only progress signal of a running proof is its node count.
  `progress.sh` now prints "X moves in table" and "refuted" separately.

## Per-move counters (2026-12-05)

The df-pn report now has a line `replies won/lost/all` per root X move. The
four line proofs were restarted from their checkpoints (seconds lost) to
get it. It counts the replies whose settled entry is in the proof-number
table *right now*. Entries are still replaced or collected, so the counts
can fall: r8's X move 7 showed 9 of 16 replies won at 05:30 and fewer than
2 at 06:29. A "lost" reply (a refuted root move) is still a hard signal; the
won counts are only a lower bound at that moment.

## Hedge started (2026-12-06, 14:47 UTC)

The four X proofs of the replies 75–78 passed the most expensive finished
reply (5.9·10¹¹ nodes) and approach the hedge point of 7·10¹¹ without a
result and without a refuted X move. Four hedge jobs at once would halve the
speed of every proof on the 4 cores, so the hedge runs one at a time as a fifth
job (`slots` = 5, smaller tables: `--pn-mb 1024 --tt-mb 512`):
`r8_attackerO` asks "can O win?" after reply 78, the reply with the weakest X
signal (root pn 3874, the largest of the four). A "false" there means X does
not lose after 78, whatever the X proof does.

The report now also prints the live search path (`path` line: column,
pn/dn and thresholds per depth). In all four X proofs the root numbers stay
fixed for many hours while the search works 1–3 plies deep; that is normal for
df-pn with ε = 2, not a stall.
