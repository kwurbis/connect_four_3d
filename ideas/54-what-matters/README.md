# 54 What actually makes this solver fast, and in which regime

Ideas 44–53 measured a dozen changes, and the conclusions kept reversing —
not because the measurements were wrong but because two different test sets
were being used as if they were interchangeable. This note states what each
mechanism is worth, separately for each regime, and why the regime decides.

## The two regimes

| | endgame benchmark | opening proofs |
|---|---|---|
| positions | 1000 per difficulty, 30–34 stones | 24 positions, 12 stones |
| cost per position | 10⁴–10⁶ nodes | 10⁵–3·10⁸ nodes |
| search | depth-first to the end | df-pn with depth-first probes |
| cost distribution | tight; 1000 positions average it | heavy-tailed: 7 of 72 runs hold 53 % of all nodes |
| smallest effect it can resolve | about 1 % | about 15 % |
| one configuration costs | seconds to minutes | hours |

The proof set is the one that matters for the goal (proving the 8-stone
position), and it is the one that cannot measure anything small. That is the
whole difficulty: **the regime you can measure in is not the regime you care
about.**

## What each mechanism is worth

Benchmark column: difficulty 33, 1000 positions, nodes relative to
`--pairing --oddthreat --oddthreat2 --xae --aftereven --table tempo`. Proof
column: 24 positions, geo mean of nodes relative to the job configuration
(the geo mean, because the total there is decided by single runs).

| Mechanism | Idea | Benchmark | Proofs | Verdict |
|---|---|---|---|---|
| forcing sequences `--vcf-or 4 --vcf-sib` | 19 | **0.784** | **0.38** (2.65× without) | the largest factor, in both |
| limited discrepancy `--rule-first 8 --rule-disc 2 --rule-ddepth 3` | 45 | n/a (needs df-pn) | **0.75** geo, 0.62 total | the only reordering-adjacent change that moves a total |
| `--narrow` (4 on the benchmark, 2 in proofs) | 48 | 0.948 | 0.93 geo, 1.40 total | real ~5 %, invisible in proofs |
| `--dist-order 4` | 51 | 0.958 | 0.92 geo, 1.06 total | real ~5 %, invisible in proofs |
| both ordering terms | 48+51 | **0.931** nodes, 0.99 time | — | nearly multiplicative in nodes, neutral in time |
| `--twothreats` | — | 0.979 | in the job config | small |
| `--etc 64` | — | 0.771 nodes, **1.81 time** | — | saves nodes, loses time |
| `--vcf 4` (must-play) | 19 | 0.804 alone | 0.978 on top of `--vcf-or` | good alone, redundant with `--vcf-or` |
| `--vcf-or 8` instead of 4 | 19 | — | 0.825 geo, 1.002 total, +9 %/node | no |
| `--claimeven`, `--parity` | — | 1.000, 1.001 | — | exactly neutral |
| `--windist 16` | 51 | 1.000 nodes, 1.11 time | 24 nodes saved of 4·10⁶ | fires, saves nothing |
| `--killer` | — | 1.288 | — | worse |
| `--def-block 4` | 53 | **4.1×** | 0.9–2.6× per position; 1.4–6.4× on a refutation node | much worse, in both |
| `--interleave 1` | 49 | **12.7×** | 1.89 | much worse, in both |
| `--pn-init-dist 1` | 51 | — | 1.45 geo, 2.06 total | much worse |

Two things stand out. **Agreement across regimes is what makes a verdict
trustworthy**: every mechanism that is bad is bad in both, usually by a
similar factor, while every borderline case is borderline because one regime
cannot see it. And **the forcing search dominates everything else by an order
of magnitude** — all the move-ordering work of ideas 44–51 together is worth
less than `--vcf-or` alone.

## Why the proof regime hides small effects

The 72 baseline proof runs: median 1.2·10⁷ nodes, mean 5.9·10⁷, max 4.8·10⁸.
The largest run alone is 11 % of all nodes, the largest 7 are 53 %. The same
position with only the ordering noise changed varies 2× at the median and 53×
at the worst (idea 52).

So a 5 % change cannot be seen, and the sign of its *total* is set by whatever
happens to two or three runs. Idea 48 and idea 51 both published a total
above 1.0 that became 0.69 and 0.97 when a single run was removed. Both were
real gains.

The same structure also produces the largest genuine result here: without the
forcing options `…79ac` costs 21× more, which by itself sets the 7.9× total.
The tail is not noise to be averaged away — it *is* where the cost is — but it
makes the proof set a bad instrument for anything subtle.

## Why ordering changes do so little

Idea 53 walked the move ordering's first choice and found that **20 of 24
proofs open with a corridor of 3–4 X moves in which O has exactly one legal
reply**, then reach a single branching node at 19–20 stones. Inside the
corridor the branching factor is 1, so the order of the moves cannot matter.
The only real decisions are which corridor to enter and what to play where it
ends.

