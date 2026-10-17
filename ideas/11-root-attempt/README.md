# Idea 11 — Solving backwards along a line

Goal: find out how fast proofs grow toward the opening by proving earlier and
earlier prefixes of one game, and push as far toward the empty board as the
growth allows.

Tools: the job-level proof-number driver (`src/driver.rs`, `c43d driver`)
with the full rule set, and a cumulative log of proven positions
(`results/line/log.txt`). The log is re-read on start and seeded into the
transposition table, so later runs reuse every earlier result.

```
R="--pairing --oddthreat --oddthreat2 --xae --aftereven --twothreats --table tempo --etc 40"
c43d driver <prefix> $R --tt-mb 6144 --threads 3 --guided --expand-after 268435456 --log results/line/log.txt
```

## Soundness first

A proof of an opening position rests on billions of rule applications and
table lookups. Before trusting any result, a differential stress test
(`stress.rs`) compares, on random positions with 36–47 stones and for both
attackers:

* full rules + tempo-pooled table
* plain search with plain exact keys
* the parallel (ABDADA) solver on a shared table

**It found a real bug.** The tempo-pooled key was not injective: a column
whose dead top run sat above an empty live cell was encoded with an
occupancy gap. Details in `ideas/01-dead-cell-normalization`. Earlier line
results computed with that key were discarded (`results/line/old_unsound/`)
and every line result below was recomputed with the fixed key.

Results with the fixed key (`stress_100k.txt`, `stress_parallel_20k.txt`):
100,000 positions with full rules + tempo key vs plain search, then 20,000
more that also check the parallel solver on 5,000 of them. No mismatch.
New unit tests: `ntt::tempo_tests::tempo_key_injective` and
`tempo_gap_regression`.

## The line

Line `0fc3484b79a94465` (16 moves, a fast game, not optimal play). Columns
`c = x + 4y`; X makes moves 1, 3, 5, …

| prefix (stones) | result | effort (nodes) | time | note |
|---|---|---|---|---|
| `0fc3484b79a944` (14) | X wins | 1.8·10⁹ | 7.5 min (3 threads) | includes the 16-stone subtree |
| `0fc3484b79a9` (12) | X wins | trivial | 0 s | X's 13th move threatens; O's reply is forced into the 14-stone position |
LINE10
