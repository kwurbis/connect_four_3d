# Idea 34 — Blind draw strategies: answer by the height profile only

Status: **open, first measurements.** On one wall (4 columns) blind draw
strategies exist for both sides. On the full board a blind O strategy
survives the first 5 X moves; 6 X moves already exceed 3.5 GB in
the Python prototype.

## Question

The defender answers each attacker move with a column that depends only on

* the height profile (how many stones are in each column), and
* the column the attacker just played,

and not on who owns which stone. This generalises pairing strategies: a
pairing answers by the cell just played, and that cell is column + height. Such an
answer is always legal: after an attacker move on a board with an even
number of cells, some column is still free unless the board is full.

Goal: a blind O strategy on the full board that never lets X complete a
line would prove the game a draw.

## Method (`lazy_sat.py`)

* One SAT literal per (profile, attacker column, answer) and one per
  position. The attacker must never complete a line before the defender.
* Positions are added only when the strategy of the current model
  reaches them (lazy expansion). UNSAT on the partial instance is final,
  because its clauses are a subset of the full instance.
* A strategy that is found is re-checked by an exhaustive attacker search
  against the extracted table.
* `DEPTH=k` asks only for survival through the first k attacker moves.

```
python3 lazy_sat.py <hex columns> <O|X>          # defender O or X
DEPTH=5 python3 lazy_sat.py 0123456789abcdef O
```

`wall_sat.py` is the eager version (all positions at once) for small
boards.

## Results

| board | defender | attacker moves | result | reached positions | answer keys | time |
|---|---|---|---|---|---|---|
| wall 0123 | O | all | blind draw strategy (checked) | 3,270 | 1,000 | 9 s |
| wall 0123 | X | all | blind draw strategy (checked) | 1,479 | 821 | 1 s |
| full board | O | 4 | survives (checked) | 5,255 | 18,528 | 8 s |
| full board | O | 5 | survives (checked) | 28,547 | 41,990 | 30 s |
| full board | O | 6 | out of memory (3.5 GB cap) | – | – | – |
| full board | O | all | out of memory (killed after < 2 min) | – | – | – |
| full board | X (any first move) | 4 O moves | out of memory (3.5 GB cap) | – | – | – |

For comparison, the fixed cell tables of idea 31 lose to X's 6th move.

## Why the full board is hard

A draw proof must answer **every** X move at every X turn. Under one fixed
O strategy, the reached positions grow about 5x per X move here: 5,255 after
4 X moves, 28,547 after 5. A blind table does not make that check cheaper.
It only restricts which O strategies are allowed, so it can fail where a
full-information strategy would hold, but never succeed where one fails.
A blind strategy would help only with a *static* certificate (as for
pairings, a check by lines instead of by search). Idea 31 and theorem 6 of
idea 2 show that the known static classes fail from the empty board.

The line of idea 11 matters here: if `0fc3484b` is an X win, a draw needs
O to deviate earlier, at O's 2nd, 4th or 6th move. If one of the 10 open
replies at `0fc3484b7` holds for O, that would be the first sign of a draw
on this line.
