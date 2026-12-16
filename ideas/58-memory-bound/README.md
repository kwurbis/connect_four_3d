# 58 The solver is memory-bound, and what that implies

After idea 56 removed the BMI2 mistake, `Solver::search_body` was 61 % of the
profile and the natural next step was to look inside it. The answer changes
how the remaining speed questions should be asked.

## Two instructions are 86 % of `search_body`

`perf annotate` on the job configuration (`…777756c85ceb`, 17.1 M nodes),
share of samples within the function:

| share | instruction | what it is |
|---|---|---|
| **48.4 %** | `mov %r9,(%r10)` | a **store** into the transposition table |
| **38.6 %** | `mov (%r8,%r10,1),%r12` | a **load** from the transposition table |
| 8.6 % | `cmp $0x4,%esi` | |
| 7.5 % | `vpsrlvq %ymm13,%ymm3,%ymm4` | the AVX2 line kernel of idea 16 |
| 7.4 % | `mulx %r9,%rdx,%rdi` | the table hash |
| 6.4 % | `prefetcht0 (%rdx,%rax,1)` | the table prefetch |

One store and one load dominate, with the hash and the prefetch beside them.
By source line the same picture: 42 % of the whole run sits in SSE2 intrinsics
inlined into `search_body` — the `u128` line-set masks — against 7.5 % in the
AVX2 kernel that idea 16 optimised.

**The solver is memory-bound on the transposition table, not compute-bound.**

## It explains three earlier results

* **PGO lost 6–13 %** (idea 57). Profile-guided layout optimises instruction
  fetch and branch prediction; neither is the bottleneck.
* **Smaller tables won 11 %** (idea 43) with the node count unchanged. That is
  exactly what a memory-bound search does when its working set shrinks.
* **The vectorised kernels of idea 16 gave 1.3×**, not more, although they cut
  41 % of instructions. Instructions were never the constraint.

## The memory knobs are already tapped

| | `…777756c85ceb` | `…79a3` |
|---|---|---|
| default (prefetch on) | 2.60 s | 1.85 s |
| `--no-prefetch` | 2.65 s | 1.87 s |
| `C43D_PN_POLICY=1` | 2.59 s | 1.87 s |

The prefetch is worth about 2 % and the replacement policy nothing. Huge
pages are already applied (idea 57), the table sizes are at the bottom of
their curve (idea 43), and the bucket layout is already one cache line for the
df-pn table. Anything further has to reduce the *number* of table accesses or
the *size of an entry*, which is real engineering rather than a flag.

## The upside: it parallelises almost for free

Memory-latency-bound work overlaps well, because a stalled job leaves the
load/store units free for another. Throughput on this machine (20 threads,
`--pn-mb 512 --tt-mb 64`, 40 M nodes per job, same position with different
seeds):

| concurrent jobs | wall | aggregate | per job | efficiency |
|---|---|---|---|---|
| 1 | 6.44 s | 6.21 M nodes/s | 6.21 M/s | — |
| 5 | 7.14 s | 28.0 M/s | 5.60 M/s | 90 % |
| 10 | 9.79 s | 40.9 M/s | 4.09 M/s | 66 % |
| 16 | 11.73 s | **54.6 M/s** | 3.41 M/s | 55 % |

Sixteen jobs deliver **8.8× one job**, far above the ~4.4 "real cores" a
compute-bound workload would get from 6 P-cores plus 8 E-cores. This is why
the smaller tables of idea 43 matter twice: they cut the per-job memory from
~2.6 GB to ~0.7 GB, so sixteen jobs fit in 15 GB at all.

## Attacking the 48 % store directly: it does not work

If a table store is half the search, the obvious move is to store less.
`--tt-min-work W` makes `NormTT::put` skip results whose work exponent is
below `W`, i.e. positions settled in fewer than 2^W nodes — nearly free to
recompute, and each store costs a write into a cold line and can evict
something valuable. This is the standard depth-preferred replacement idea.

On `…79ac` it looked excellent: **0.81× the time and 0.82× the nodes** at
W = 4, fewer nodes because the cheap entries stop evicting expensive ones.
On eight positions it is a clear loss (`store-filter.txt`, W = 4 against
W = 0, seed 0):

| position | nodes | time |
|---|---|---|
| `…7f20e225c157` | 3.10× | 3.06× |
| `…79a4` | 1.54× | 1.49× |
| `…75119c02fd` | 1.40× | 1.37× |
| `…7d0c7095c0` | 1.30× | 1.21× |
| `…7a9d23cb80a8` | 1.13× | 1.11× |
| `…79a7` | 1.09× | 1.06× |
| `…777756c85ceb` | 1.06× | 1.03× |
| `…79ac` | **0.82×** | **0.81×** |
| **total** | **1.29×** | **1.26×** |

Seven of eight are worse. The cheap entries are worth storing after all:
they are re-hit often enough that recomputing them costs more than the store.
W = 5 and W = 6 are worse still, W = 1 changes nothing (no entry has work 0).
The flag stays in, default 0, because it costs nothing when off and the one
position it helps is instructive.

This was very nearly published as a 1.2× win off a single position — the same
trap as ideas 48 and 51, caught this time before writing it down rather than
after (idea 52's reading guide).

So the 48 % store is not reducible by filtering. What is left is reducing the
*number* of lookups per node or the *entry size*, both of which change the
search rather than tune it.

## What this says about solving the 8-stone position here

**54.6 M nodes/s aggregate is 1.96·10¹¹ nodes/hour, or 4.7·10¹² nodes/day.**
Single-job speed is 6.2·10⁶ nodes/s, against the 2.5·10⁶ per core that
`RUNNING.md` quotes from the cloud machine — 2.5× from the BMI2 fix and the
faster CPU together.

What the 8-stone position needs is the ten open replies at `0fc3484b7`. The
recorded costs:

| | nodes |
|---|---|
| the six proven replies | 0.5, 1.8, 2.7, 3.0, 4.3, 5.9 ·10¹¹ (median ~2.8·10¹¹) |
| `75`–`78`, stalled | each passed **7·10¹¹** without finishing |
| `7a`–`7f` | never attempted |

The four stalled ones are therefore at least 1.2× the hardest proven reply,
with no known ceiling. The six untried ones were not selected for difficulty,
so the proven distribution is the best guide for them.

| | estimate | at 4.7·10¹² nodes/day |
|---|---|---|
| six untried at ~3·10¹¹ each | ~2·10¹² | half a day |
| four stalled at 1.2–6·10¹² each | 5–24·10¹² | 1–5 days |
| **total** | **7·10¹²–2.6·10¹³** | **1.5–5.5 days** |

**The tail is the whole risk, and it is not small.** At 12 stones the same
position's replies spanned 1.4·10⁶ to 3.5·10¹⁰ — a factor of 25 000 — and
`…a8` only fell to a dedicated run on one X move after ~1.5·10¹¹ wasted on
whole-position attempts. One of the ten behaving that way turns days into
months. The estimate above is what it costs if none of them does.

*Correction.* Earlier notes in this session put the stalled replies at
~1.6·10¹² each and the total at 5·10¹³, giving "about eleven days". That
figure came from a session summary, not from the repository; `RUNNING.md`
records 7·10¹¹. The corrected lower bound is days rather than weeks, and the
upper end is still open.

## Files

* `measurements.txt`: the annotate output, the knob comparison and the
  scaling runs.
