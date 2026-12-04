# Idea 11 — Solving backwards along a line

Goal: find out how fast proofs grow toward the opening by proving earlier and
earlier prefixes of one game, and push as far toward the empty board as the
growth allows.

Tools: the job-level proof-number driver (`src/driver.rs`, `c43d driver`)
with the full rule set, and a cumulative log of proven positions
(`results/line/log.txt`). The log is re-read on start and seeded into the
transposition table, so later runs reuse every earlier result.

```
R="--pairing --oddthreat --oddthreat2 --xae --aftereven --twothreats --table tempo --etc 40"
c43d driver <prefix> $R --tt-mb 6144 --threads 3 --guided --expand-after 268435456 --log results/line/log.txt
```

## Soundness first

A proof of an opening position rests on billions of rule applications and
table lookups. Before trusting any result, a differential stress test
(`stress.rs`) compares, on random positions with 36–47 stones and for both
attackers:

* full rules + tempo-pooled table
* plain search with plain exact keys
* the parallel (ABDADA) solver on a shared table

**It found a real bug.** The tempo-pooled key was not injective: a column
whose dead top run sat above an empty live cell was encoded with an
occupancy gap. Details in `ideas/01-dead-cell-normalization`. Earlier line
results computed with that key were discarded (`results/line/old_unsound/`)
and every line result below was recomputed with the fixed key.

Results with the fixed key (`stress_100k.txt`, `stress_parallel_20k.txt`):
100,000 positions with full rules + tempo key vs plain search, then 20,000
more that also check the parallel solver on 5,000 of them. No mismatch.
New unit tests: `ntt::tempo_tests::tempo_key_injective` and
`tempo_gap_regression`.

## The line

Line `0fc3484b79a94465` (16 moves, a fast game, not optimal play). Its
first nine moves are the line of Romen's cluster run (43 days on 28 cores,
4.1·10¹⁴ positions): he proved 12 of Black's 16 replies at the 9-stone
node `0fc3484b7` and left 4 open. Columns
`c = x + 4y`; X makes moves 1, 3, 5, …

| prefix (stones) | result | effort (nodes) | time | note |
|---|---|---|---|---|
| `0fc3484b79a944` (14) | X wins | 1.8·10⁹ | 7.5 min (3 threads) | includes the 16-stone subtree |
| `0fc3484b79a9` (12) | X wins | trivial | 0 s | X's 13th move threatens; O's reply is forced into the 14-stone position |
| `0fc3484b79` (10) | **X wins** | 5.0·10¹⁰ (successful proofs) | see below | X's 11th move (column a) is forced, blocking O's threat at (a,0); O then has 16 replies at move 12, all proven |

**The 10-stone position is an X win.** The depth-first driver proved 11 of
O's 16 replies at move 12 in about 5 hours, then got stuck on the other five.
df-pn (idea 14) proved four of them in 7–112 minutes each (7.4·10⁸ to
1.3·10¹⁰ nodes). The last one, `0fc3484b79a8`, resisted every whole-position
df-pn setting: four portfolio runs spent about 1.5·10¹¹ nodes without a
proof. Their root children showed that X's 13th moves 4, 5 and 6 were the
hardest to refute. A dedicated run on X's move 4 (`0fc3484b79a84`, the move
that also wins in most sibling positions) proved it in 3.5·10¹⁰ nodes
(including a restart from its checkpoint onto the faster binary of idea 16).
With all 16 replies proven, `0fc3484b79a` (O to move) and hence the
10-stone position are X wins; the log records the derived entries.

**Forced moves on the line.** At 5 stones X threatens (8,0), so O's 6th
move is forced; at 8 stones O threatens (7,0), so X's 9th move is forced; at
10 stones X's 11th move is forced. From the 4-stone position, O makes real
choices only at moves 8, 10 and 12.

**Independent check of the 14-stone result** (`verify14_plain.txt`): plain
exact keys (no tempo pooling, no dead-stone normalization) and only the basic
pairing and odd-threat rules also give X wins (3.3·10⁹ nodes, 24 min).

**The replies at move 12 differ a lot in cost.** One of them
(`0fc3484b79a2`) is proven by plain single-threaded search in 2.8·10⁷ nodes,
using X's move in column 5 (`ideas/10-proof-shape/xchoice_0fc3484b79a2.txt`:
columns 5 and 6 win cheaply, 1, d, e and 0 stay unresolved after 4·10⁸ nodes
each). Others take more than 3·10⁸ nodes single-threaded.

## Driver improvements made along the way

* **Seeding the table from the log.** Before this, solver jobs re-proved
  positions the log already knew, because the log was only consulted for DAG
  nodes.
* **`--expand-moves N`**: nodes with fewer than N stones are expanded at
  once, with no wasted solver jobs at the top of the tree.
* **Job-level parallelism.** In-node parallel search (ABDADA) on one job
  scaled badly: 3 threads gave a 1.65x speed-up and searched 1.7x more
  nodes. The driver now runs `threads` workers. Each solves one leaf at a
  time with a single-threaded solver on the shared table, and as soon as a
  worker finishes it gets the next most-proving leaf (a leaf with a running
  job is marked busy and avoided by selection). A first version waited for
  whole batches of jobs and lost most of the gain to idle threads. ABDADA
  is used only when a single leaf is available. Throughput: about 1.1·10⁶
  nodes/s per core, the same as a single solver.
