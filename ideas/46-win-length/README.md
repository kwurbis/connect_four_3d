# Idea 46 — How early can X force four in a row?

Question: when X wins, does the win come well before the board is full, or
only at the very end, after zugzwang has forced O to play below an X threat?

## Method (`examples/winlen.rs`)

For a position that X wins, binary search over a depth bound D: the solver
must complete X's line before the search passes D stones (`Config::depth_limit`;
nodes beyond are "unknown"). Immediate wins and double threats are seen one
or two stones below the bound, so the line is X's stone D+1 or D+2 at the
latest (X places the odd-numbered stones; stone 64 is O's). O delays as long
as it can. Only rules that show "X cannot win" are on (sound under a depth
bound); the zugzwang rules for X and the forcing searches are off, since they
claim wins that happen later. "upper bound": smaller bounds ran out of nodes.

Positions: random no-blunder continuations of `0fc3484b79` that X wins and
that are not trivial (≥ 1,000 solver nodes), from `posgen`. Raw data:
`raw.txt`, positions: `positions.txt`.

## Results: the latest stone with which X completes the line

| stones | positions | X's winning stone (with the best delaying defence) |
|---|---|---|
| 20 | 6 | 29; ≤ 59, ≤ 59, ≤ 61, ≤ 61, ≤ 63 (upper bounds) |
| 26 | 6 | 41; ≤ 53, ≤ 55, 59, ≤ 59, ≤ 61 (≤: upper bounds) |
| 32 | 6 | 37; 59, 59, 59, 59, 61 |
| 38 | 6 | 59, 59, 59, 61, 61, 63 |

## Findings

* With the best defence, X's forced win mostly comes with one of X's last
  three stones (59, 61, 63), sometimes a little earlier (53–55): the
  zugzwang ending. O can delay until the
  other columns are full and it must play below an X threat.
* Early wins (stone 29, 37, 41) exist only in positions where O has already
  made a tactical mistake: a double threat X can force directly.
* Normal Connect Four looks the same: the first player wins with best play
  on or before the 41st of 42 moves (Wikipedia, "Connect Four").
* This is why proofs are deep and their work sits at 45–55 stones (idea 37):
  the decision is made by tempo and parity in the last 10–20 moves, not by
  a short forcing sequence.
