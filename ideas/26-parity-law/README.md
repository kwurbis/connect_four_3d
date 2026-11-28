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

## The zugzwang law (`token_model.py`, `law_l2.py`)

The static game reduces to a game of tokens:

* **Neutral cells.** In a column with threats, let t be the lowest threat
  cell; the empty cells below t − 16 are neutral (either player may take
  them safely). In a column without threats all empty cells are neutral.
  N = number of neutral cells.
* **Gates.** The cell t − 16 is a gate of the threat's owner P: deadly for
  the opponent; P may open it (sacrifice). The forced replies that follow
  are simulated cell by cell: the player to move must play the newly
  playable cell; it is a win if the cell is his own threat, a block if it
  is the opponent's, and the sequence stops at a cell that is no threat.
  Result: *win* (P completes a line), or the player to move afterwards (P:
  *same*, opponent: *other*) and k = empty cells freed up to the next gate
  of the column. A cell threatened by both closes its column for both.
* **Win gates** (P's threats stacked so that opening wins) decide a race:
  X needs n_X + 1 moves (n = neutral cells below the gate in its column), O
  n_O + 1; X moves first.
* **Switches.** A gate is a switch if it reverses who is stuck: *same* with
  k odd, or *other* with k even. In the simplest case, a lone threat at
  height z with nothing above: *same*, k = 4 − z, so it is a switch iff z
  is odd. These are Allis' odd threats, now derived instead of postulated.

**Law (X to move, quiet position, only the existing threats count):**

1. If X has a win gate with n_X ≤ n_O (n_O = ∞ if O has none), X wins; else
   if O has a win gate, O wins.
2. Otherwise, with a = switches of X, b = switches of O (lowest gate of each
   column):

   **X wins  ⟺  a + (N mod 2) > b.**

Checks on the 3,000 positions with 40–48 stones:

| model | agrees with |
|---|---|
| token model (exact search over tokens) | exact static game: 3,000 of 3,000 |
| the law (closed form, lowest gates only) | token model: 3,000 of 3,000 (248 positions with nested gates included) |
| the law, all gates of a column counted | token model: 2,871 of 3,000 |

So in these positions the static zugzwang game *is* the formula. Against the
true result (the full game with new lines), the law says "X wins" correctly
in 96–98 % and explains 58 % (40 stones) to 77 % (48 stones) of all X
wins. The rest are wins through threats that do not exist yet.

Interpretation: each switch is a tempo that its owner can spend once to
hand the zugzwang to the other side; neutral cells only matter by their
parity; X (to move) needs strictly more switches than O, or as many when
the neutral cells are odd. Parity is relative, not absolute: what counts is
k, the number of cells freed above a threat (an odd count for the owner
who keeps the move).

## Open

* A proof of the law for the token game (it holds on all data, nested gates
  included, but is not proven).
* Soundness for the solver: the law is exact only when no new line can
  arise. A sound rule needs a condition such as "every live line is already
  a threat"; how often that holds, and how to extend the law to threats
  that can still be built (the remaining 23–42 % of X wins), is the next
  question.
