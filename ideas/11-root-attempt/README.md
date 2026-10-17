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

STRESS

## The line

Line `0fc3484b79a94465` (16 moves, a fast game, not optimal play). Columns
`c = x + 4y`; X plays the even-numbered moves.

| prefix (stones) | result | effort (nodes) | time | note |
|---|---|---|---|---|
LINE
