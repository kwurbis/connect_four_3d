# 39 — Table size and run-to-run variance (seeds)

**Question.** Would more memory (RAM, SSD, HDD) for the solver's tables speed
up the idea-11 jobs? Their df-pn tables are full: every 10 minutes the
garbage collector removes 10–30 million entries with work up to 2^14–2^15.

**Setup.** 12-stone siblings below `0fc3484b79a`, job rules
(`--pairing --oddthreat --oddthreat2 --xae --aftereven --twothreats
--dfs-probe 1024 --eps 2.0 --mobility --vcf-or 4 --vcf-sib`), no `--log`,
no checkpoint (with `--checkpoint` to a fresh path the run printed nothing).
Total nodes = df-pn nodes + probe nodes.

## Table size

| position | pn-mb | tt-mb (probes) | total nodes |
|---|---|---|---|
| 79ac | 64 | 4 / 16 / 64 / 256 / 1024 | 2.7 / 2.9 / 3.3 / 2.7 / 2.8 e8 |
| 79ac | 1 / 4 / 64 | 256 | 4.7 / 3.7 / 2.7 e8 |
| 79a0 | 64 | 4 / 16 / 64 / 256 / 1024 | 2.9 / 3.1 / 2.3 / 2.2 / 2.8 e9 |
| 79a0 | 1 / 4 / 64 | 256 | 1.3 / 0.5 / 2.2 e9 |

No consistent trend: on 79ac a small df-pn table costs +37–73 %, on 79a0 it
*saves* 43–77 %. Larger tables do not reliably help, so slow mass storage
(HDD, tape, SSD-backed tables) is not worth building.

## Seeds (tie-breaking in move order, `--seed`; 0 = fixed order, used by the jobs)

| position | seed 0 | seeds 1–6 | max/min |
|---|---|---|---|
| 79a3 | 1.15e7 | 1.32 / 1.56 / 1.04 / 1.31 e7 | 1.5x |
| 79a4 | 1.19e8 | 0.92 / 3.41 / 1.14 / 4.95 e8 | 5.4x |
| 79ac | 2.72e8 | 12.7 / 4.25 / 4.04 / 11.8 e8 | 4.7x |
| 79a0 | 22.1e8 | 5.3 / 9.5 / 8.0 / 5.7 / 8.7 / 3.0 e8 | 7.3x |

Seed 0 is not systematically worse (best on 79ac, worst on 79a0). The cost
of one proof is simply a random variable whose spread grows with the
problem: 1.5x at 1e7 nodes, ~5–7x at 1e8–1e9. This is the "heavy-tailed run
time" effect known from combinatorial search (Gomes, Selman & Kautz).

## Verdict

- More table memory: no reliable gain. Drop the HDD/SSD idea.
- Variance: large and growing with size. The open replies r5–r8 (already
  3–30x more expensive than their proven siblings) may partly be on an
  unlucky path. A **seed portfolio** (same reply, 2–3 seeds in parallel,
  keep the first result) costs k cores for an expected wall-time gain of
  mean/E[min]; on these four positions about 2–2.6x with 4–5 seeds. With 10
  independent open replies and 4 cores, independent jobs use the cores
  better; a portfolio pays off on a machine with spare cores, aimed at the
  replies that run far longer than their siblings.
