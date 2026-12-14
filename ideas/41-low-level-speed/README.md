# Idea 41: how much do SIMD, cache locality and compiler tricks still buy?

Follow-up to idea 16 (which already added AVX-512 line kernels, pdep/pext
keys, table prefetching, huge pages; build: `target-cpu=native`, fat LTO,
1 codegen unit, panic=abort). Reference runs, job settings, `--pn-mb 256
--tt-mb 256`, 4-core Xeon VM (AVX-512, L2 2 MB/core, L3 480 MB):
`0fc3484b79a1` (9.7 M nodes) and `1836787f365ed977a48d` (49.8 M nodes).

## Profile (callgrind, AVX2 build, `…79a1`)

19.9·10⁹ instructions, ~2,050 per node. Exclusive cost:

| part | share |
|---|---|
| `search_body` (search loop, inlined helpers) | ~31 % (20 % solver.rs, 7.7 % board.rs inlined, rest library) |
| **`memset`** | **15 %** |
| table keys (`ntt`, `key_sym`) | ~19 % |
| `lines_within` | 7 % |
| knowledge rules (pairing/aftereven, forcing, odd threats, zip) | ~12 % |

The `memset` came from `zstatic::Static::new`: every df-pn probe builds a
new `Solver`, and each one zeroed a 393 KB memo (2^14 × 24 bytes) for a rule
that these jobs never call. **Fixed: the memo is allocated on first use.**
Node counts identical; test suite passes. Wall time −3 to −6 %
(`…79a1` 2.01–2.07 → 1.98–1.99 s, `1836787…` 11.6 → 10.7–11.0 s; valgrind
over-counts `rep stosb`, so the real gain is smaller than 15 %).

## SIMD width

The same code built for AVX2 only (`x86-64-v3`) runs exactly as fast as the
AVX-512 build (2.02–2.03 s vs 2.01–2.07 s). The vector kernels are no longer
the bottleneck; wider SIMD buys nothing more.

## Cache locality (probe table size)

Time per node for table sizes from cache-resident to far beyond L3
(node counts change with the size, so the per-node time is compared):

| probe table | `…79a1` ns/node | `1836787…` ns/node |
|---|---|---|
| 8 MB | 187 | 192 |
| 32 MB | 198 | 210 |
| 128 MB | 199 | 218 |
| 512 MB | 210 | 229 |
| 1536 MB | 211 | 221 |

Even a table that lived entirely in cache would save only ~10–20 % per node.
At ~2,000 instructions in ~200 ns the core already runs at roughly 3
instructions per cycle: the solver is compute-bound, not memory-bound.

## Profile-guided optimisation

PGO (LLVM `-Cprofile-generate/-use`) makes it **slower**: 2.20 s and
12.7 s with a profile from other positions, 2.24–2.32 s even with a profile
from the measured position itself (vs 2.05 s). Dropped.

## Conclusion

| lever | measured / estimated gain |
|---|---|
| lazy memo (done) | 3–6 % |
| wider SIMD (AVX-512 vs AVX2) | 0 % |
| perfect cache locality | ≤ 10–20 % (upper bound) |
| PGO | −10 % |
| further micro-work (incremental threat/line state instead of recomputing, cheaper keys) | maybe 1.2–1.5x, with real effort |

Low-level engineering has maybe 1.2–1.5x left in total. For comparison:
seed variance of a single proof is 1.5–7x (idea 39), more cores scale
almost linearly per independent reply (idea 11), and the knowledge rules
are worth orders of magnitude.
