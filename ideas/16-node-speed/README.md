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

* **Table-free column key** (`ntt::key_columns`): the 121-state column
  code equals Σ_z 3^z (occupied_z + X_z + 2·neutral_z), computed for all 16
  columns at once in byte lanes (`pdep`) and packed with `pext`.
  Bit-identical to the table version (test `key_columns_matches_table`,
  300,000 positions × 3 key modes × 8 symmetries), so checkpoints stay
  valid.
* **Vectorized `lines_within`**: 37.6 → 11.8 ns.

Together: 10.9 → 6.4·10⁹ instructions (−41 %) on the profile run; wall
time about 1.3x better on the benchmark positions, with identical node
counts.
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

## df-pn-level variants (all within the noise)

Nodes in millions, df-pn with probes 1024, ε = 2, mobility (baseline:
`…a1` 6.2, `…a2` 5.2, `c4518…` 7.1, `1836787…` 54.5).

| variant | `…a1` | `…a2` | `c4518…` | `1836787…` |
|---|---|---|---|---|
| Deep df-pn, absolute D = 30 / 45 / 64 | 223 / 49 / 23 | 39 / 23 / 29 | 3.2 / 1.7 / 7.5 | 129 / 29 / 105 |
| Deep df-pn, root-relative D = 8 / 16 / 24 | 6.2 / 40 / 176 | 5.2 / 36 / 33 | 2.1 / 3.1 / 1.3 | 79 / 238 / 33 |
| probe budget at O-to-move nodes ×¼ / ×4 | 12.4 / 11.0 | 5.9 / 28.8 | 5.8 / 52.8 | 95 / 29 |

Every variant wins big on some position and loses big on another. The
differences are of the same size as the spread over random seeds (idea 15:
4–44x), so none of them is an improvement; they are at best extra members
for a portfolio. Deep df-pn (Ishitobi et al. 2015; Zhang et al. 2017) is
`--deep D`, the probe factor is `--probe-def8 F` (eighths).

## Restarts that keep settled results

Against heavy tails (idea 15) the classic remedy is restarting with new
randomization and growing budgets. `restarts.sh` runs df-pn with budgets
2 M, 4 M, 8 M, … and a new seed each time, each run importing the settled
entries (work ≥ 2^10) of all earlier runs (`--share`, `--share-from`).
On `0fc3484b79a2` (single runs over 8 seeds: 2.6–115 M, mean 33 M), four
restart sequences took 75.4, 7.4, 47.8 and 3.6 M nodes: mean 33.5 M, the
same as single runs. The imported entries do not make the later runs
measurably cheaper, so the restarts only add a second lottery.

## Seeding a position with a finished sibling's settled entries

Siblings (positions differing only in O's 12th move) can share deep
positions once the differing stone is dead or pooled as tempo. Test: export
the 550,443 settled entries (work ≥ 2^8) of a finished proof of
`0fc3484b79ac`, import them into proofs of other siblings (same settings,
probe table 192 MB):

| position, seed | unseeded | seeded with `…ac` |
|---|---|---|
| `…a0`, seed 0 / 1 / 2 | 2.14 / 2.54 / 2.41·10⁹ | 0.95 / 2.30 / 3.84·10⁹ |
| `…a1`, seed 0 / 1 / 2 | 6.2 / 7.0 / 26.2 M | 6.3 / 6.9 / 26.9 M |
| `…a2`, seed 0 / 1 / 2 | 5.2 / 53.5 / 5.1 M | 5.1 / 50.5 / 5.1 M |

For the small siblings the imported entries change almost nothing (the
seeded runs follow nearly the same path), and for `…a0` the effect is
within the seed noise in both directions. No gain. (Also notable: the same
`…ac` proof cost 2.6·10⁸ nodes with a 256 MB probe table and 4.1·10⁹ with
192 MB — the heavy tails again.)

## Table-driven aftereven

`aftereven_refuted` now looks up a 76 × 16 table (per line and subset of
its empty cells) instead of looping over the cells; test
`aftereven_table_matches_loop` (100,000 positions). Only −0.8 %
instructions: most of its cost was the `lines_within` call. With the
instrumentation counters removed from the hot path the profile run is at
6.37·10⁹ instructions, about 1,220 per node.

## Table prefetching (now on by default)

While one child is searched, the next child's key is computed and its table
bucket prefetched; the child takes its key from the parent instead of
recomputing it (`Config::prefetch`, `--no-prefetch` to turn it off). Node
counts are identical (test `solver::prefetch_changes_nothing`). With a
768 MB table: benchmark suite (difficulty 32, 300 positions) 7.67 / 7.48 s
against 8.02 / 7.77 s, df-pn on `1836787f365ed977a48d` 35.98 / 32.66 s
against 36.90 / 33.85 s: about 3–4 % faster.
