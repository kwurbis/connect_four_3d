# Idea 19 — Forcing sequences (threat-space search) inside the search

Most of the search work sits at 40–52 stones, below the stone counts where
the parity rules settle positions. Idea 13 found that X's wins there are
mostly short forcing sequences: X makes a threat, O must block, and so on,
ending in a double threat. This idea adds such sequences to the
depth-first search (`src/solver.rs`).

## What was built

* `find_forcing(pos, attacker, depth)`: searches only the attacker's
  forcing moves (each creates a playable opening; the defender's block is
  forced) for a sequence ending in a double threat or a threat stacked on
  a threat. A vectorized pre-filter (`lines_within`) keeps only cells on a
  line with two attacker stones whose two empty cells are playable or
  directly above a playable cell, plus cells directly below an attacker
  threat.
* `replay_forcing(pos, attacker, seq)`: replays a fixed sequence on any
  position and re-checks every step, including the defender's openings.
  Every pruning below is justified by a successful replay on the actual
  position, so it is sound by construction.
* Three ways to use them (all off by default):
  * `--vcf-or D`: at attacker nodes, run `find_forcing` to depth D before
    expanding; a hit settles the node.
  * `--vcf-sib`: at defender nodes, once a defender move has been refuted
    via a forcing sequence, replay that sequence against each further
    defender move before searching it.
  * `--vcf D`: null move at defender nodes. If the attacker, moving twice,
    has a forcing win, every defender move the replay still refutes is
    pruned without search. This is the Connect Four analogue of Hex's
    "must-play region".
* Test `solver::vcf_is_sound`: 600 random positions (30–49 stones), both
  attackers, depths 1 and 3 with all three options, against the search
  without them. At 44+ stones also against a plain search without any
  rules. No mismatch.

## On the endgame benchmark (December 16)

The measurements below are all under df-pn with probes. The options were
never measured on the endgame benchmark, which is what the README compares
against Romen's solver — so the headline table understated the solver by
leaving them out. At difficulty 33 (1000 positions), against 52 446 324
nodes and 17.25 s with all rules and the tempo table
(`bench-config.txt`):

| added flag | nodes | ratio | time ratio |
|---|---|---|---|
| `--vcf-or 4` | 42 199 807 | 0.805 | 0.866 |
| `--vcf 4` (null move) | 42 183 845 | 0.804 | 0.906 |
| `--vcf-or 4 --vcf-sib` | 41 112 360 | 0.784 | 0.858 |
| `--vcf-or 4 --vcf-sib --twothreats` | 40 272 213 | 0.768 | 0.817 |
| the same plus `--dist-order 4 --narrow 4` | 38 453 283 | **0.733** | 0.818 |
| `--vcf-sib` alone | 52 446 324 | 1.000 | — |
| `--twothreats` alone | 51 320 312 | 0.979 | — |
| `--claimeven` alone | 52 446 324 | 1.000 | — |
| `--etc 64` | 40 410 147 | 0.771 | 1.81 (773 ns/node) |

`--vcf-or` is the single largest ordering-or-pruning gain measured anywhere
in this repository: **20 % fewer nodes and 13 % less time on its own**.
`--vcf-sib` does nothing by itself (it needs a forcing refutation to replay,
which only `--vcf-or` produces) and adds 2 % on top of it. `--vcf-or` in
2–8 is flat, so the depth is not tuned to the sample. `--etc 64` saves as
many nodes as the forcing options but costs 2.4× per node, so it loses in
time.

Over the whole difficulty range the configuration
`--vcf-or 4 --vcf-sib --twothreats --dist-order 4 --narrow 4` gives
**5.31× fewer nodes and 1.63× less time than Romen's configuration**,
against 3.95× and 1.42× for the rules-and-tempo-table configuration the
README documented, with identical X-win counts at every difficulty (see the
table in the top-level README).

## How much it is worth in the proof regime, and how deep to go

The 24 proof positions of ideas 45–53 (12 stones, LDS `dds3`, seed 0), with
the other job flags fixed and only the forcing options varied
(`proof-regime.txt`, `proof-regime.py`), against the job setting
`--vcf-or 4 --vcf-sib`:

| | runs | nodes: geo | total | better on | ns/node |
|---|---|---|---|---|---|
| no forcing options at all | 24 | **2.65** | **7.95** | 2 of 24 | 316 |
| `--vcf-or 4 --vcf-sib` (jobs) | 24 | 1.00 | 1.00 | — | 441 |
| `--vcf-or 8 --vcf-sib` | 24 | 0.825 | 1.002 | 19 of 24 | 482 |
| `--vcf-or 12 --vcf-sib` | 24 | 0.825 | 1.002 | 19 of 24 | 482 |
| + `--vcf 4` (must-play) | 24 | 0.989 | 0.978 | 18 of 24 | 452 |
| + `--vcf 8` | 24 | 0.992 | 0.990 | 17 of 24 | 454 |

**The forcing options are worth 2.65× on the median and 7.9× in total**,
against 1.24× on the endgame benchmark. They matter far more in the regime
the proof jobs actually run in, and they are by far the largest single factor
measured anywhere in this repository. Even the per-node cost they add (441 ns
against 316 ns, +40 %) is repaid several times over.

