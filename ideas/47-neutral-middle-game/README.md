# Idea 47 — Play cheaply to a "neutral" middle game, win by zugzwang?

Question: the game is decided late, by zugzwang (idea 46). Could X play the
opening cheaply, aim for a balanced ("neutral") middle-game position, and win
from there with the parity advantage of the first player?

## Method (`examples/neutral.rs`)

Both sides play a cheap policy until K stones: tactics first (win, block,
never directly below an opponent threat), otherwise the solver's move score
with a little noise (the best move half of the time, else one of the best 3).
X's policy varies:

* `order`: the move score, the same as O;
* `parity`: move score + 400 per new X threat on X's good rows (heights 1
  and 3, where the zugzwang of idea 26 favours X), − 400 per new X threat on
  heights 2 and 4;
* `zlaw`: move score + 400 if the static zugzwang game of idea 26 predicts an
  X win after the move.

The position at K stones is solved exactly: first "does X win?", if not
"does O win?" (full rules, forcing sequences, 2·10⁸ nodes each). `early-X`
/ `early-O`: a line was completed before K stones; `not-X`: X does not win
and "O wins" stayed open; `open`: "X wins" stayed open.
Command: `neutral POLICY K 40 7 200000000` for K = 32, 24, 16 (seed 7, 40
games each). Raw data: `raw.txt`.

## Results

| K | X policy | X wins (early) | O wins (early) | draw | other |
|---|---|---|---|---|---|
| 32 | order | 24 (11) | 16 (5) | 0 | |
| 32 | parity | 20 (8) | 20 (8) | 0 | |
| 32 | zlaw | 23 (10) | 17 (6) | 0 | |
| 24 | order | 28 (3) | 11 | 0 | 1 not-X |
| 24 | parity | 25 (3) | 15 (2) | 0 | |
| 24 | zlaw | 27 (3) | 12 | 0 | 1 not-X |
| 16 | order | 16 | 5 (2) | 0 | 19 open |
| 16 | parity | 15 (1) | 3 (2) | 0 | 22 open |
| 16 | zlaw | 4 | 0 | 0 | 2 open (stopped after 6 games) |

## Findings

* **There are no neutral positions.** Not one of the 217 positions solved
  exactly at K stones is a draw (2 more stayed open on the O side). Cheap play by both sides reaches positions that are already
  decided at 24–32 stones, although the line itself falls only at the end
  (idea 46). The value is fixed in the middle game; zugzwang is only how it
  is collected.
* **X wins about two thirds** (50–70 % at 24 and 32 stones; 76–83 % of the
  resolved positions at 16, where about half stayed open), in line with idea 18 (one random move costs
  about 30 points) and idea 26 (X wins 59–72 % of quiet positions).
* **Steering for parity did not help.** Aiming for threats on X's good rows
  was the worst policy at 24 and 32 stones; steering by the static zugzwang
  game was no better than the plain move score. Cheap static features do not
  predict the middle game well enough; the zugzwang prediction becomes
  reliable only from about 40 stones (96–98 %, idea 26).

## What it means for a proof

A proof must cover every O line. With a cheap X policy about one third of the
lines end in positions O wins, and each of them must be repaired by a
different X move higher up — the "policy plus a few exceptions" structure
that limited discrepancy search exploits (idea 45). Funnels that keep the
opening narrow were measured in ideas 17 and 24: they split the work into
independent jobs but cost several times more than df-pn.

Idea 48 adds the other half: even among winning moves, a cheap choice is not
free. The proof tree of a policy that ignores proof size grows by about 10 %
(move ordering) to 40 % (random winning move) per X move over the smallest
proof, so cheap choices early cost exponentially in the depth below them.
