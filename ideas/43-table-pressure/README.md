# Idea 43: is the table size a bottleneck on the CPU? (and would a Bloom filter help?)

Idea 39 found no trend with table size, but on 2 positions and 1 seed,
while run-to-run variance is 1.5–7x. The jobs' tables are full (the df-pn
GC drops 10–30 M entries every 10 minutes), so here a careful re-test.
New option `--pn-kb` / `--tt-kb` (table sizes in KB). Job rules
(`--pairing --oddthreat --oddthreat2 --xae --aftereven --twothreats
--dfs-probe 1024 --eps 2.0 --mobility --vcf-or 4 --vcf-sib --log /dev/null`),
12-stone siblings `0fc3484b79aX`, seeds 0/1/2, geometric means over seeds.
Raw data: `grid.txt`, `split.txt`, `scale.txt` (script `run.sh`,
analysis `an.py`). df-pn entries are 32 bytes, probe entries 16 bytes.

## 1. Both tables shrunk together (9 positions, 1·10⁶–3·10⁸ nodes)

| size of each table | extra work vs 256 MB (geo-mean) | per position |
|---|---|---|
| 16 KB | 10.8x | 3.5–60x |
| 128 KB | 2.5x | 1.0–5.6x |
| 1 MB | 1.6x | 1.0–3.5x |
| 8 MB | 1.05x | 0.9–1.8x |
| 64 MB | 1.04x | 0.9–1.3x |

As nodes per table entry: no effect up to ~10², ~1.5x at 10³, 3–11x from
~10⁴ (where the jobs are: ~2·10¹² nodes on ~10⁸ entries).

## 2. Which table? (79a4, 79a7, 79ac; the other table at 64 MB)

| | 79a4 | 79a7 | 79ac |
|---|---|---|---|
| both 128 KB | 5.6x | 4.6x | 3.5x |
| only df-pn table 128 KB | 1.0x | 1.7x | 1.5x |
| only probe table 128 KB | 3.1x | 3.7x | ≥3.5x (timeouts) |

Mostly the probe table.

## 3. Does the pressure carry over to larger problems?

`79a0` (~10⁹ nodes, 10x larger), probe table 1.1 MB, i.e. the same
~3·10⁴ nodes per probe entry that cost 3–4x above, df-pn table 64 MB:

| probe table | seed 0 | seed 1 | seed 2 | geo-mean |
|---|---|---|---|---|
| 1.1 MB | 7.6e8 | 9.5e8 | 10.7e8 | 9.2e8 |
| 256 MB | 22.1e8 | 5.3e8 | 9.5e8 | 10.3e8 |

**No penalty** (0.9x). So it is not the pressure that counts but the
absolute size: a probe searches a bounded subtree (budget 1,024 nodes per
probe, results reused nearby), and its working set fits in roughly a
megabyte. Below that (16–128 KB) the search thrashes; above it, more room
buys nothing, however many nodes the whole proof has.

## Verdict

* The jobs' probe tables (768 MB, ~5·10⁷ entries) are far above the ~1 MB
  that matters. A Bloom filter (more entries in the same memory) cannot
  help there, nor can more RAM, SSDs or HDDs for the probe table.
* It explains why the Bloom filter *did* help the FPGA engine (idea 42):
  there each engine has only ~90 KB, below the threshold.
* The df-pn table is the open point: shrinking it to 128 KB cost up to
  1.7x, and a Bloom filter cannot hold its open entries (pn/dn). Whether the
  jobs' 1.5 GB df-pn table is too small is not settled by these small
  problems; it could be checked on the 32-core PC by giving one job 4–8x
  more df-pn table and comparing progress with a twin job.