Their value is itself heavy-tailed, and the tail is the interesting part.
`…79ac` costs 6.51·10⁹ nodes without them against 3.07·10⁸ with — **21×** —
which alone sets the 7.9× total; the next largest are 3.1× and 2.2×, and two
positions are faster without them. `…79ac` is the position where idea 53
found the corridor ending in a *refuted* X move: the forcing search is what
lets the solver abandon it quickly, and without it the search flounders
there. The 21× is the same phenomenon idea 53 measured, seen from the cost
side.

**Going deeper than 4 does not pay.** Depth 8 improves the median by 17.5 %
and leaves the total at 1.002 — the familiar split of idea 52 — while costing
9 % more per node (482 against 441 ns), so in wall time it is a small loss.

**Depth 8 is nearly the ceiling.** Depths 8 and 12 give identical node counts
on 18 of 24 positions and differ by fewer than 300 nodes out of 10⁸ on the
other six, so forcing sequences longer than 8 plies are essentially never
found at 12 stones. That matches idea 53's measurement from the other
direction: the corridor each proof opens with is 3–4 X moves, i.e. 6–8 plies.
The forcing search and the corridor are the same object seen twice.

**Must-play pruning adds nothing here.** `--vcf 4` on top of the job setting
saves 2.2 % of nodes and costs 2.5 % per node, so it is a wash — unlike on
the endgame benchmark, where `--vcf 4` alone gave 0.804. The jobs should
stay at `--vcf-or 4 --vcf-sib` with no `--vcf`.

## Measurements under df-pn

`bench.sh` (df-pn with probes 1024 and full rules; geometric means of
the speedup; the four proof jobs were running alongside, so times carry
noise of about ±5 %).

Small set (`set_small.txt`: 20 random-play positions at 18–27 stones plus 3
line positions, 10⁶–4·10⁸ nodes each):

| options | nodes | time |
|---|---|---|
| `--vcf 2` (null move only; 4-position pilot) | 1.33x | 1.06x |
| `--vcf-or 1` | 1.60x | 1.41x |
| `--vcf-or 2` | 1.70x | 1.47x |
| `--vcf-or 3` | 1.73x | 1.51–1.54x |
| `--vcf-or 6` | 1.73x | 1.48x |
| `--vcf-or 3 --vcf 3` | 1.85x | 1.26x |
| `--vcf-or 3 --vcf-sib` | 1.94x | 1.48–1.56x |
| `--vcf-or 3 --vcf-sib --vcf 2` | 1.86x | 1.35x |
| **`--vcf-or 4 --vcf-sib`** | **1.98x** | **1.55–1.62x** |
| `--vcf-or 5 --vcf-sib` | 1.92x | 1.47x |
| `--vcf-or 8 --vcf-sib` | 1.90x | 1.39x |

Per position the gain ranges from 0.6x to 15x (the 12-stone line
position `0fc3484b79a2`: 1.0·10⁷ → 3.5·10⁵ nodes).

With `--eps 2.0` (the setting of the proof jobs; the table above uses the
default 0.25): `--vcf-or 4 --vcf-sib` gives 1.89x nodes, 1.42x time.

Medium set (`set_medium.txt`: 10 random-play positions at 18–23 stones and
`0fc3484b79a065`, 5·10⁷–4·10⁸ nodes): `--vcf-or 4 --vcf-sib` gives
**1.37x nodes, 1.16x time**. Per position 0.81–2.25x in time.

One larger position, `0fc3484b79ac` (1.7·10⁹ nodes): baseline 410 s, with
`--vcf 2` 345 s, with `--vcf-or 4 --vcf-sib` 592 s (2.0·10⁹ nodes). At this
size, df-pn's path through the tree changes chaotically with every change
to the probes (idea 15), so single positions say little.

## Findings

* **Forcing sequences are real but already mostly found.** Ordering puts
  forcing moves first (Romen's heuristic scores them 1000), so the search
  usually finds the same wins. The gain comes from the narrowness of the
  forcing-only search: it reaches depth 3–4 without exploring the quiet
  moves. The cost per node rises by only about 10 %.
* **The null move (must-play region) prunes a lot but costs more than it
  saves.** Only 17 % of defender nodes have a null-move forcing win, and
  running the forcing search at every defender node is expensive.
  Replaying the sibling's sequence (`--vcf-sib`) prunes the same moves
  almost for free.
* **The gain shrinks with problem size:** about 1.55x at 10⁶–10⁸ nodes,
  1.16x at 10⁸–4·10⁸, inconclusive beyond. Tactics alone do not close the
  gap between the deep positions and the parity rules. The wins there that
  cost the most combine forcing moves with zugzwang, and the rules cannot
  end a pure forcing sequence: every defender-to-move position in it has
  an open attacker threat.

Verdict: a sound, modest engine gain (1.2–1.6x on small and medium
problems), not a change in the growth rate. Not enabled in the running
proof jobs; `--vcf-or 4 --vcf-sib` is the setting to use for new ones.
