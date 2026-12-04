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

## Theorem and proof (`law_check.py`)

**Token game.** A state consists of the player to move and finitely many
columns. Column c has n_c ≥ 0 neutral cells and at most one gate
g_c = (owner, effect, k) with effect ∈ {same, other}, k ≥ 0. Moves of the
player to move, p:

* (i) take a neutral cell of a column with n_c > 0 (n_c decreases by 1;
  the opponent q moves next);
* (ii) open an own gate of a column with n_c = 0: the gate disappears, the
  column gets k neutral cells; p moves next if the effect is *same*, q if
  it is *other*.

A player without a move loses. (Win gates are excluded; columns with a
cell threatened by both have no gate.)

A gate is a **switch** if (same, k odd) or (other, k even). Let
N = Σ n_c, ν = N mod 2, and for the player to move s_p, s_q = numbers of
own and opponent switches. Define **D = s_p + ν − s_q**.

**Theorem.** The player to move wins iff D ≥ 1.

**Proof** by induction on (number of gates, N) in lexicographic order;
every move decreases it. The value of D after each kind of move, from the
point of view of the player then to move:

| move | next to move | D afterwards |
|---|---|---|
| (i) neutral cell | q | s_q + (1 − ν) − s_p = 1 − D |
| (ii) switch, same, k odd | p | (s_p − 1) + (1 − ν) − s_q = D − 2ν |
| (ii) switch, other, k even | q | s_q + ν − (s_p − 1) = 1 − D + 2ν |
| (ii) non-switch, same, k even | p | D |
| (ii) non-switch, other, k odd | q | s_q + (1 − ν) − s_p = 1 − D |

*D ≥ 1.* If N > 0, the move (i) leaves the opponent with 1 − D ≤ 0, a
loss by induction. If N = 0, then ν = 0 and s_p ≥ s_q + 1 ≥ 1: p has a
switch, and its column has n_c = 0 (all n_c are 0), so it can be opened.
(same, k odd) leaves p to move with D − 0 = D ≥ 1: a win by induction;
(other, k even) leaves q with 1 − D ≤ 0: a loss for q.

*D ≤ 0.* Every move leaves the opponent with 1 − D ≥ 1 or 1 − D + 2ν ≥ 1
(a win for the opponent) or p with D or D − 2ν ≤ 0 (a loss for p), by
induction. Without a move p loses at once (and indeed then N = 0, s_p = 0,
D = −s_q ≤ 0). ∎

**Scope.** The theorem covers columns with at most one gate. Random token
games confirm it (20,000 of 20,000). With nested gates (a second gate
appears when the first is opened) the lowest-gate formula is **not** a
theorem: in random token games with up to two gates per column it agrees
with the exact value in 17,966 of 20,000 (89.8 %). On the 248 nested
positions of the real data it was right every time, so the failing
configurations seem rare in play; an exact rule for nested gates is
open. Win gates (stacked own threats)
are a separate race (rule 1 of the law), exact on the data, not proven.

## Threats under construction: the law plus a short lookahead (`lookahead.py`)

`ev(b, p, d)`: forced moves (an immediate win, a forced block) are played
out without counting; with d plies left the player to move tries every
safe move; at d = 0 the zugzwang law decides. Sample of 800 positions
(about 160 per level), true results from the solver:

| plies of free choice | 32 stones | 36 | 40 | 44 | 48 |
|---|---|---|---|---|---|
| d = 0 (law only): X wins explained / "X wins" right | 42 % / 100 % | 39 % / 89 % | 65 % / 94 % | 73 % / 98 % | 81 % / 95 % |
| d = 1 (X builds one threat) | 71 % / 93 % | 75 % / 92 % | 87 % / 92 % | 88 % / 97 % | 90 % / 94 % |
| d = 2 (X move and O reply) | 83 % / 93 % | 84 % / 91 % | 94 % / 93 % | 95 % / 94 % | 93 % / 97 % |

With one free move for X and one reply for O, the law accounts for 83–95 %
of the X wins from 32 to 48 stones, and its "X wins" is right in 91–97 %.
The errors are positions where threats built beyond the horizon turn the
result.

## Theorem 2: the static game equals the token game (`equiv_check.py`)

**Static game.** A state: the player p to move, column heights h_c, and
two fixed sets of threat cells T_X, T_O (empty cells above the stones; a
cell may be in both). A move of p puts a stone on the playable cell
x = (c, h_c) of a column with h_c < 4:

* x ∈ T_p: p wins (a line is completed);
* (c, h_c + 1) ∈ T_q: q wins on the next move (q plays it) — a *losing move*;
* otherwise the stone just occupies x (h_c increases; if x ∈ T_q, q's
  threat is blocked), and q moves.

A player who has a playable own threat cell wins at once; a player without
a non-losing move loses. A state is *quiet* if no threat cell is
playable.

