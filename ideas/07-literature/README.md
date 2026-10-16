# Idea 7 — Ideas from the literature, and what they give here

Literature search (October 2026). The first pass only had abstracts
(network policy); after network access was enabled the key papers were read
in full: Allis' Connect-Four thesis, Böck 2025, Edelkamp & Kissmann 2011,
Edelkamp, Kissmann & Rohte 2014, Cain et al. 2025. Corrections from the full
texts are listed at the end.

## Status of the game

No source claims a solution of 4x4x4 Connect Four with gravity (Score Four
/ Sogo). Romen's TUM project (2020) remains the most detailed attempt; a
secondary site describes the 3D game as "partially analyzed but not fully
solved". The gravity-free relative Qubic is a first-player win (Patashnik
1980, ~1500 h computer time with human strategic guidance; Allis & Schoo
1992 with threat-space and proof-number search).

## Findings, ranked by relevance

| # | technique (source) | idea | relevance for us | tried? |
|---|---|---|---|---|
| 1 | Allis' knowledge-based Connect Four (1988 MSc thesis; 9 rules: claimeven, baseinverse, vertical, aftereven, lowinverse, highinverse, baseclaim, before, specialbefore, combined by solving a covering problem) | static refutation of the opponent's groups by follow-up strategies | the pairing-type rules are covered by our zipping model (ideas 2); "before"-type rules use the defender's own threats | partly (ideas 2) |
| 2 | Threat-space / dependency-based search (Allis, van den Herik, Huntjens 1993: Go-Moku solved; also used for Qubic and Connect6) | search only forcing sequences: defender may only answer threats | with gravity only *playable* threats force; our solver already treats forced replies as single children | implicitly |
| 3 | Hex solvers (Henderson, Hayward, Arneson; 8x8 Hex solved in 31 h): dead / captured / dominated cells, **mustplay** regions | prune moves provably irrelevant or inferior | dead cells = our normalization (idea 1); mustplay = relevance zones below | see below |
| 4 | Lambda search (Thomsen 2000), relevance-zone search (Shih, Wu et al. 2021), dual lambda search | if the attacker wins after a defender "pass", the defender must play inside the zone of that win | sound only without zugzwang in general; with gravity a careful variant is possible (zone + unlocked cells + no defender threat) | analysed |
| 5 | FDFPN-CNN (Gao, Müller, Hayward 2017): policy/value networks for move ordering in proof-number search, 8x8 Hex with 47 % fewer nodes | better ordering where heuristics are weak | measured headroom of ordering (below) | **yes** |
| 6 | Pairing via bipartite matching (Cain, Raymond, Källersjö 2025: 7x7x7 cubic tic-tac-toe is a draw, Hopcroft–Karp) | find a pairing strategy as a maximum matching | our zipping search is the gravity version of this; we proved no pairing works from the empty board (idea 2) | yes (idea 2) |
| 7 | Symbolic search with BDDs (Edelkamp & Kissmann; Böck 2025 strongly solved 7x6 Connect Four in 47 h on one core) | represent all positions of a ply as one BDD, retrograde analysis | the reachable-set BDDs are polynomial for Connect Four, but the win-test BDD is exponential; 4x4x4 has ~10^8 times more positions than 7x6 — out of reach, maybe for endgame layers | no |
| 8 | Partition search (Ginsberg 1996), set-based retrograde analysis (Stone, Sturtevant, Schaeffer 2024) | store *sets* of positions with a common value | our dead-cell normalization and tempo pooling are such set entries; a dynamic version would generalise each proof to its relevant cells | partly (idea 1) |
| 9 | Othello weakly solved (Takizawa 2023), Checkers (Schaeffer 2007), Pentago (Irving 2014) | massive parallel alpha-beta with strong evaluation-based ordering; endgame databases + proof tree manager | the "proof tree manager" corresponds to our guided driver | yes (driver) |
| 10 | Beck's potential method / Erdős–Selfridge | Breaker strategies via potentials | shown unsound with gravity (idea 3) | yes |

## Experiments

### A. Ordering headroom and learned ordering (motivated by #5)

`cargo run --release --example ordering_oracle`: for each hard-suite position
with X to move, every root move is solved separately; the heuristic's cost
(all moves tried before the first win + that win) is compared with the
cheapest winning move (`ordering_oracle.csv`):

| position | heuristic | cheapest win | headroom |
|---|---|---|---|
| c4518ec6050c7b73643b | 7.8 M (losing moves first) | 1.5 M | 5.2x |
| 5b90f0c763c4441d391e | 44.9 M (expensive win first) | 11.5 M | 3.9x |
| 42a116930ec8a5def516 | 6.5 M | 6.5 M | 1x |
| c3deb556ed42af701c46e1dc | 35.3 M | 35.3 M | 1x |

`cargo run --release --example ordering_policies [N]`: 150 random positions
(26/28 stones, X to move and winning, at least one losing move); every root
move solved, features recorded, ordering policies evaluated offline
(`ordering_policies.txt`):

| policy | cost / oracle |
|---|---|
| Romen's heuristic | **1.64** |
| parity-aware heuristic | 1.65 |
| forcing first, then odd threats | 1.66 |
| most threats | 1.70 |
| fewest O replies (proof-number intuition) | 1.72 |
| most odd threats | 1.79 |
| low cells first | 3.51 |

