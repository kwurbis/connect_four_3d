# Idea 14 — Proof-number search instead of depth-first search

Code: `src/dfpn.rs` (`c43d dfpn <moves> [--dfs-probe N] [--dfs-from S] [rule flags]`),
comparison example `examples/dfpn_cmp.rs`. Test: `dfpn::tests::dfpn_matches_solver`
(300 positions × both attackers × three modes, with a deliberately tiny
table so that entries get replaced).

## Motivation

Depth-first search commits to the first winning attacker move that its move
ordering finds. Idea 10 showed that winning moves can differ in proof cost
by 10x or more at the same node. Proof-number search always works on the
child with the smallest proof number, which estimates the remaining proof
effort, so it tends toward small proofs.

## Implementation

* df-pn (Nagai 2002) with the 1+ε threshold trick (Pawlewicz & Lew 2007,
  ε = 0.25). Proof and disproof numbers are kept in a separate 2-way table
  with 32-byte entries; proven and disproven entries are kept preferentially.
* Static evaluation is the same as in the depth-first solver: immediate wins,
  forced replies, moves below threats, and the knowledge rules. When a known
  non-terminal position is re-entered, the knowledge rules are skipped.
* **Depth-first probes**: every new position is first attacked by the
  depth-first solver with a small node budget (`--dfs-probe`). Proof-number
  search only takes over above positions the probe cannot settle.
* Optionally, positions with at least `--dfs-from` stones are solved
  entirely by the depth-first solver.

**Bug found on the way: livelock.** The first version re-read the children's
numbers from the table after each recursive call. When the table refused to
store a child's new numbers (both slots of its bucket held more valuable
entries), the parent saw the default (1, 1) again, chose the same child, and
repeated the same work forever. Children's numbers are now kept in a local
array, updated from what each recursive call returns.

## Results

Nodes = proof-number calls + depth-first probe nodes; one thread, tables
of 2 GB.

| position | depth-first solver | df-pn, probe 1024 | df-pn, probe 4096 | other probe sizes |
|---|---|---|---|---|
| `c4518ec6050c7b73643b` (20 stones) | 6.5 M | 12.2 M | **2.6 M** | 3.1 M (16k), 7.7 M (64k), 2.3 M (256k) |
| `1836787f365ed977a48d` (20 stones) | 71 M | **49 M** | 52 M | 78 M (16k), 66 M (64k), 131 M (256k) |
| `0fc3484b79a2` (12 stones) | 27.6 M | 7.9 M | **5.7 M** | |
| `0fc3484b79a1` (12 stones) | not finished after 30 min (> 10⁹) | **5.3 M (43 s)** | 20.7 M (24 s) | |

Pure df-pn without probes: 5.05 M calls on `c4518…` (fewer than the 6.5 M
depth-first nodes), but each call is expensive: 31 s against 6 s.

### Mobility initialisation (`--mobility`)

New positions start with (1, n) at attacker nodes and (n, 1) at defender
nodes, where n is the number of candidate moves, instead of (1, 1). Probe 1024:

| position | (1, 1) | mobility |
|---|---|---|
| `0fc3484b79a1` | 5.35 M | **1.40 M (1.5 s)** |
| `0fc3484b79a2` | **7.9 M** | 10.1 M |
| `c4518ec6050c7b73643b` | 12.2 M | **8.9 M** |

### Why it works

Depth-first search commits to its first winning move in move order. When
that move is winning but expensive, or losing and expensive to refute, the
whole cost is paid. df-pn spreads effort over the alternatives and finds a
cheap proof first. The gain grows toward the opening, because there the
subtrees behind different moves differ most in size: about 1x at 20–24
stones, 3–5x at 12 stones, and over 100x on the hardest 12-stone reply.

### Soundness

Proven and disproven values come only from the static evaluation (the same
rules as the depth-first solver) and exact AND/OR combination; proof numbers
only steer the search. Probes are depth-first runs with a node limit, and
only completed probes are used. Keys are the exact normalized keys.

