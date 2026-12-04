# Idea 17 — Funnels: can X force the game into a small set of positions?

Question: is there an X strategy that funnels all of O's choices into a
small set of middle-game positions, which could then be solved (or looked
up) one by one?

## A. How much does an actual proof funnel?

`c43d dfpn <pos> --proof-levels` walks the proof stored in the table level
by level and counts, per stone count, the distinct positions and the number
of move sequences from the root that reach them.

Proof of `0fc3484b79ac` (12 stones), df-pn proof nodes:

| stones | positions | sequences | sequences / position |
|---|---|---|---|
| 12–17 | 1 each | 1 | 1.00 (a forced line) |
| 18–23 | 5–48 | 5–48 | 1.00–1.06 |
| 24–31 | 93–403 | 105–558 | 1.1–1.4 |
| 32–37 | 428–2,231 | 777–4,923 | 1.6–2.5 |
| 38–42 | 448–2,887 | 1,510–7,633 | 2.6–3.4 |
| 43–45 | 3–161 | 43–592 | 3.7–14 |

The counts by table key and by exact position are identical: the key
normalization merges nothing here, all merging is move-order transposition.
**In the middle game every O sequence leads to its own position**; proofs
converge only deep in the endgame, and only by factors of 2–4.

## B. How narrow a funnel can forcing give?

`cargo run --release --example funnel -- <depth> [start] [leaves.txt]`:
minimum over X strategies of the number of O move sequences reaching a given
depth (X nodes: minimum over X's moves; O nodes: sum over O's replies;
forced replies count once; an immediate X win counts 0; lines in which O
wins are excluded). Positions are merged by the normalized symmetric key.

| depth | funnel count | without forcing (16^#O moves) | factor | positions searched | time |
|---|---|---|---|---|---|
| 4 | 256 | 256 | 1 | 361 | 0 s |
| 6 | 496 | 4,096 | 8 | 22,707 | 0.1 s |
| 8 | 4,147 | 65,536 | 16 | 863,964 | 3.4 s |
| 10 | 6,634 | 1,048,576 | **158** | 22.2 M | 105 s |

A principal line of the depth-10 funnel (X's funnel move, O's widest reply,
`!` = forced): `0531c469!d!2`. Forcing is the funnel: X keeps making threats
so that O's replies are forced. If such a strategy were winning, the
10-stone frontier would hold at most 6,634 positions — at ~5·10¹⁰ nodes each
(the 10-stone proof of idea 11) about 3·10¹⁴ for the game, 10–100x less than
the estimate along the current line. The open question is whether the
funnel keeps X winning: it only minimizes O's options.

### Does the funnel keep X winning? (sampled: apparently not)

* **Depth 10 from the empty board:** 12 random leaves of the funnel
  strategy, df-pn with 2·10⁸ nodes each: all unresolved (`sample10_result.txt`).
  Inconclusive — 10-stone positions need ~10¹¹ nodes.
* **From the 6-stone line position `0fc348` to depth 12:** the funnel
  needs only 284 positions at 12 stones (against 4,096 with O's three free
  moves unforced; principal line `750001`). 10 random leaves, df-pn with
  2·10⁹ nodes each: **none proven** (`sample12_result.txt`). On the main
  line, about 12 of O's 16 replies at the same depth were proven within
  roughly that budget (1.4·10⁶ to 2·10⁹ nodes; the rest up to 3.5·10¹⁰).

The funnel's positions are much harder for X, or not wins at all: forcing
moves spend X's threats to restrict O, and a threat that O can simply
block is gone. **Narrowing the tree by forcing alone does not work**; a
useful funnel would have to choose only forcing moves that keep the win,
and checking that is as expensive as the proof it is meant to shorten.

What remains plausible:

* The funnel count is a multi-ply version of df-pn's mobility
  initialization (O's replies one ply ahead). As an initial proof number
  near the opening it would bias df-pn toward forcing lines without
  committing to them — a candidate portfolio member, not tested yet.
* Convergence (part A) is negligible in the middle game, so lookup tables
  of middle-game positions cannot replace the search there: the positions a
  proof needs are nearly all distinct.
