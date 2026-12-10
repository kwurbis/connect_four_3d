# Idea 38 — A "dumb" solver for GPUs?

A GPU thread can run a plain alpha-beta with a fixed stack, no table and no
rules (immediate win, forced block, not below an opponent threat, fixed
column order). How many more nodes does it need than the real solver?
`examples/dumb.rs` (positions from random no-blunder games after
`0fc3484b7`, X to move, no immediate threat; real solver with the probe
settings of the proof jobs and a tempo table; values checked equal).

`dumb 0fc3484b7 15 3 300000000 200 52 48 44 40` (only positions the real
solver needs ≥ 200 nodes for):

| stones | positions | ratio dumb/real (geo-mean) | ratio of the sums | dumb nodes/s (one CPU core) |
|---|---|---|---|---|
| 48 | 10 | 41x | 96x | 1.8·10⁷ |
| 44 | 15 | 306x | 2,760x | 2.2·10⁷ |
| 40 | 15 (3 over 3·10⁸) | 3,400x | 6,200x | 0.6·10⁷ |

(On all random positions, `… 20 1 200000000 0 56 52 48 44`: 6x, 19x, 37x,
758x.) The gap grows by about 10x per 4 stones: the table and the rules are
worth more the further the end is.

## What a GPU would give

A dumb node is ~20x cheaper than a real one (1–2·10⁷ vs ~10⁶ per core).
Assume an optimistic 10¹⁰ dumb nodes/s per GPU. Against the real solver
that is worth ~10⁸ real nodes/s at 48 stones (~100 CPU cores), ~4·10⁶ at
44 (one 4-core machine) and less than the CPU from 40 stones down. So only
the leaves from ~48 stones on could go to the GPU. They hold ~78 % of the
probe work (idea 37), so by Amdahl's law the whole run gains at most ~4x,
realistically 2–3x, and only after turning the depth-first probes into a
batched, asynchronous search.

## Verdict

Conceivable, but a large rebuild for at most a constant factor of ~2–4x,
and no GPU is available here.
