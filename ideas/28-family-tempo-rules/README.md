# Idea 28 — Tempo rules tested on the game family

Status: **planned, not started.**

## Why

Idea 27 solved small members of the game family exactly: subsets of the 16
columns, i.e. vertical planes glued at shared columns. The full 4×4×4 board
is the largest member: every one of its 76 lines lies in one of the 10
vertical planes (4 rows, 4 columns, 2 floor diagonals; the space diagonals
lie in the diagonal planes). Three findings carry over as working
hypotheses:

1. Every decision is a zugzwang at the very end. No O win in the family
   comes from a tactical double threat.
2. Every board is balanced on a single tempo. One free pass turns each draw
   into a win for the side that gets it.
3. The shared columns are the key squares.

The work so far suggests that the main problem is not won by more search:

| Cells | Nodes |
|---|---|
| 28 | 10⁸–10¹⁰ |
| 36 | 3·10¹⁰ |
| 40 | > 1.2·10¹² (U-shape, still running) |

At this growth rate the full board with 64 cells is out of reach by search
alone.

## What already exists

The main solver already has parity rules:

* claimeven, pairing, zipping, the odd-threat rule and aftereven (idea 2);
* Allis' rules (idea 9);
* the zugzwang law, as move ordering and initial estimate (idea 26).

Its move ordering counts the open lines through a cell, so the corner and
centre columns, which lie in 3 planes, are already preferred. Finding 3 is
therefore no new lever by itself.

What is missing: the rules settle positions only late. The law of idea 26
counts existing threats only. It is exact for the static game, but 23–42 %
of the X wins come from threats still under construction. The family shows
where exactly the tempo is won or lost, on boards whose values are known.

## Plan

1. **Coverage on the family.** Apply the existing rules (pairing,
   odd-threat, aftereven, zugzwang law) to family positions with known
   values. Check soundness: no rule may claim a wrong value. Measure the
   share of positions they settle, by number of stones, separately for
   draws, X wins and O wins.
2. **Gap analysis.** Take positions that the rules do not settle and whose
   value the family solver knows. Find out where the deciding tempo comes
   from:
   * from an existing threat;
   * from a threat under construction;
   * from the parity of the free cells.

   The pass experiment of idea 27 gives the test: does one pass for one
   side flip the value?
3. **Candidate rule.** From the gap analysis, state a sufficient condition
   for "X cannot win" or "O cannot win" that sees the tempo earlier. It
   must be proven or exhaustively checked on the family, with no false
   claims allowed.
4. **Benchmark.** First on the family solver, with the open U-shape case
   (X 0, "can O win?") as the hard test. Then in the main solver, on the
   usual suites.

Success means a sound rule that cuts the nodes on family boards by a large
factor and carries over to the main solver.
