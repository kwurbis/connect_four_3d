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

RESULTS2
