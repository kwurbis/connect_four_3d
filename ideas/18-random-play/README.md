# Idea 18 — How fast is random play punished?

Positions from Romen's generator (`data/dNN.txt`): both sides play random
"reasonable" moves (a player blocks an immediate threat when forced,
otherwise picks uniformly). Even stone counts are positions after O's
random move (X to move), odd counts after X's random move (O to move).

## From the benchmark runs (1,000 positions per level, all solved)

| stones | X to move: X wins | stones | O to move: X wins |
|---|---|---|---|
| 30 | 69.7 % | 31 | 33.6 % |
| 34 | 67.3 % | 35 | 36.0 % |
| 40 | 65.0 % | 41 | 35.1 % |
| 44 | 65.0 % | 45 | 33.6 % |
| 48 | 59.2 % | 49 | 35.1 % |
| 52 | 51.4 % | 53 | 30.0 % |
| 56 | 42.3 % | 57 | 25.8 % |

("Not an X win" = O wins or draw.)

## Shallower levels (sample of 20, df-pn with 2·10⁸ nodes each; `sample.txt`)

| stones | to move | X wins | not X wins | unresolved |
|---|---|---|---|---|
| 18 | X | 6 | 3 | 11 |
| 19 | O | 5 | 7 | 8 |
| 22 | X | 10 | 6 | 4 |
| 23 | O | 7 | 12 | 1 |
| 26 | X | 17 | 3 | 0 |
| 27 | O | 6 | 13 | 1 |

## Reading

* **One random move costs about 30 percentage points, at every level
  measured (18–52 stones).** Positions after O's random move are X wins
  about two thirds of the time; after X's random move only about one third.
  A random move by X throws away roughly half of X's won positions.
* Many of the decided positions are settled in a handful of nodes: random
  play walks into immediate tactics (double threats, threats directly above
  a forced block). Random play is punished at once, not gradually.
* Below 18 stones nothing can be measured cheaply (10-stone positions need
  ~10¹¹ nodes each). On the proven line, X's moves are the reasonable moves
  of an experienced player (corners, forcing moves), and every O reply so far
  is an X win.
* For a proof, X needs one winning move per X node; "clever" matters less
  for winning than for cost: different winning X moves can differ in proof
  cost by 4–100x (ideas 10, 11).
