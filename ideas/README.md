# Ideas towards solving Connect Four 3D

Each folder holds one idea: statement, proof or argument, the code that
implements it, an experiment (`cargo run --release --example <name>`) and
measured results.

| # | idea | verdict |
|---|---|---|
| 1 | [Dead-cell normalization and tempo pooling](01-dead-cell-normalization/) | Proven sound; −23 % nodes (normalization), a further −5 % (tempo pooling). Constant factor. |
| 2 | [Pairing strategies and zugzwang rules](02-pairing-and-zugzwang/) | **The most productive direction.** Claimeven + zipping −37 % nodes; the new generalised odd-threat rule −35 %; aftereven on both sides a further −22 %. Theorem: no pairing strategy refutes X from the empty board. |
| 3 | [Erdős–Selfridge potentials](03-erdos-selfridge/) | Classical criterion is **unsound with gravity** (4 % counterexamples). New sound "flat" special case, but practically irrelevant. |
| 4 | [Ramsey / Hales–Jewett](04-ramsey-hales-jewett/) | Not a Ramsey board: drawn full boards are plentiful and reachable. Blocking number τ = 19. No counting shortcut. |
| 5 | [Strategy stealing and zugzwang](05-strategy-stealing/) | **Strategy stealing fails**: an extra stone can turn a win into a loss (6.8 % of tests). "X does not lose" is not a theorem. |
| 6 | [Maker–Breaker relaxation](06-maker-breaker/) | Very loose (X wins the relaxed game in ~90 % of positions it cannot win in reality): O defends by counter-threats, not by blocking. |
| 7 | [Literature survey](07-literature/) | Key papers read in full (Allis, Böck, Edelkamp & Kissmann, Cain et al.). No published solution of 4x4x4 with gravity. Idea 1 is Allis' "indifferent men". |
| 8 | [Symbolic search with BDDs](08-bdd/) | Validated against Böck's 2D counts. Global solve infeasible: the 4x4x4 win-test BDD grows ~20x per 8 lines. Local symbolic solves are exact but far slower than search. |
| 9 | [Allis' rules (VICTOR) on 4 layers](09-allis-rules/) | All 8 rules plus cover search, both sides, sound after two test-found bugs. −5–10 % nodes but 2–3x time: net loss in the current form. |
| 10 | [Shape of X-win proofs](10-proof-shape/) | Many O nodes are forced (b_eff 1). Unforced O nodes have b_eff 1.1–3.5. The cheapest winning X move can be 4x cheaper than the one the solver finds. |
| 11 | [Solving backwards along a line](11-root-attempt/) | A differential stress test found and fixed a real bug in the tempo key. The line is proven an X win from 14 stones and from 10 stones (all 16 O replies at move 12; see README). Growth near the opening is ~10–15x per two plies. |
| 12 | [Residual-game isomorphism](12-residual-isomorphism/) | Negative: merges at most 1–2 % more positions before 50 stones. |
| 13 | [What makes the middle game expensive](13-midgame-structure/) | Proofs are wide: hundreds of thousands of distinct quick X wins at 35–45 stones. Allis' rules settle < 1 %, X's wrong tries cost 2–20 %. |
| 14 | [Proof-number search (df-pn)](14-dfpn/) | df-pn with depth-first probes beats depth-first search 3–100x at 12 stones and proved four replies the driver could not. Very sensitive to ε, probe size and initialization. |
| 15 | [Learned initial numbers, randomization, probe anatomy](15-learned-pn/) | A logistic model predicts settled outcomes well (AUC 0.83–0.85) but does not make df-pn cheaper. Random move-order noise changes cost 4–44x: costs are heavy-tailed. Probe work sits at 44–56 stones. The final proof is 0.5–5 % of the search; an oracle X policy would give 5–18x, but learned, transferred and skeleton policies do not. |
| 16 | [Node speed and engine-level tries](16-node-speed/) | Exact zipping pre-filter, vectorized kernels, table-free key: −41 % instructions per node, identical trees. Deep df-pn, probe budgets by side, portfolio exchange, restarts with kept results: noise or no gain. |
| 17 | [Funnels](17-funnel/) | Proof positions in the middle game are all distinct (convergence 1.0–1.4 up to 31 stones). Forcing can narrow the opening 158x (6,634 sequences at depth 10), but the funnel's positions are much harder or lost for X (0/10 proven at 2·10⁹ vs ~3/4 on the main line). |
| 18 | [How fast is random play punished?](18-random-play/) | One random move costs ~30 percentage points at every level from 18 to 52 stones: positions after O's random move are X wins ~2/3 of the time, after X's random move ~1/3. |
| 19 | [Forcing sequences in the search](19-forcing-sequences/) | Threat-space search at X nodes (depth 4), replay of a refuting sequence against O's other moves, null-move must-play regions. Sound (replay-checked). 1.55x faster on small problems, 1.16x on medium ones; the gain shrinks with size. |
| 20 | [Mining the proofs for X's strategy](20-strategy/) | No compact strategy: ~85 % of X's safe moves win in the middle game; follow-up wins only 16–67 % at 29–41 stones. Rules fail through O's lines in odd columns. Exact odd-column game +1 %, sink game (all X threats as traps) +2–11 % of open positions. Committing to one X move (`--eps-or`) is worse: winning moves differ in proof cost by orders of magnitude. |
| 21 | [Predicting the cheapest proof](21-cheap-proofs/) | Per-move proof costs for 155 positions. Easy positions: a 1,000-node probe finds a cheap win (1.0–1.5x of the oracle). Hard positions: only 28 % of X moves win; move score is 3x from the oracle, random 9x; 12 static features and a fitted model do not beat move score. Negative. |
| 22 | [Generalized table entries](22-pattern-table/) | A proof uses only some stones; by monotonicity it covers every position with the same occupancy that has at least those stones. Prototype against an exact table: 1.7–2x fewer nodes with rules, 2–3x without. In the main solver (`--patterns`, sound, off by default): only 1.2–1.3x fewer nodes on small problems and none on larger ones, 30–60 % more time per node, because the tempo/dead-stone keys already cover most of it. Not a gain. |
| 23 | [Gravity and tempo structure](23-structure/) | Pure tempo moves are rare until very late (≤ 5 % of positions up to 48 stones). Depth-limited probes are 2–7x worse. Iterative widening inside probes: up to 1.2x faster typically but slower in total. No gain. |
| 24 | [Fewest distinct positions](24-min-variety/) | Choosing X's moves jointly to minimize the distinct positions (up to symmetry): 1,697 at 10 stones, 1.2·10⁶ at 22 stones, growth ~3.5–4x per move pair. Follow-up is worst; threats narrow the game. Not winning as is (80–90 % X wins at 22 stones). Restricted to proven winning moves: 2.4–6x more positions over 10–12 stones, same growth rate; extrapolated 10¹⁴–5·10¹⁴ nodes for the game. Heuristic funnel (probe-guided) + solve + repair: 4–35x the nodes of a df-pn proof on hard roots. |
| 25 | [Region certificates (external package)](25-region-invariants/) | Exact region games of 1–3 columns with SAT certificates "X does not win". On the package's 865 positions: values agree with this solver on all; certificates settle 16 (65 after one move pair) of 342 non-wins, this solver's pairing rule 37 (95); only 3 extra. Laws 1–2 are claimeven and zipping. Exact winning regions of endgame roots by SAT (closed sets as lists of excluded cubes): agree with the solver; 48 stones need a median of 184 cubes, 44 stones 811: no compact invariant; far slower than search. |
| 26 | [The parity law](26-parity-law/) | 5,000 solved quiet positions. Allis' odd-threat rule holds only as a sufficient condition (88–98 %). Threats with an odd number of free cells below help their owner on both sides. The static zugzwang game over existing threats predicts X wins at 96–98 % and explains 58–77 % of them at 40–48 stones: the endgame is largely a sum of column games (lead: combinatorial game theory). Derived a closed zugzwang law: neutral cells N, switches a (X) / b (O): X wins iff a + (N mod 2) > b (after a race of stacked threats); exact on all 3,000 positions of the static game. |
| 27 | [The game family](27-game-family/) | Subsets of the 16 columns (planes glued at shared columns), solved exactly with symmetry and checkpoints. Wall, L, T, plus, wall + diagonal, triangle: all draws. U-shape (40 cells): draw as well; only the shared corners 0 and 3 hold, O wins after every other first move. Coupling planes helps O; shared columns are the key squares; every O win ends in zugzwang. Ring (48 cells): running; after the corner move X cannot win. |
| 28 | [Tempo rules tested on the game family](28-family-tempo-rules/) | In progress. The existing rules are sound on about 30,000 family positions with known values. They see "X cannot win" early but wins late. Early O wins are one-tempo wins without threats. New sound column-pair rule for O wins: +10–20 percentage points of O wins seen, 2.5–2.7x fewer nodes in the family solver, decided the U-shape (draw); main solver (`--pairs-o`): 1.3–1.6x fewer nodes when O attacks. Allis cover with an Aftereven of O: sees 30–53 % of early O wins on L and plus (before: 0–22 %), but on the full board only from about 40 stones. |
| 29 | [Allis' rules only where they pay](29-late-allis/) | Negative. Allis' rules called only after a node spent n nodes (`--late-allis`, sound): at expensive nodes 1–4 % of the calls hit, 0.5–2.6 % fewer nodes, 2–12 % more time. Even free calls everywhere would save only 5–10 % of nodes: the expensive nodes are exactly those the rules cannot settle. |
| 30 | [A sound endgame rule from the column games](30-static-endgame-rule/) | Negative. The static game of idea 26 made sound: exact when a side is frozen (no new threat possible), relaxed to the half-static game (the beneficiary's new threats ignored) everywhere; both tested sound. A side is frozen almost only from 56 stones (strict rule: no effect). The relaxed rule saves 1.3–6x nodes but its own search costs 45–100 nodes per saved node: 2–6x slower. |
| 31 | [Mirror and pairing strategies for O](31-mirror-strategies/) | Negative as a strategy. All 46 million column pairings (mirrors, claimeven columns, mixtures): statically at least 20 lines stay open (level pairs never block vertical or rising lines; claimeven leaves the flat lines of layers 0 and 2). With tactics X wins in 6 moves by a double threat on the bottom layer; local repair with a 2-move lookahead buys 1–2 moves. Part D: X's first stone and then a column pairing for X leave at least 14 lines open (11 with an ideal free stone); point symmetry is the worst choice (62 open). Part E (CP-SAT): mixed column types (H level pairs below, X-on-top above) leave only 2 open lines, at the cost of 5–7 lone cells (free moves of X); with one lone cell 8 stay open. |
| 32 | [Which lines make the game hard?](32-line-subsets/) | Exploratory. Full board with only some line classes counting: space diagonals alone → O wins (verified independently); floor diagonals (with or without space diagonals) → draw; vertical and rising lines only → X cannot win (claimeven); every set with flat rows stays open after 300 s. On the small boards of idea 27 every subset is a draw. |

## The picture so far

* Counting arguments (Ramsey, Hales–Jewett, Erdős–Selfridge, Maker–Breaker)
  do **not** settle the game or its subtrees: 4x4x4 with gravity is
  "rich" (drawn boards exist), and defence works through threats and parity.
* What does settle whole subtrees is **parity / follow-up theory**
  (Allis-style rules adapted to 4 layers). Each sound rule we added removed
  20–40 % of the search tree, and the effect compounds.
* Strategy stealing fails, so both "X wins" and "O wins" searches are needed
  for a full solution.

## Next steps

1. ~~More Allis rules and a VICTOR-style cover solver~~ (done, idea 9:
   sound but too costly per node). Next: run it selectively or as an oracle.
2. X-side rules beyond the single zugzwang column (several odd threats,
   threats combined with aftereven).
3. Residual-hypergraph canonicalization (idea 1, "going further"): merge
   positions whose live structure is isomorphic, not just symmetric.