The current heuristic is the best simple policy; the headroom per attacker
node is ~1.6x on average (up to 5x). A learned policy would need richer
features than these and can only win a constant factor per level.

### A2. Iterative widening ("probing", proof-number style budgets)

Flag `--probe N --probe-budget B`: at attacker nodes with fewer than `N`
stones every move gets a node budget, budgets grow 4x per round, first
proven win is taken. Correct (brute-force test with tiny budgets at every
depth) but **much worse**: hard suite 311 M nodes → 1,643 M (B = 4096) and
1,355 M (B = 65536). Re-searching aborted windows costs more than finding
cheaper wins saves; consistent with the guided driver only matching plain
depth-first search.

### B. Two odd threats (Allis-style, new; extends rule 5 of idea 2)

X threatens `(c, 2)` and `(d, 2)` in two columns holding one stone each;
one spare odd column absorbs the parity, X spends `c` (X `(c,1)`, O must block
`(c,2)`, X `(c,3)`) and wins by zugzwang in `d`. Code:
`two_odd_threats_wins`, flag `--twothreats`.

* The first version was **unsound**; the randomized soundness test found a
  counterexample: O could play `(c,1)` itself to *complete an O line*. Fixed by
  counting `(c,1)` as reachable for O. After the fix: 2,955 claims, all
  confirmed, 754 not covered by the existing rules.
* In search: −1.7 % nodes at difficulty 31. Small.

### C. Mustplay / relevance zones (from #3, #4) — analysis

At a defender node, if the attacker has a forcing win `S` after a defender
pass, a defender move `m` can be pruned when (i) `m` and the cell above `m`
are outside the cells of `S`, and (ii) `m` creates no defender threat and lies
on no defender line through a cell of `S`. Then `S` still works after `m`.
Zugzwang does not break this argument because `S` is replayed explicitly.
But each pruned move would otherwise be refuted by exactly that forcing
sequence, which our solver already finds in a handful of nodes (forced
replies are single children, openings are ordered first). Expected gain is
small; not implemented.

## Corrections and additions from the full texts

* **Allis 1988, §12.5 "indifferent men"** is exactly our dead-stone
  normalization (idea 1): VICTOR's search tables store positions with three
  kinds of men (white, black, indifferent). Idea 1 is a rediscovery; what is
  new here is the 3D exact key, the proof for arbitrary line geometry and
  tempo pooling (Theorem 2).
* **Allis' rules are combined as a covering problem** (chapter 7, 9): rule
  instances are nodes of a conflict graph; a conflict-free set that refutes
  every opponent group is searched by backtracking (most constrained group
  first). Squares not used by any rule are free; the controller only has to
  keep the Zugzwang parity ("two rules can be combined if the number of
  squares coming available after one rule is filled in is even", §7.1).
* **Lowinverse / Highinverse / Before / Specialbefore / Baseclaim are
  adaptive**: the controller's reply depends on which column the opponent
  opens first. Our zipping model (idea 2) is complete only for *fixed*
  pairings; these adaptive rules are a real gap. In 4 layers: rows 1–4 are
  z = 0..3, odd rows are z = 0, 2; Vertical = empty (z1, z2); Lowinverse =
  two columns with empty (z1, z2); Highinverse = two columns with empty
  (z1, z2, z3).
* **White's rules** (§8.2–8.4): with an odd threat White applies all rules on
  the board minus the threat column; "threat combinations" (two half-filled
  groups sharing a non-playable odd square) give White zugzwang control too.
  Rules 4/5 and the two-odd-threats rule of idea 2 are special cases.
* **VICTOR's search** (chapter 11): rule evaluation at every node,
  conspiracy-number search (trees of ~10,000 nodes) whose numbers are used as
  an oracle for a depth-first driver, search tables with indifferent men and
  mirror symmetry.
* **Cain, Raymond, Källersjö 2025**: Breaker's first 3–4 moves are fixed so
  that afterwards every surviving line can be given its own pair; existence
  of the pairing = an X-perfect matching in a bipartite graph (each line
  listed twice, cells once), found with Hopcroft–Karp; 22 M cases in 5 h. With
  gravity, a pair does not have to be playable simultaneously if Breaker can
  defer the answer — but then Breaker must never be forced to play directly
  below a pending cell, a zugzwang condition that is hard to check statically.
* **Böck 2025**: compressed column encoding (one variable per cell plus a
  marker per column: `w·(h+1)+1` variables) beats the 2-bits-per-cell encoding
  for 7x6; win/draw/loss BDDs peak at 1.1 G nodes at ply 27; 47 h, 128 GB.
* **Edelkamp & Kissmann 2011**: reachable layers have polynomial BDDs, the
  termination criterion needs `Ω(2^(c/7))` nodes where `c` is the number of
  line edges cut by any balanced split of the variable order.
* **Edelkamp, Kissmann & Rohte 2014**: when BDDs get too large, the layer BDD
  is used as a perfect hash (ranking/unranking in O(#variables)) for a
  2-bit-per-position explicit retrograde analysis.