**Abstraction τ.** For a column c with lowest threat cell t = (c, z_t):
n_c = z_t − 1 − h_c neutral cells, then the gate cell g = (c, z_t − 1); a
column without threats has n_c = 4 − h_c and no gate. For an owner P of t
(t ∈ T_P), the *forced sequence* after P plays g is: the mover is q, the
cell is t; repeatedly, if the cell is in T_mover the mover wins; if it is
in T_other the mover blocks it and the other player continues on the cell
above; otherwise stop. It yields *win* (P wins), *lose* (q wins: then P
never plays g), or a stop at an empty non-threat cell z with player r to
move: effect *same* if r = P, *other* otherwise, and
k = (next threat cell above z) − 1 − z cells (or 4 − z if none). The next
threat cell becomes the next gate of the chain. If no owner of t can open
it without losing, the chain ends (nobody ever plays g). τ(S) is the token
game with these columns (n_c, chain_c).

**Theorem 2.** For every quiet state S: the player to move wins the static
game from S iff he wins the token game τ(S).

**Proof.** Induction on the number of empty cells. In a quiet state the
playable cell of a column is a neutral cell (n_c > 0) or its gate cell
(n_c = 0), or the column is full: cells below the lowest threat cell are
not threat cells, and the lowest threat cell itself is not playable.

1. *Neutral move* (column with n_c > 0). The new playable cell is a neutral
   cell or the gate cell, never a threat cell: the result S' is quiet and
   τ(S') is τ(S) with n_c − 1 and q to move — exactly the neutral move of
   the token game.
2. *Gate move by a non-owner* (g below a threat of the opponent only):
   a losing move. *Gate move by an owner P with result lose* (this includes
   a cell threatened by both): losing as well. The token game has no such
   move; a losing move is never better than any other move, and with only
   losing moves both games are lost.
3. *Gate move by an owner P with result win, same or other.* In each step
   of the forced sequence the cell is playable and is a threat cell of the
   player not to move; all other columns are quiet and unchanged, so the
   mover has no playable own threat elsewhere. If the mover does not play
   that cell, the other player plays it and wins; so every other move
   loses at once, and the cell itself is the mover's only move that does
   not lose. Hence the value of the gate move equals the value of the state
   at the end of the sequence: a win for P, or the quiet state S'' (the
   stop cell is no threat cell, the other columns are unchanged) with r to
   move. τ(S'') is τ(S) with the gate removed, n_c = k and the next gate
   exposed, and r = P (same) or q (other) — exactly the token move.
4. *No move*: if the static mover has no non-losing move, every column is
   full, a losing gate, or a dead column; then the token mover has no move
   either, and conversely. Both lose.

So the non-losing moves of the two games correspond one to one, with
corresponding results, and the claim follows by induction. ∎

Together with Theorem 1 (columns with at most one gate, no win gate):
**in the static game, X to move wins iff a + (N mod 2) > b.**

Randomized check of Theorem 2 with independent implementations of both
games: 30,000 of 30,000 random quiet configurations (1–5 columns, threats
of either or both colours, stacked and nested) agree.

## Use in the solver (`src/zlaw.rs`, `c43d dfpn --zlaw F`)

* **As a sound rule: not usable.** The law is exact only when no new
  threat can arise (every line with two or more empty cells holds stones
  of both colours). In no position up to 52 stones does that hold (9–35
  such lines remain).
* **As an initial estimate in df-pn:** when the law predicts the opposite
  result for a new position, its proof (or disproof) number is multiplied
  by F. The Rust law equals the Python law on all 5,000 positions.

Against `--eps 2.0 --vcf-or 4 --vcf-sib` (sets of idea 19; time ratios,
more than 1 is better):

| set | `--zlaw 4` geomean / total | `--zlaw 16` geomean / total |
|---|---|---|
| small (23) | 1.32x / 1.49x | 1.10x / 1.08x |
| medium (11) | 0.99x / 0.77x | 1.02x / 0.72x |

Single positions range from 30x faster (`cba45e1a4cf04a8587`) to 3.5x
slower (`4ebba0cb524acbd689a`). Results always agree. Like the other
initial estimates (idea 15), it changes df-pn's path more than its cost:
not a robust gain. The law is evaluated at the df-pn nodes (12–30 stones),
where it explains few wins; its strength lies at 40+ stones, inside the
depth-first probes.

* **As move ordering in the depth-first probes** (`--zlaw-order B
  --zlaw-min M`: a move after which the law predicts the mover to win gets
  bonus B, at positions with at least M stones). Evaluating the law for
  every candidate costs about 1.75x per node. Time on three positions
  (baseline 39 s, 10 s, 32 s):

  | variant | `0fc3484b79a8652e8` | `7c2f49f3654531d8761caee216` | `4ebba0cb524acbd689a` |
  |---|---|---|---|
  | B = 500, M = 36 | 68 s | 7.3 s | 258 s |
  | B = 5000, M = 36 | 117 s | 129 s | over 600 s |
  | B = 500, M = 42 | 73 s | 15 s | 48 s |
  | B = 5000, M = 42 | 98 s | 105 s | 343 s |

  A large bonus pushes the law's moves ahead of the forcing moves and
  multiplies the nodes; a small one barely changes the order but still
  pays the evaluation. Negative.

**Summary for the solver:** the law describes the endgame well (83–95 % of
the X wins with one or two moves of lookahead) but does not make this
search faster: the search already finds these wins cheaply (a few hundred
nodes each), and where it is slow, the cause lies elsewhere.
