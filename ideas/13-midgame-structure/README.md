# Idea 13 — What makes the middle game expensive?

Code: `analyze.rs` (`cargo run --release --example midgame -- <moves> <stones> [show]`),
results in `results.txt`. The solver can record every position with a given
number of stones that it had to *search*, meaning no rule and no table hit
settled it, together with the size of its subtree (`Solver::sample_moves`).

## Measurement

Proof of the 12-stone line position `0fc3484b79a2` (X wins, 2.8·10⁷ nodes).
Searched positions at a few depths (capped at 200,000 samples):

| stones | searched positions | share of all nodes below them | X wins / X fails (nodes) | Allis' rules would settle |
|---|---|---|---|---|
| 31 | 2,650 | 90 % | 24.5 M / 0.4 M | 0.2 % of the nodes |
| 35 | 25,043 | 88 % | 22.8 M / 1.3 M | 0.5 % |
| 41 | ≥ 200,000 | ≥ 66 % | 15.0 M / 3.3 M | 0.7 % |
| 45 | ≥ 200,000 | ≥ 20 % | 4.4 M / 1.0 M | 0.3 % |

Subtree sizes are spread over many orders of magnitude. At 41 stones,
almost all searched positions need fewer than 4,000 nodes, and half need
fewer than 32.

## Findings

* **The cost is the number of positions, not hard individual positions.**
  The proof contains thousands of distinct X-win positions at 31–35 stones
  and hundreds of thousands at 41–45, nearly all quick tactical wins. They
  come from O's many ways of delaying the loss. Each needs its own short
  proof, and none of them is similar enough to another to be merged (idea 12).
* **Static knowledge does not reach them.** Allis' cover search (idea 9),
  the strongest static rule set we have, would settle under 1 % of the
  nodes at every depth. The X wins here are tactical: short forced sequences
  ending in double threats, or odd threats with column parity that only
  becomes decisive a few moves later.
* **Wasted work is small.** Subtrees where X fails (X trying a non-winning
  move that must be refuted) take 2–20 % of the nodes. Perfect move ordering
  could save little; idea 7 measured about 1.6x.

Taken together: the proof of a 12-stone position is intrinsically wide, and
neither knowledge, merging nor ordering shrinks it by much. That fixes the
cost per leaf at the opening-level frontier (idea 11).
