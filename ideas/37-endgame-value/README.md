# Idea 37 — Endgame tables vs. a constant-time endgame certificate

Question: would retrograde analysis (an endgame table) or a constant-time
certificate for endgames pay off?

## Table sizes

Gravity positions with n stones, up to the 8 symmetries: (height profiles
with sum n) × C(n, ⌈n/2⌉) / 8. Share without a completed line from 20,000
random gravity fillings per n:

| stones | positions | without a line | open positions |
|---|---|---|---|
| 40 | 6.9·10¹⁹ | 13 % | ~9·10¹⁸ |
| 48 | 7.4·10²⁰ | 2.9 % | ~2·10¹⁹ |
| 56 | 4.6·10²⁰ | 0.28 % | ~1.3·10¹⁸ |

Hundreds of petabytes to exabytes for a single level. Retrograde analysis
itself would be simple (the game is acyclic: level by level from the full
board) and GPU-friendly, but only the last ~4–6 empty cells fit, and the
search settles those in microseconds anyway.

## Where the search spends its nodes

Probe nodes by stone count (`--hist`, proof-job settings) for two
12-stone proofs, `0fc3484b79a3` (11.5 M nodes) and `0fc3484b79ac`
(289 M); both give the same profile, peak at 50–53 stones:

| certificate from n stones on | probe nodes below n | gain if it settles every position at n |
|---|---|---|
| 52 | 57 % | ~1.7x |
| 48 | 22 % | ~4.5x |
| 44 | 6 % | ~16x |
| 40 | 1.8 % | ~55x |
| 36 | 0.6 % | ~170x |

A certificate that settles a share p of the positions at its level saves
only about 1/(1−p) there; the large factors need near-complete coverage.

## Verdict

Tables: not feasible at any level that matters. A sound constant-time
evaluation of 44–52-stone positions is the largest known constant factor
(16x from 44 stones), but it has to be a rule, not a table, and the rules
so far settle < 1 % at 35–45 stones (ideas 13, 26, 30). It is a constant
factor; it does not change the growth per ply higher in the tree.