That predicts exactly the pattern observed: changes to the order *within* a
node do nothing (ideas 48, 49, 51), while the two changes that do help act on
the corridor itself — bounding how often the search may leave it (idea 45) and
choosing a different one (idea 50, root split). The forcing search is the same
object again: its useful depth saturates at 8 plies, which is the corridor's
3–4 X moves.

## When one core is not enough

With more cores than open positions, race members and stop at the first proof.
Independence is what pays, and it is measurable as the correlation of
log(nodes / baseline nodes) across the 24 positions:

| Member | Correlation with a second seed | 2 cores: geo / total |
|---|---|---|
| another seed | +0.52 (two seeds with each other) | 0.57 / 0.69 |
| `--dist-order 4` | +0.13 | 0.50 / 0.64 |
| `--rule-ddepth 5` | +0.13 | **0.45** / 0.71 |
| X's 2nd root move (idea 50) | different subproblem | 0.47 / **0.61** |

Every *structural* member sits at |correlation| ≤ 0.13 against a seed, while
two seeds sit at +0.52 with each other: a member that reasons differently is
more independent than the same search with different noise, and it is not
handicapped (seeds 1–2 are 1.4–1.9× slower than seed 0 on their own). At three
cores, `--rule-ddepth 5` plus `--dist-order 4` gives 0.39 geo against 0.49 for
three seeds.

## Recommended configurations

Benchmark, fastest known in **time** (5.09× fewer nodes and 3.40× less time
than Romen's configuration over 5000 positions, identical results):

```
--pairing --oddthreat --oddthreat2 --xae --aftereven --table tempo \
  --twothreats --vcf-or 4 --vcf-sib
```

Adding `--dist-order 4 --narrow 4` reaches 5.31× in nodes but falls back to
3.20× in time: on a BMI2 build the key is cheap enough that the extra
ordering work (about a third more per node) outweighs the 4 % of nodes it
saves. Those two belong in the proof regime, not here. **All of these
require a build with BMI2** — see idea 56, where a flag meant for AMD Zen 1/2
cost a factor of two on an Intel CPU.

Proof jobs. Nothing measured in ideas 46–53 improved this — `--vcf-or 8`,
`--vcf`, `--narrow`, `--dist-order`, `--windist`, `--def-block` and
`--pn-init-dist` were all tested on top of it and none did. But **idea 45's
discrepancy search was never actually enabled in the job scripts**: until
today `results/line/job.sh` ran without `--rule-first`, so the largest
single-run improvement available in the proof regime had been measured,
recommended and then left switched off. It is now in `job.sh` (and skipped
for `--plain` verification runs). On `0fc3484b79a1`: 4 058 099 nodes with it
against 9 728 504 without, same result.

```
--pairing --oddthreat --oddthreat2 --xae --aftereven --twothreats \
  --dfs-probe 1024 --eps 2.0 --mobility --vcf-or 4 --vcf-sib \
  --rule-first 8 --rule-disc 2 --rule-ddepth 3
```

Spare cores: add root-split members (idea 50) and `--rule-ddepth 5`, not extra
seeds.

## A gap worth more than any of the above

The discrepancy search of idea 45 was measured in October over 24 positions ×
3 seeds (0.75 geo, 0.62 total), written up as "recommended for new jobs", and
never added to `results/line/job.sh`. Every proof job since then has run
without it. Checking that the configuration a repository *recommends* is the
one its scripts actually *run* found a bigger improvement than eight ticks of
new experiments did.

## Rules for measuring the next idea

1. If the effect could be a few per cent, measure it on the benchmark. The
   proof set cannot resolve it, and a "neutral" result there means nothing.
2. If it only exists under df-pn, measure it on the proof set but report the
   geo mean *and* the total *and* the total without the single worst run.
   Idea 48 and idea 51 both needed that correction after publication.
3. Trust a verdict when both regimes agree. Every mechanism that is clearly
   bad is bad in both.
4. A mechanism that reorders moves within a node is unlikely to help at all
   (idea 53). Prefer ones that change which corridor is walked or how far the
   search may leave it.
5. Before measuring anything new, check that the recommended configuration is
   the one the scripts run, and that the *build* is the recommended one. Those
   two checks have now paid better than any experiment in this series: the
   discrepancy search was missing from `job.sh` (0.62× the nodes) and the
   build carried a flag for the wrong microarchitecture (2× the time,
   idea 56).
6. Report nodes and time separately. A change can be clearly good in nodes
   and neutral in time, and which one matters depends on the regime.

## What is left

Nothing measured here changes the order of magnitude, and the 8-stone position
still needs the 10 open replies at roughly 10¹²–10¹³ nodes each. The largest
untouched lever remains the one idea 53 points at: choosing the forcing
sequence before walking it, rather than scoring single moves. The forcing
search finds sequences; nothing yet decides *which* sequence is worth the
corridor.