### The hard replies of the 10-stone line position

The proof driver with depth-first jobs worked for more than 5 hours on the
last five of O's 16 replies at move 12 and finished none of them. df-pn
(probe 1024) did, one process per reply:

| reply | df-pn result | nodes | time |
|---|---|---|---|
| `0fc3484b79a0` | X wins | 7.4·10⁸ | 7 min |
| `0fc3484b79ac` | X wins | 7.7·10⁸ | 7 min |
| `0fc3484b79a6` | X wins | 8.9·10⁹ | 72 min (mobility) |
| `0fc3484b79aa` | X wins | 1.3·10¹⁰ | 112 min |
| `0fc3484b79a8` | X wins (X's move 4, dedicated run) | 3.5·10¹⁰ | 95 min after a restart, several hours in total |

### Parameter scan (`tune.txt`)

Position `0fc3484b79ac` (12 stones, X wins), mobility initialisation:

| ε | probe | nodes | time |
|---|---|---|---|
| 0.25 | 1024 | 1.37·10⁹ | 632 s |
| 1.0 | 1024 | 3.17·10⁸ | 151 s |
| **2.0** | **1024** | **2.48·10⁸** | **118 s** |
| 4.0 | 1024 | 1.77·10⁹ | 828 s |
| 1.0 | 256 | 8.25·10⁸ | 396 s |
| 1.0 | 4096 | 2.98·10⁹ | 1375 s |
| 1.0, weak proof numbers | 1024 | 4.29·10⁸ | 202 s |

The threshold factor 1+ε matters most: with ε = 0.25 the search switches
between siblings too often and re-expands them. About 20–25 % of probes
succeed, so roughly three quarters of the probe work is spent on positions
the probe cannot settle.

### Other variants (`tune2.txt`, `tune3.txt`)

* **Depth-first search below S stones** (`--dfs-from`, ε = 2, mobility):
  S = 44 and 40 change nothing; S = 36 is 1.3–9x worse.
* **Progressive probes** (`--probe-levels`): a cheap probe on a new node,
  8x larger probes only when df-pn returns to it. Against one 1024-node
  probe: 0.85x to 6.9x the nodes on `…ac`, 1.3x on `…a1`, 3x on `c4518…`,
  0.6–0.8x on `1836787…`. No consistent gain.
* **Sensitivity.** The best setting varies by position, by up to an order of
  magnitude (`1836787…`: 49 M nodes with ε = 0.25 and no mobility, 116 M
  with ε = 2 and mobility). For hard positions it pays to race several
  settings on different cores and take the first proof.

### Table size

`0fc3484b79ac` makes about 190,000 df-pn calls. Its node count against the
size of the proof-number table (32-byte entries):

| table | entries | nodes | time |
|---|---|---|---|
| 1024 MB | 33 M | 2.48·10⁸ | 135 s |
| 128 MB | 4 M | 2.48·10⁸ | 128 s |
| 32 MB | 1 M | 2.45·10⁸ | 124 s |
| 4 MB | 131 k | 3.45·10⁸ | 175 s |
| 2 MB | 65 k | 1.41·10⁹ | 691 s |

The search degrades gracefully while the table holds most of the visited
positions and collapses below that (5.7x at a third of the calls). Long runs
of 10⁷–10⁸ calls need tables of several GB.

### Table saturation in long runs: SmallTreeGC

After about 10⁸ df-pn calls (the 9-stone replies, 1.5·10¹¹ nodes each) the
2 GB table (67 M slots) was 86 % used with 78 % of its 2-way buckets full;
settled entries are kept preferentially, so in-progress nodes get evicted
and re-expanded. `--gc-above 0.8` (default in `results/line/job.sh`)
removes, at each checkpoint, the entries with the smallest work exponents
until 65 % of the slots are used (Nagai's SmallTreeGC). Correctness does
not depend on the table's contents; removed entries are recomputed if they
are needed again. Test `dfpn::tests::gc_keeps_large_work_entries`.
