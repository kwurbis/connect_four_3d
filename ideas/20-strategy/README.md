# Idea 20 — Mining the proofs for X's winning strategy

Question: is there a compact X strategy behind the proofs? If one existed,
checking it would only need O's moves searched (the oracle-policy effect,
5–18x, idea 15), and it might turn into new static rules.

All measurements on the searched positions of the proof of `0fc3484b79a2`
(12 stones; positions with O to move that X wins and that no rule or table
hit settled, sampled with `Solver::sample_moves`, as in idea 13).

## 1. Does a follow-up strategy win? (`strategy.rs`)

Each sampled position is re-proved with X restricted to a strategy (sound:
a win of the restricted X is a win). Wins, blocks and moves that would hand
O an opening always override.

| stones | X wins, unrestricted | follow-up, search when impossible | pure follow-up |
|---|---|---|---|
| 29 | 92 % (budget 10⁶) | 16 % | 0 % |
| 33 | 100 % | 28 % | 6 % |
| 37 | 100 % | 44 % | 20 % |
| 41 | 100 % | 67 % | 35 % |
| 45 | 100 % | 77 % | 59 % |

The classic Connect Four strategy (answer on top of O's move) is not how X
wins the middle game. It gets close only in the endgame.

## 2. Which X moves win? (`xmoves.rs`)

After every O reply in the sampled positions, each safe X move is solved and
classified:

| stones + O reply | safe X moves | winning | follow-up wins | forcing move wins | new z = 2 threat wins | other wins |
|---|---|---|---|---|---|---|
| 29 | 12.7 | 10.9 (86 %) | 87 % | 96 % | 86 % | 85 % |
| 33 | 11.8 | 9.9 (84 %) | 84 % | 93 % | 78 % | 83 % |
| 37 | 10.5 | 9.0 (86 %) | 82 % | 96 % | 91 % | 85 % |
| 41 | 8.9 | 7.9 (89 %) | 85 % | 89 % | 93 % | 89 % |

**X is dominant: about 85 % of its safe moves win**, whatever their kind.
There is no "right move" to find; the proofs need no strategy.

## 3. Why do the rules not settle these positions? (`whynot.rs`, `oddlines.rs`)

Every sampled position (29–49 stones) has the textbook zugzwang setup: an
X threat at z = 2 in a column of height 1. Every one also has X threats at
z = 3. O has threats of its own in 28 % (29 stones) to 93 % (49 stones).
The odd-threat rule fails for O's surviving lines. With X taking the upper
cell of every even column pair and the zugzwang column's cells at z = 2, 3:

* 74–86 % of the positions have no O line outside the other odd columns.
  The rule fails in the matching of the odd columns.
* 14–26 % have one such line, nearly always an O threat at z = 2 in an even
  column: competing odd threats.

## 4. Exact games instead of the fixed matching (`oddgame.rs`)

* **Exact odd-column game.** The rule matches the odd columns in fixed
  pairs. Instead, solve the game on the odd columns exactly: O moves first
  and tries to complete a surviving line, X may answer anywhere in those
  columns, and O must enter the zugzwang column when they are full. It
  proves everything the rule proves (`oddgame check`: 2,083 of 2,120, the
  rest over budget), but only **0.6–1 %** of the positions the rules leave
  open.
* **Sink game.** Every empty cell directly below *any* X threat is a trap:
  O may play it only to complete a line (X then wins on top), and cells
  above it are out of reach. X follows up in columns with an even number of
  active cells and plays the exact game in the others; when the active
  cells are used up, O must step into a trap. This generalizes both
  odd-threat rules (one or two zugzwang columns) to all X threats. It
  proves **0 % / 2.1 % / 5.8 % / 9.7 % / 10.6 %** of the open positions at
  29 / 33 / 37 / 41 / 45 stones, which covers 1–5 % of their nodes. No
  false claims (the measurement asserts it on the positions X does not
  win). Failures: wrong parity of the active cells (about half; X would have
  to spend a trap to fix it), O wins the game (a third), an O line outside
  the odd columns (a tenth).

Static strategy models reach a small part of these wins. X wins them
dynamically: tactics interleaved with zugzwang.

## 5. If almost every X move wins, why is the search so wide?

Idea 15 found that nearly all of df-pn's work goes into X's unused
alternatives at proof nodes. Section 2 shows that those alternatives are
mostly winning moves too. A natural guess: df-pn wastes work switching
between several winning moves instead of finishing one. Test: a separate,
larger threshold growth at X nodes (`--eps-or`, `src/dfpn.rs`), so df-pn
commits to its X move for longer (23 positions of idea 19, base `--eps 2.0`):

| `--eps-or` | nodes | time |
|---|---|---|
| 2 (= base) | 1 | 1 |
| 10 | 1.55x more | 1.60x more |
| 50 | 1.17x more | 1.22x more |
| 1000 | one position took 5.3·10⁹ nodes instead of ~10⁷ (run stopped) | |

Committing is worse. The winning moves differ in proof cost by orders of
magnitude, and df-pn's switching is what keeps it from getting stuck on an
expensive one. The waste is the price of hedging, not of indecision. The
oracle's 5–18x comes from knowing *which winning move is cheap*, not which
move wins.

(For comparison: `--eps 2.0` against the default 0.25 on the same set:
0.85x nodes, 1.05x time, about equal.)

## Conclusions

* There is no compact X strategy to extract: X wins the middle game with
  almost any move, and the classic follow-up strategy wins only a minority
  of the positions before the endgame.
* The rules fail through O's lines in the odd columns and competing odd
  threats, not through a weak matching. Generalizing the zugzwang rule to
  all X threats (sink game) adds about 10 % of the open positions at
  41–45 stones. That is worth about 5 % of the nodes, not a breakthrough.
  Its parity extension (spending a trap) is the next step if this line is
  pursued.
* The cost question is not "which move wins" but "which winning move has a
  small proof". Proof size per move varies by orders of magnitude.
  Predicting it is what an X policy would have to do; the learned policies
  of idea 15 predicted the proof's move, which is a different target.
