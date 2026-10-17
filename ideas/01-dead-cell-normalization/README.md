# Idea 1 — Dead-cell normalization ("positions without an active threat are irrelevant")

Code: `src/ntt.rs` (`KeyMode::Normalized`, `KeyMode::Tempo`), table option
`--table norm` / `--table tempo`. Tests: `ntt::tests`, `ntt::tempo_tests`,
`solver::tests::matches_brute_force` (all against brute force / the plain
solver).

**Prior work.** Theorem 1 is Allis' "indifferent men" (A Knowledge-based
Approach of Connect-Four, 1988, §12.5): VICTOR's search tables already stored
positions with three kinds of men. New here: the exact 128-bit key for 4x4x4,
the proof for arbitrary line geometry, and tempo pooling (Theorem 2).

## Definitions

A line is **live** if it does not contain stones of both players; a cell is
**live** if some live line passes through it, otherwise **dead**. A line that
is dead stays dead forever, so the set of live cells only shrinks.

## Theorem 1 (dead stones)

The game value of a position depends only on (a) the occupancy, and (b) the
colours of the stones on live cells.

*Proof.* Wins happen only on lines that are live at the moment they are
completed, and a live line consists of live cells only. Legal moves depend
only on occupancy. Let `P, Q` have equal occupancy, the same set `N` of
"neutral" (occupied dead) cells and equal colours on all other occupied
cells. Take any line `L`. If `L` contains a cell of `N`, that cell is dead in
`P` and in `Q`, so no live line passes through it: `L` is dead in both. If
`L` avoids `N`, all its occupied cells have the same colours in `P` and `Q`,
so `L` has the same liveness and contents in both. Hence `P` and `Q` have the
same live lines with the same contents, and since dead lines stay dead, any
strategy transfers move by move. ∎

The key therefore stores (occupancy, X-stones ∩ live, neutral set); exactness
is kept with Romen's 80-bit compact board plus one neutral flag per stone (up
to 40 stones) or a per-column base-3 code (121 states per column).

## Theorem 2 (tempo pooling)

Let `T` be the maximal run of dead cells at the top of each column. Positions
with the same live structure, the same `T`-regions and the same *number* of
empty cells in `T` (not their location) have the same value.

*Proof.* Cells in `T` are dead and every cell above a `T` cell is in `T`, so
filling a `T` cell never completes a line and never makes a live cell
playable. Such a move is a pure "pass". The game is the live game plus a pool
of `t` passes; only `t` matters (the side to move is `(stones − t) mod 2`,
still determined by the key). ∎

**Implementation bug (found and fixed later).** The first implementation
marked every `T` cell as occupied in the key. In a column whose cells below
`T` are not all filled, the run is entirely empty, and marking it occupied
left a *gap* in the key's occupancy. Both key encodings assume gravity, so
they were not injective on such occupancies, and two different positions
could share a key. The theorem was not affected, only the encoding. Fix:
only "open" columns, where everything below `T` is filled, are pooled. In
closed columns the run is kept as ordinary empty cells; it is the same in
every position with the same key.

The bug was found by a differential stress test (`ideas/11-root-attempt/stress.rs`,
full rules + tempo key vs plain search) on a 40-stone position after about
30,000 positions. The original test (`tempo_matches_plain`, 3,000 positions)
missed it. New tests: `ntt::tempo_tests::tempo_key_injective` (equal keys
imply equal normalized positions up to symmetry, 400,000 positions; it
catches the old encoding within seconds) and `tempo_gap_regression`.

## Results

| measurement | plain key | normalized | + tempo pooling |
|---|---|---|---|
| nodes, 300 positions @ 31 stones | 147.3 M | 113.3 M (−23 %) | – |
| hard suite (9 positions, 18–24 stones) | 585.4 M | 585.4 M | 557.2 M (−5 %) |
| soundness checks | – | 5005 equal-key pairs, 0 differences | 3000 positions vs plain solver, 0 differences |

The gain grows as the table saturates (more distinct positions fit). It is a
constant-factor gain: it shrinks the DAG but does not change its growth rate.

## Corollary: pass-move pruning (tested, no gain)

By Theorem 2 all moves into dead top runs lead to equivalent positions, so the
search may try only one of them (flag `--passes`). Measured: −0.3 % nodes and
slightly slower (300 positions at difficulty 31; 20-stone hard position).
The tempo-pooled table key already turns the duplicate pass branches into
immediate table hits, so pruning them explicitly saves almost nothing.

## Where the nodes are

Per-depth profile (`suite --profile`) of a 20-stone hard position with all
rules: 85 % of the 45 M nodes have 44–58 stones, peaking at 51. Whatever
merges or prunes endgame positions acts on most of the tree, but the root's
branching growth is unaffected.

## Ideas for going further

* **Residual-hypergraph isomorphism.** Late in the game the live structure is
  a small hypergraph with gravity constraints; positions with isomorphic
  residual games are equivalent even if no board symmetry maps one to the
  other (Qubic has 192 symmetries, gravity keeps only 8, but a residual game
  can have many more automorphisms). A canonical labelling of the residual
  game would merge far more positions.
* **Decomposition.** If the live cells split into column-disjoint components
  that share no line, the game is a sum of independent games (with a common
  tempo). Combinatorial game theory for such "hot/cold" Maker games with
  zugzwang is non-trivial, but small components could be tabulated.
