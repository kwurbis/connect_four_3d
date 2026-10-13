# Idea 2 — Pairing strategies and zugzwang (solving whole subtrees statically)

Code: `src/solver.rs` — `claimeven_refutes`, `pairing_refutes` (+`zip_odd`),
`pairing2_refutes` (even-column zips), `pairing_ae_refutes` (+aftereven),
`odd_threat_wins`. Flags: `--claimeven --pairing --pairing2 N --aftereven
--oddthreat`. All rules are checked against brute force in
`solver::tests::matches_brute_force`.
Run the coverage experiment: `cargo run --release --example pairing`.

These are the gravity analogues of Hales–Jewett *pairing strategies*: one
player commits to answering every move of the other inside a fixed pairing of
the empty cells. Gravity forbids arbitrary pairs (the partner cell must be
playable whenever the first one is), but it also makes some pairs much
stronger: in a vertical pair the responder gets a *specific* cell.

## Notation

Attacker `A` to move, defender `D` responds. A column's *empties* are the
cells above its height. Layers are `z = 0..3` (bottom to top).

## Rule 1 — claimeven (Allis)

If every column has an even number of empties, `D` can always reply in the
same column. `A` gets exactly the empty cells on layers `z ∈ {0, 2}`, `D`
those on `z ∈ {1, 3}`. If no line fits into `A`'s stones plus the empty cells
on layers 0 and 2, `A` cannot win.

## Rule 2 — zipping (generalised baseinverse, new formulation)

Columns with an odd number of empties come in pairs (the total is even). Two
odd columns `a, b` with lowest empty cells `a_h, b_h` can be **zipped** over
`k` levels (`k` odd, `k ≤ min(e_a, e_b)`): the pairs
`(a_h, b_h), (a_{h+1}, b_{h+1}), …` are *horizontal pairs* — both cells
become playable at the same moment because the cells below were filled as a
pair — and the rest of each column is split into vertical pairs.

**Theorem.** Given a perfect matching of the odd columns with zip lengths and
claimeven on all even columns, `D` can answer every move of `A` within its
pair. `A` gets the lower cell of every vertical pair and one cell (its choice)
of every horizontal pair. If every line of `A` contains an upper vertical-pair
cell or both cells of a horizontal pair, `A` cannot win.

*Proof.* Legality: a vertical pair's upper cell becomes playable exactly when
the lower one is filled; a horizontal pair's cells become playable together
(the zipped levels below are filled pairwise), so after `A` takes one, `D`
can take the other. Every empty cell is paired, so `A` always moves into a
pair. The line condition means every line of `A` will contain a `D` stone. ∎

The search over matchings and zip lengths is pruned with 128-bit line masks
("every unblocked line must touch an unmatched odd column").

## Rule 3 — aftereven (Allis), combined with zipping

Under the pairing, `D` owns all upper vertical-pair cells `G`. If a line `L_D`
consists of `D` stones and cells of `G`, `D` completes it as soon as all its
empty cells are filled. An attacker line that needs a cell strictly above
*every* empty cell of `L_D` can only be completed after that, so it is
refuted (gravity orders the fills, and `D` wins first).

## Rule 4 — odd threat (zugzwang win for the first player, new sound form)

`O` to move. Column `c` holds exactly one stone, X threatens `(c, z=2)`, and
every other column has an even number of empties. X answers every O move in
the same column (follow-up) and never plays in `c`. O gets at most its stones,
the empty cells on layers 0/2 outside `c`, and `(c, 1)`. If no O line fits in
there, X wins: when everything else is full, O must play `(c, 1)` and X
completes the threat.

## Rule 5 — generalised odd threat (new): X-side pairing

Rule 4 with the pairing machinery of Rule 2, roles swapped. `O` to move;
the zugzwang column `c` has exactly one stone and an X threat at `(c, 2)`;
the other columns with an odd number of empties are matched and zipped. X
answers inside the pairing everywhere except in `c` (if O ever enters `c`,
X completes the threat at once). O gets its stones, the lower cells of
vertical pairs, one cell of every horizontal pair (O's choice) and `(c, 1)`.
If every O line is blocked (contains an X-guaranteed cell or both cells of a
horizontal pair) or refuted by **aftereven for X** (Rule 3 with the roles
swapped), X wins.

Soundness: brute-force unit test plus a targeted test (4,842 + 537 claims on
random positions, every one confirmed by the plain solver). It fires about
160 times as often as Rule 4.

Caveat (checked): letting X win through a line of X-guaranteed cells *without*
a threat in the zugzwang column is **unsound**: O can then use that column
as a free tempo move and break the pairing.

## Theorem 6 — no pairing strategy from the empty board

**No gravity pairing strategy of the kind above can refute X from the empty
board.** In an empty column, horizontal pairs must start at level 0 and be
zipped from the bottom. Layer-2 cells are either the lower cell of a vertical
pair `(2,3)` (X gets it), or in a horizontal pair at level 2, which requires
zipping both columns over all four levels. In a fully zipped column X can take
all four cells of one column, which is a vertical line (nothing blocks it in
an empty board). Hence X gets every layer-2 cell outside fully zipped
columns, and fully zipped columns lose to vertical lines, so some layer-2 line
stays open. ∎

Consequence: before any pairing refutation can work, O must have blocked the
layer-2 lines (or killed the vertical lines of the columns it wants to zip)
with actual stones. That is why these rules only start to fire in the
middlegame, and why the empty board needs genuine search.

## Measurements

Solver ablations (nodes, wall time; see the top-level README for setup):

| rule | effect |
|---|---|
| claimeven only | −2 % nodes |
| pairing (claimeven + zipping) | **−37 % nodes**, −30 % time (after optimisation) |
| odd threat | −0.5 % nodes |
| even-column zips (`--pairing2`) | −1 % nodes, 2x cost: not worth it |
| aftereven on top of pairing | −9.3 % nodes |
| **generalised odd threat (Rule 5)** | **−35 % nodes, −39 % time** (difficulty 32); hard suite 557 M → 401 M nodes |
| Rule 5 + aftereven for both sides | further **−22 % nodes, −9 % time** (difficulty 31) |
| parity-aware move ordering | no gain |

Recommended flags: `--pairing --oddthreat --oddthreat2 --xae --aftereven --table tempo`.

Coverage per stone count (fraction of positions settled *statically*):
see `results.csv` (columns: stones, X-to-move positions where X cannot win,
caught by claimeven / pairing / pairing+aftereven; O-to-move positions where
X wins, caught by Rule 4 / Rule 5 / Rule 5 + aftereven). At the root these
rules settle few positions below 40 stones (e.g. pairing+aftereven: 0–3 of
300 at 28–36 stones, 143 of 300 at 52 stones); their value comes from firing
deep inside the search tree, millions of times per solve.

## Where this can go

Allis' VICTOR settled 7x6 Connect Four with nine such rules (claimeven,
baseinverse, vertical, aftereven, lowinverse, highinverse, baseclaim, before,
specialbefore) and a compatibility check that picks non-conflicting rule
applications covering all opponent lines. Rules 1–3 cover the first four in a
form adapted to 4x4x4. The remaining ones (and an X-side version of the
pairing machinery, i.e. odd threats combined with zipping) are the most
promising way to settle large subtrees without search.