* **`--guided-from N`**: guided (lazy) widening of X moves only at nodes with
  at least N stones; shallower X nodes get all candidates at once, so
  parallel jobs race to find the cheapest winning move.
* **Enhanced transposition cutoff** (`--etc 40`): before searching a node's
  children, look them up in the table.

Tried and rejected: killer moves (+16 % nodes), iterative widening at the
shallowest X nodes inside a job (3–13x more nodes), table-depth and
rule-depth cut-offs (no gain), Allis' rules at shallow nodes (never fire
below 30 stones).

## Is "X does not lose" cheaper to prove?

A proof that O cannot win has the same shape (all O moves at O nodes, one X
move at X nodes), but X only needs a draw at the leaves. On the 14-stone
line position, single-threaded:

| question | result | nodes | time |
|---|---|---|---|
| can X win? (`--attacker 0`) | yes | 1.07·10⁹ | 735 s |
| can O win? (`--attacker 1`) | no | 1.57·10⁹ | 803 s |

No. As in the earlier hard-suite measurement, the "O cannot win" direction
is slightly more expensive. X, the first player, cannot use the
claimeven-type pairing rules as a defender: with O to move the number of
empty cells is odd, so one column is always left unpaired.

**Running (since 2026-12-04, 18:10 UTC):** the same comparison at 10
stones, on the open reply `0fc3484b76`: job `o6_attackerO` ("can O win?",
`--attacker 1`, no seeding from the X results) replaces the X proof `r6`,
which is paused with its checkpoint (1.0·10¹¹ nodes) and first in the queue.
"No" for all open replies would give "X does not lose at `0fc3484b7`", which is weaker
than an X win, but would be a result if it is cheaper.

## Cost model for the whole game (updated with df-pn)

Measured costs of proving X-to-move positions at 12 stones on the line, one
core, df-pn with probes (idea 14):

| reply at move 12 | nodes |
|---|---|
| `…a1` | 1.4·10⁶ |
| `…a2` | 8·10⁶ |
| `…ac` | 2.5·10⁸ |
| `…a0` | 7.4·10⁸ |
| `…a6` | 8.9·10⁹ |
| `…aa` | 1.3·10¹⁰ |
| `…a8` | 3.5·10¹⁰ (X's move 4; after ~1.5·10¹¹ in unsuccessful whole-position runs) |
| the other 9 | proven by the depth-first driver, mostly 10⁸–10⁹ |

The costs are heavy-tailed. One or two hard replies per O node dominate,
and the median is around 10⁹. At the 9-stone node (`0fc3484b7`), the
10-stone replies cost more than 10¹⁰ each and were still running after
several hours. They are now queued (`results/line/scheduler.sh`, four
checkpointed jobs at a time): proving all 16 gives the 8-stone position
`0fc3484b`, because X's 9th move is forced.

A proof from the empty board needs the 12-stone positions reachable with
O's choices at moves 2, 4, …, 12. On this line two of those six O levels
are forced by X threats. With about 15 replies at each free level and
transpositions merging some of them, that is on the order of 10⁴–10⁵
positions at 12 stones, each costing about 10⁹–10¹⁰ nodes:

* **10¹³–10¹⁵ nodes for the whole game**, instead of the 10¹⁵–10¹⁷
  estimated with depth-first search alone;
* about 0.2–15 core-years at 2·10⁶ nodes/s per core: days to weeks on a cluster
  of a few hundred cores, out of reach for this 4-core machine.

The estimate rests on one line and could be off by an order of magnitude
either way; the heavy tail (positions like `…a8`) is the largest
uncertainty.

## Independent verification of the 10-stone result: done

`c43d dfpn --plain` keys both tables on the exact position (no dead-stone
erasure, no tempo pooling, no symmetry) and ignores the proof log. The
verification jobs (`v_*` in the queue, `results/line/job.sh` gives `--plain`
jobs only the basic pairing and odd-threat rules) re-prove each of O's 16
replies at move 12: through X's earlier winning reply where one is known
(proving X wins after reply+move proves the reply), else the reply position
itself. Results go to `results/line/verify_log.txt`;
`python3 results/line/check10.py` checks that they cover the claim. What
stays shared with the original proof: the board code (moves, threats, line
tests), the depth-first solver and df-pn search, and the basic rules.
What is independent: the key normalization (where the earlier soundness bug
was), the aftereven and generalized odd-threat rules, and every logged
result. On small positions this costs 1–12x the original work.

**Result: verified.** All 16 replies were re-proven X wins
(`results/line/verify_log.txt`; `check10.py` prints "VERIFIED X win"),
6.35·10^11 nodes in total. Costs relative to the original
proofs range from about 1x (easy replies) to 17x for `0fc3484b79a84`
(5.96·10¹¹ nodes with plain keys and basic rules against 3.5·10¹⁰): on hard
positions the aftereven and generalized odd-threat rules and the key
normalization save an order of magnitude.
