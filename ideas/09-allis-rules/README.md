# Idea 9 — Allis' knowledge-based rules (VICTOR) on 4 layers

Code: `src/allis.rs`, search hooks in `src/solver.rs` (flag `--allis N`: use
the evaluator at nodes with fewer than `N` stones). Tests:
`allis::tests::allis_refutations_are_sound`,
`allis::odd_threat_tests::allis_odd_threat_sound`; counterexamples found
along the way are kept in `allis::counterexample`.

Source: L. V. Allis, *A Knowledge-based Approach of Connect-Four* (MSc thesis,
Vrije Universiteit Amsterdam, 1988), chapters 4–9, read in full. VICTOR
solved 7x6 Connect Four with these rules plus conspiracy-number search.

## What was built

The **controller of the Zugzwang** is the second player of the remaining
game: the defender, with an even number of empty squares and the opponent to
move. It tries to refute every opponent *group* (a line with no defender
stone) with a set of compatible rule instances.

Rows: Allis counts from 1 at the bottom, so odd rows are z = 0, 2 and even
rows z = 1, 3. With 4 layers every column has exactly two Claimeven pairs.

| rule | squares (4 layers) | refutes groups containing |
|---|---|---|
| Claimeven | (z0,z1) or (z2,z3), both empty | the upper square |
| Baseinverse | two playable squares | both squares |
| Vertical | empty (z1,z2) | both squares |
| Aftereven | a defender group whose empty squares are all Claimeven uppers | a square above the group in each of its columns, plus the Claimevens' groups |
| Lowinverse | two columns with empty (z1,z2) | both uppers; each Vertical |
| Highinverse | two columns with empty (z1,z2,z3) | both z2s; both z3s; each column's (z2,z3); (playable z1, other z3) |
| Baseclaim | three playable p1,p2,p3, the square above p2 even | (p1, above p2); (p2, p3) |
| Before | a defender group without top-row squares; each empty square by a Claimeven or the Vertical above it | the successor squares, plus the parts' groups |

* **Combination** uses Allis' table (§7.4). The four codes are: (1) disjoint
  squares; (2) no Claimeven below an inverse; (3) column-wise disjoint or
  equal; (4) disjoint squares, and the inverses' column sets disjoint or
  equal.
* **Cover search** (§9.2) backtracks on the most constrained open group. It
  keeps per-group bitsets of the instances that refute the group, computes
  conflict rows lazily, and has a budget of 10^5 steps.
* **Parity (§4.4).** Columns with an odd number of available squares must be
  paired by the controller. Their lowest squares must stay free of other rules
  unless the column is covered by a Lowinverse or Highinverse.
* **Defender side** (`defender_holds`): X to move, even stone count. If O
  covers all X groups, X cannot win: an attacker-X node fails at once.
* **X side** (`odd_threat_holds`, after Allis §8.2): O to move, X threat at
  (c, 2) in a column holding one stone. Column c is set aside, so X plays the
  Zugzwang on the rest of the board, where the number of empty squares is
  even. O never gets (c,2) or (c,3), because O's (c,1) is answered by X's
  (c,2). The rules use only squares outside column c. O groups through (c,1)
  still have to be refuted; groups through (c,2) or (c,3) are dead.

## Soundness: two bugs found by the tests

Every claim is checked against the exact solver on random positions.

1. **Parity.** Without the §4.4 check the defender side claimed 1,328
   refutations and some were wrong: in odd columns the attacker can take the
   lowest square with a tempo move and break the follow-up. With the check,
   all 605 claims in 18,951 positions are correct, and 325 of them are beyond
   the existing pairing rules.
2. **Excluded column.** On the X side, the empty squares of the threat column
   were treated as occupied. A defender group running through (c,1) then
   looked like an Aftereven or Before with only claimable squares left, but X
   never gets (c,1). Found on a 39-stone position where O wins by
   (2,2) (2,3) (5,2), creating a second O threat at (9,2) under the false
   Aftereven. Fix: defender groups that meet the excluded column are not
   used. Afterwards all 2,390 X-side claims in 200,000 random positions are
   correct, and 651 of them are beyond the generalised odd-threat rule with
   aftereven (idea 2).

## Results

Attacker X, all other rules on (`--pairing --oddthreat --oddthreat2 --xae
--aftereven --twothreats --table tempo`). Raw output:
`ideas/07-literature/allis_bench.txt` and `allis_suite.txt`.

300 random positions per difficulty (stones on the board):

| stones | nodes, no Allis | nodes, `--allis 64` | Δ nodes | time ratio |
|---|---|---|---|---|
| 40 | 344 k | 303 k | −12 % | 1.1x |
| 36 | 3.28 M | 3.05 M | −7 % | 1.5x |
| 34 | 10.5 M | 9.44 M | −10 % | 2.1x |
| 32 | 27.2 M | 25.0 M | −8 % | 2.5x |
| 30 | 140.5 M | 130.2 M | −7 % | 2.6x |

Hard suite (9 positions, 18–24 stones):

| config | nodes | Δ nodes | time |
|---|---|---|---|
| no Allis | 310.7 M | – | 171 s |
| `--allis 48` | 300.2 M | −3.4 % | 304 s |
| `--allis 64` | 295.1 M | −5.0 % | 443 s |

(The earlier, unsound version showed −17 %. Part of that gain was false
refutations.)

## Assessment

* **Sound, but a net loss today.** The full rule set removes 5–10 % of the
  nodes and costs 2–3x the time. Rules that are cheap to check (claimeven,
  zipping, aftereven, the odd-threat rules of idea 2) already catch most of
  what Allis' rules can prove. The rest is rare and needs a cover search per
  node.
* **What the rules do not change** is the growth rate: the node reduction is
  about the same at 40 and at 30 stones, so it is a constant factor like the
  others.
* **Ways to make it pay:**
  1. Run the evaluator only where it is likely to succeed. The attacker node
     must have failed cheap rules by a small margin, for example few open
     attacker groups. Or use it as an oracle in the guided driver, not at
     every node, as VICTOR did with conspiracy numbers.
  2. Cache cover results under the dead-cell-normalized key (idea 1), since a
     cover depends only on the live structure.
  3. Remaining rules: Specialbefore, and White's "threat combinations" (§8.3,
     two half-filled groups sharing an odd square), which give X the Zugzwang
     without a ready-made threat column.

## Only at shallow nodes? (`shallow_line14.txt`)

If the cover search were used only near the top of the tree, one success
would save a huge subtree and the cost per node would not matter. Measured on
the 14-stone line position of idea 11 (X wins, about 10⁹ nodes, 1 thread):

| `--allis` | nodes |
|---|---|
| 0 | 1,065,867,395 |
| 30 | 1,065,867,395 (identical: it never fires) |
| 36 | 1,059,230,004 (−0.6 %) |

The rules only apply late in the game. Positions with fewer than about 36
stones are never settled statically; the proof has to be searched down to
40+ stones.
