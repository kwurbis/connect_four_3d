# Idea 23 — Gravity and tempo structure: smaller tries

Code: examples `tempo_stats` and `late_open` (this folder); `Config::depth_limit`
and `c43d dfpn --probe-depth K` (probes stop K stones below their root and
report "unsolved" instead of a result, three-valued in `Solver::unknown`).

## Pure tempo moves are rare

The table key pools the dead cells at the top of columns (pure "pass"
moves) and keeps only their number. If many such moves existed, only the
parity of their number would matter, which could merge more positions.
`tempo_stats` on the searched positions of the proof of `0fc3484b79a2`:

| stones | 40 | 44 | 48 | 52 | 56 |
|---|---|---|---|---|---|
| positions with ≥ 1 pooled tempo move | 0.2 % | 1.2 % | 5.3 % | 15.7 % | 26.8 % |
| mean dead empty cells | 0.04 | 0.10 | 0.20 | 0.31 | 0.46 |

Almost every empty cell is on a live line until very late, so tempo parity
tricks have nothing to merge where the work is.

## Cutting the probes by depth

Probes limited to K stones below their root (`--probe-depth`), on
`0fc3484b79a8652e8` (baseline 1.31·10⁸ nodes, 36 s): K = 6: 3.0·10⁸ nodes,
137 s; K = 10: 8.7·10⁸ nodes, 309 s. Much worse: the probes' strength is
that they reach the endgame, where the rules and tactics settle things.

## Static rules and table only above some depth

`--rules-max` 52–58 and `--tt-max` 56–58: within ±10 % on
`0fc3484b79a8652e8`, between 0.8x and 1.6x on `7c2f49f3654531d8761caee216`
(df-pn path noise). No consistent gain.

## Iterative widening inside the probes

The depth-first solver can widen at attacker nodes (every move gets a
budget that grows 4x per round, `--probe N --probe-budget B` for nodes with
fewer than N stones). On the small set of idea 19, against
`--eps 2.0 --vcf-or 4 --vcf-sib` (geometric means; total time over the set):

| setting | nodes | time | total time |
|---|---|---|---|
| `--probe 64 --probe-budget 16` | 0.63x | 0.64x | 0.28x |
| `--probe 64 --probe-budget 32` | 0.97x | 0.89x | 0.64x |
| `--probe 64 --probe-budget 64` | 1.15x | 0.96x | 0.75x |
| `--probe 44 --probe-budget 16` | 1.04x | 0.94x | 0.75x |
| `--probe 40 --probe-budget 32` | 1.45x | 1.21x | 0.92x |

Single positions gain up to 10⁴x (`cba45e1a4cf04a8587`: 1.1·10⁷ → 381 nodes)
or lose up to 8x. The best setting is faster in the typical case but slower
in total, because the big positions get worse. Not adopted.

## Late positions the rules leave open

`late_open` prints searched X-win positions at 51 stones. Typical: an X
zugzwang threat at z = 2 and threats at z = 3, against O threats at z = 3 in
the same or neighbouring columns, so the outcome depends on who must play
below whose threat first. The rules handle one parity argument at a time;
these need the interplay of several.
