# Idea 26 — The parity law: who wins the zugzwang battle?

Approach: not more search, but a law. Collect observations, state the
simplest conjecture, test it on many solved positions, refine.

Data (`parity_data.rs`, `positions.txt`): 5,000 quiet positions (no
playable threat for either side), X to move, 1,000 each at 32, 36, 40, 44
and 48 stones, from games of a tactical random player (wins, blocks, never
below an opponent threat, otherwise move ordering plus noise); solved by
this solver. X wins 66.7 %.

Notation: heights 1–4; a threat of a colour is an empty cell that completes
a line of three own stones; per column only the lowest threat of each
colour counts; d = free cells below the threat.

## Conjecture H1 (Allis' 2D rule transferred)

"X wins iff X has a threat at odd height (no O threat below it) and O has
none at even height." Tests (`parity_law.py`, `rules.py`):

* As an equivalence it fails (44 % correct): most X wins have no odd threat
  yet.
* As a sufficient condition it holds in 88 % (odd/even by height) or 91 %
  (by d), covering 13–18 % of the X wins. Best simple rules:
  * "A ≥ 1 and B = 0 and C = 0" (an uncontested odd X threat, no even and no
    odd O threat): 98 % correct, 12.5 % of the X wins;
  * "A > C" (more odd X threats than odd O threats): 91 %, 42 % of the X
    wins.
* O's odd threats cancel X's odd threats almost one for one; O's even
  threats matter less than in 2D.

## Better variable: parity of d

By d instead of the height, the picture is cleaner: threats with **odd d**
(one or three free cells below) help their owner strongly, on both sides:
X wins 98.7 % with three such X threats and none of O, 16.5 % the other
way round, 68 % with none. A threat with d = 1 makes its column unplayable
for the opponent (playing below it loses): a trap, i.e. a zugzwang
resource.

## The static zugzwang game (`static_game.py`)

Hypothesis: in quiet endgames the outcome is decided by a battle over safe
moves around the existing threats. Test: solve the game in which only the
threats that exist now count (no new lines): a move on an own threat cell
wins, a move directly below an opponent threat loses, a full board is a
draw. State = column heights, solved exactly.

| stones | "X wins" in the static game: true | share of all X wins it explains |
|---|---|---|
| 40 | 96 % (391 of 408) | 58 % |
| 44 | 98 % (481 of 492) | 73 % |
| 48 | 96 % (455 of 476) | 77 % |

The remaining X wins come from threats created later.

## Why this is a lead

Without new lines, the static game is a **disjunctive sum of column games**:
a move in one column changes nothing in the others. That is exactly the
setting of combinatorial game theory (Conway, Berlekamp, Winning Ways):
every column gets a value, and the value of the sum decides. If the column
values turn out to be simple (numbers, switches, nimbers), the zugzwang
part of the endgame has a closed formula: count and add, no search. The
open step is to compute these values for the column types (height, threats
of both colours and their d).
