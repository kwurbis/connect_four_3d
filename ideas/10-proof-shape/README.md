# Idea 10 — The shape of X-win proofs

Code: `experiment.rs` (`cargo run --release --example proof_shape -- <moves> [min_nodes]`),
results in `results.txt` (computed with the fixed tempo key).

## Question

How much of a proof's cost sits at defender (O) nodes, and how is it spread
over O's alternatives? If one O reply carries nearly all the work, proofs
grow slowly toward the opening. If many replies are hard, they grow fast.

## Method

Walk down the proof of an X-win position:
* at X nodes, solve every move and take the cheapest winning one;
* at O nodes, solve every reply separately with a fresh table, then follow
  the most expensive one.

The effective branching factor at an O node is (sum of reply costs) /
(largest reply cost).

## Results (two hard-suite positions)

```
c4518ec6050c7b73643b (20 stones, 6.5 M nodes with the normal solver)
20 X: 7 winning moves of 16, cheapest 1.45 M nodes
21 O: b_eff 1.00   (one reply 1.45 M, all others 1 node: forced)
23 O: b_eff 1.00   (forced)
25 O: b_eff 1.85   [287k 164k 78k 1.8k, rest < 5]
27 O: b_eff 1.00   (forced)
29 O: b_eff 3.36   [164k 132k 126k 76k 53k, rest < 50]
31 O: b_eff 2.58

c3deb556ed42af701c46e1dc (24 stones, 35 M nodes)
25 O: b_eff 1.00   (forced)
27 O: b_eff 3.53   [12.7M 10.8M 6.8M 4.5M 2.3M 2.3M 1.4M 1.1M 1.0M 0.6M 0.4M 0.3M 0.2M 0.2M]
29 O: b_eff 1.14
31 O: b_eff 1.11
```

## Findings

* **Many O nodes are forced.** X makes a threat, and every other O reply
  loses in one move. These levels cost nothing extra, so lines rich in
  threats grow slowly. That explains the very small growth along the forced
  part of the line in idea 11.
* **At unforced O nodes, b_eff is about 1.1–3.5.** The costs fall off
  roughly geometrically; a handful of replies carry most of the work.
* **The choice of X move matters a lot.** At the 20-stone root, the cheapest
  winning move costs 1.45 M nodes, while the normal solver spends 6.5 M on
  the position. A perfect "cheapest win" oracle would save about 4.5x here.
  The ordering-oracle experiment (idea 7) measured about 1.6x on average.
* **Consequence for the opening.** Near the empty board, O has about 15
  unforced replies, and each needs its own proof. Idea 11 measures what that
  means in practice.

## Where a 12-stone proof spends its nodes (`depth_profile_0fc3484b79a2.txt`)

Proof of `0fc3484b79a2` (12 stones, X wins, 2.8·10⁷ nodes):

| stones | 12–17 | 18–23 | 24–29 | 30–35 | 36–41 | 42–47 | 48–53 | 54–63 |
|---|---|---|---|---|---|---|---|---|
| share of nodes | 1 node per level | < 0.01 % | 0.02 % | 0.6 % | 8.6 % | 39.7 % | 43.6 % | 7.5 % |

The proof is a single line down to about 18 stones: O's replies are forced,
or refuted at once by table hits. After that it widens by about 1.55x per
ply up to 48 stones. Three quarters of the nodes have 44–53 stones. A rule
that settled positions at 40 stones would remove about 90 % of this proof,
but the existing rules only fire around 44–52 stones. Allis' cover search
fires no earlier either (idea 9).
