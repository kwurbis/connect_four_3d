# Idea 36 — Proof-relative zones between sibling O replies

Question: can a proof for one O reply settle its siblings? Literature:
relevance zones (Thomsen's lambda search; Wu & Lin, Connect6, 2010; Shih,
Wu et al., Go, AAAI 2022), Hex must-play regions, Kawano's simulation
(1996). Code: `examples/zones.rs` (own plain solver without rules, per-side
line sets), positions from random no-blunder games after `0fc3484b7`.

## A/B — Zones that are dead for O (sound by construction)

At an O node, call a reply *O-dead tempo* if its cell and every cell above
it lie only on lines that already hold an X stone. Relaxation: X gives up
every line through such regions. Then they are dead for both sides, and by
tempo pooling (idea 1, Theorem 2) all such replies have the same relaxed
value; fewer X lines and the same O lines means a relaxed X win is a real X
win. One relaxed proof settles the whole group.

`zones 0fc3484b7 200 1 300000 41`:

| stones | O-dead tempo replies per O node | O nodes with ≥ 2 |
|---|---|---|
| 9–33 | 0.00–0.03 | 0 % |
| 35–41 | 0.06–0.24 | 1–6 % |
| 43–49 | 0.4–0.85 | 9–19 % |
| 51–61 | 0.9–1.07 | 26–33 % |

Groups at 41–61 stones: 93; all members real X wins in 43; relaxed proof
succeeds in 39 of them (91 %), at about half the nodes of solving the
members one by one. Unsound cases: 0. Verdict: sound, but it exists only
late, where positions are cheap anyway. At 10–30 stones nothing applies:
O's lines are almost all still open, so every zone is the whole board.

## C — Kawano's simulation: replay a sibling's whole proof

Replay the X strategy of a proven sibling (its winning X move in the
corresponding position, O stone swapped) and search every O move; sound by
construction. `zones 0fc3484b7 300 2 1000000 99 27` (1 in 4 O nodes without
an open X threat; plain solver, budget 10⁶ nodes per reply):

| stones | proven siblings | cheapest proof as donor: siblings (nodes) | any proven sibling as donor: siblings (nodes) |
|---|---|---|---|
| 27 | 60 | 30 % (0.0 %) | 83 % (0.0 %) |
| 29 | 252 | 22 % (0.0 %) | 74 % (13.6 %) |
| 31 | 284 | 23 % (3.1 %) | 64 % (22.7 %) |
| 33 | 330 | 14 % (1.6 %) | 64 % (19.3 %) |
| 35 | 217 | 17 % (4.8 %) | 69 % (12.1 %) |
| 37 | 212 | 14 % (0.0 %) | 54 % (24.4 %) |
| 39 | 262 | 25 % (2.2 %) | 67 % (11.1 %) |
| 41–47 | 567 | 8–24 % (0–1.5 %) | 54–70 % (1–2 %) |

"Nodes" = share of the real search cost of the covered siblings. Most
siblings are covered, but they are the cheap ones: the expensive siblings
are exactly those whose proof does not transfer. Upper bound (any donor,
order ignored, cost of failed replays not counted): 11–24 % of the work
at 29–39 stones. The real solver already shares part of this through the
table, the killer move and `--vcf-sib`; idea 15 found sibling hints
negative at 12 stones.

## Verdict

Negative for the goal. Both zone kinds are sound, but neither carries a
proof across siblings where it matters: strict zones need O-dead cells
(none before ~35 stones), and simulation saves at most ~10–25 % of the
work at 29–39 stones (a constant factor). Nothing transfers at the
10-stone level of idea 11.

## D — Sharing settled entries between siblings (`--share-in`)

Donor runs with `--share-out --share-min-work 1` (all settled df-pn
entries), targets with and without `--share-in` (settings of the proof
jobs: full rules, probes 1024, eps 2.0, mobility, `--vcf-or 4 --vcf-sib`):

| target | donor | without | with |
|---|---|---|---|
| `0fc3484b79a2` | `…79a1` (4,044 entries) | 34,100 | 34,100 |
| `0fc3484b79a3` | `…79a1` | 11,537,225 | 11,537,225 |
| `0fc3484b79a4` | `…79a1` | 122,065,294 | 122,065,294 |
| `0fc3484b79a4` | `…79a1` + `…79ac` (106,023 entries) | 122,065,294 | 158,121,559 (+30 %) |

Identical counts mean no seeded entry was ever hit; with the larger donor
the seeded entries only moved df-pn onto another path. Reasons: only the
df-pn layer is shared (about 0.1 % of the nodes; the probes have their own
table), and exact transpositions between siblings are rare. Negative.
