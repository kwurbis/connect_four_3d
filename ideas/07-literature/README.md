# Idea 7 — Ideas from the literature, and what they give here

Literature search (October 2026). Full texts could not be downloaded from
this environment (network policy), so the summaries below come from
abstracts and secondary sources; claims are attributed accordingly.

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

### A. Ordering headroom (motivated by #5)

`cargo run --release --example ordering_oracle`: for each hard-suite position
with X to move, solve every root move separately and compare the
heuristic's cost (all moves tried before the first win + that win) with the
cheapest winning move. Results: `ordering_oracle.csv`.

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
