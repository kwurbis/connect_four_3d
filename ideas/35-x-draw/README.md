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
   logs the open X moves at each root and the smallest child pn, so a
   stalled proof shows up.
2. Look for ideas that change the growth per ply, and test each with a
   short, bounded measurement:
   * a draw rule for X with a "tempo reservoir": dead columns or dead
     top runs that absorb X's forced free moves (idea 1 tempo pooling,
     idea 28 A);
   * dual searches: inside "can O win?" a cheap X-win probe at X nodes,
     so the draw search costs min(win, draw) per node;
   * sharing settled entries between sibling proofs (`--share-in`).
3. Record every measurement here, positive or negative.
