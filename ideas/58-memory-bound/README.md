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

## What this says about solving the 8-stone position here

**54.6 M nodes/s aggregate is 1.96·10¹¹ nodes/hour, or 4.7·10¹² nodes/day.**
The 8-stone position needs the ten open replies at `0fc3484b7`; the six proven
ones cost 0.5–5.9·10¹¹ nodes each, and `75`–`78` each reached ~1.6·10¹²
without finishing.

| per open reply | total | wall time on this machine |
|---|---|---|
| 5·10¹² | 5·10¹³ | **~11 days** |
| 2·10¹³ | 2·10¹⁴ | ~6 weeks |
| 10¹⁴ | 10¹⁵ | ~7 months |

Against the estimate made before this session's fixes (~2·10¹² nodes/day,
"3 weeks to 1.5 years"), the combination of idea 56 (2×), the discrepancy
search now actually enabled in `job.sh` (~1.6×) and idea 43's tables (1.11×
plus the concurrency they unlock) moves the first row from "about a month" to
**under two weeks**. The heavy tail is unchanged and still decides it: one
reply behaving like `…79ac` without forcing sequences (21×, idea 19) would
dominate the whole run.

## Files

* `measurements.txt`: the annotate output, the knob comparison and the
  scaling runs.
