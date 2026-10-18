# Idea 16 — Making each node cheaper, and other engine-level tries

Profile (callgrind, df-pn with probes on `0fc3484b79a2`, 5.2 M nodes,
10.9·10⁹ instructions, ~2,100 per node): knowledge rules ~55 % (pairing
with aftereven 29 %, odd-threat rules 25 %), table keys ~31 %, the rest
search bookkeeping.

## What worked (in the main code, identical search trees)

* **Exact pre-filter for the zipping rules** (`solver::zip_feasible`).
  The rules match columns with an odd number of empty cells in pairs and
  search over all matchings; only 7–16 % of those searches succeed. An
  attacker line that meets the empty cells of only one odd column can only
  be blocked by that column's vertical pair, so the column must have 3
  empties and the line must contain the cell two above its lowest empty
  cell. A line meeting exactly two odd columns, with no vertical-pair
  escape, forces those two columns to be matched, and conflicting forced
  partners are infeasible. This rejects 76–86 % of the matching searches
  before they start. Test `solver::zip_filter_is_exact`: all seven rule
  variants agree with and without the filter on 60,000 random positions.
* **Vectorizable line kernels.** `ntt::live_cells` and
  `board::threat_cells` loop over 16 fixed lanes (13 direction groups,
  zero-padded) instead of the group array, so LLVM uses AVX-512 variable
  shifts: 87 → 17 ns and 74 → 14 ns (`bench.rs`, example `kernel_bench`).
  Test `board::lane_tests`.

Together: 10.9 → 8.8·10⁹ instructions on the profile run, and wall time
1.07–1.27x better on three benchmark positions with identical node counts.
Soundness: full test suite plus the differential stress test (20,000
positions, full rules + tempo table against plain search, no mismatch).

## What did not help

| idea | result |
|---|---|
| per-column key encoding with two 64-bit accumulators | 25 ns either way |
| pass-move pruning (`--passes`) in probes | ±0 % nodes |
| enhanced transposition cutoffs in probes (`--etc 32/44`) | ±1 % nodes |
| Allis' full rule set at df-pn nodes only (`--dfpn-allis`) | settles 0–65 nodes, ±10 % (noise) |
| smaller probe table (table latency) | 64 MB vs 768 MB: 2.67 vs 2.35 M nodes/s, but node counts change chaotically with the size |

Huge pages are active (THP, about 2.6 GB per run), so what remains of the
table cost is cache misses. Prefetching would need child keys early, at
about the cost it saves.

## Portfolio runs sharing settled results

`--share FILE --share-from FILES`: every `--checkpoint-secs`, a run writes
its settled table entries (work ≥ 2^14) and imports the other runs'.

* **Upper bound:** a run seeded with the settled mid-size subtrees
  (2^14–2^21 nodes) of a *finished* run of another setting needs
  2.3 M nodes instead of 50 M and 92 M (`1836787f365ed977a48d`). Different
  settings end up proving largely the same subtrees.
* **Live exchange** (three settings concurrently, exchange every 2 s):
  time to the first proof 21.6 / 23.7 s against 21.1 / 20.7 s without
  exchange. While the runs are in progress, the subtrees one run has
  settled are ones the others would have settled quickly anyway. No gain.
