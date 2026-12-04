# Idea 33 — A SAT test for general answer tables inside the solver

Status: **negative (measured).** The SAT test is sound and strictly
stronger than the solver's pairing rule. Inside real searches, though,
it settles only about 1 % of the expensive refuted nodes. It would save
1 % of the nodes and roughly double the time.

## Question

In a position with X to move (X attacks), is there an answer table for
O that closes every X line? If so, X cannot win there, and the whole
subtree can be skipped. The table is the H/V construction of idea 31:

* **V columns:** X plays, O answers on top. O gets the cells h+1 and h+3
  of a column of height h.
* **Paired columns:** two columns are linked for k levels, so their next
  k cells form lock-step pairs (any height difference). After that, both
  columns are V.

No cell is left over: k has the parity of the empty cells of both
columns, so O always has a legal answer. The solver's pairing rule
(`pairing_refutes`) is the special case "V for even columns, pairs only
between odd columns". SAT also allows pairs between even columns
(k = 2, 4) and any partner (`check.py`, CP-SAT, about 0.5 ms per
position).

## Checks

1,200 random positions with 44–56 stones (`collect33`, `check.py`):

* **Sound:** SAT never claims a table where the solver finds an X win.
* **Contains the pairing rule:** every position the pairing rule refutes
  is also refuted by SAT.
* **Extra hits beyond the pairing and aftereven rules:** 6–9 per 300
  positions. These are all cheap for the solver: about 100 nodes per
  hit.

## Inside real searches (`dump33`, `analyze.py`)

The solver got an optional dump (`solver::set_dump_min(n)`, off by
default, no change in speed or values). It prints every node where X is
to move and fails after at least n nodes, with its node interval. Setup:

* 28 searches with 0.1–3 million nodes from random roots with 24–40
  stones, all rules on, n = 1000;
* every dumped node asked to SAT;
* nested hits counted once.

| roots | nodes | dumped nodes | SAT hits | saved nodes | SAT time |
|---|---|---|---|---|---|
| 28 | 2.57e7 | 10,558 | 126 (1.2 %) | 2.5e5 (**0.98 %**) | 5.2 s (search: about 7 s) |

The hits sit at 38–46 stones. Most roots get no hit at all; the best one
saves 3 %.

## Why

This is the same pattern as idea 29 (Allis' rules called late) and idea
30 (static endgame rule). The nodes where the solver spends its work
are exactly those that no static cover settles. In them the attacker
still has threats that only a dynamic defence stops. Idea 31 (parts F–H)
shows the same from the other side: every table, however good
statically, loses to an attacker who builds a double threat.

## Files

* `collect.rs` (`collect33`): random positions, solved, with the
  pairing-rule flags.
* `check.py`: the SAT model and the comparison.
* `dump.rs` (`dump33`): expensive refuted nodes of real searches.
* `analyze.py`: SAT on the dumped nodes, saved share.
