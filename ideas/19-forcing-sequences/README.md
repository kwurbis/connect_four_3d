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

## Measurements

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
