# 52 Why the ordering experiments keep failing: the cost distribution

Idea 15 noticed on 3 positions × 8 seeds that df-pn proof costs are
heavy-tailed, and concluded that parameter comparisons on a few positions are
"mostly noise". Ideas 44–51 then ran seven ordering refinements on a fixed
set of 24 positions × 3 seeds. This note puts those ~600 runs together,
because they turned out to tell one story rather than seven.

## The distribution

The 72 baseline runs (24 positions × seeds 0–2, LDS `dds3`, the setting the
proof jobs use):

| | |
|---|---|
| median | 1.2·10⁷ nodes |
| mean | 5.9·10⁷ nodes |
| max | 4.8·10⁸ nodes |
| mean / median | **4.8** |
| max / median | 39 |
| largest 1 of 72 runs | 11 % of all nodes |
| largest 3 of 72 runs | 30 % of all nodes |
| largest 7 of 72 runs | **53 %** of all nodes |

And the same position, same setting, with only the ordering noise changed
(seeds 0–2): max / min is 2.0× at the median position and **53×** at the
worst. The spread from noise alone is larger than any effect measured in
ideas 44–51.

## The consequence

Half the work sits in 10 % of the runs. A refinement that improves the
*typical* position by 10 % therefore changes almost nothing, and whether its
total comes out above or below 1.0 is decided by what happens to a handful of
runs. Measured on the same 24 positions × 3 seeds, against the same run with
the option off:

| Refinement | Idea | Geo mean | Total | What decides the total |
|---|---|---|---|---|
| `--narrow 2` (fewest O replies as tie-break) | 48 | 0.93 | 1.40 | one run at 8.7× → without it 0.69 |
| `--dist-order 4` (line distance, probes) | 51 | 0.92 | 1.06 | worst run 2.9× → without it 1.04 |
| `--pn-dist 4` (line distance, df-pn) | 51 | 1.00 | 1.29 | one run at 3.8× → without it 0.97 |
| both distance weights | 51 | 0.91 | 1.10 | one run at 7.4× → without it 0.97 |
| `--rule-gap 0` (free ties in LDS) | 49 | 1.02 | — | no effect |
| `--interleave 1` (quiet before forcing) | 49 | 1.89 | 2.44 | uniformly worse |
| `--pn-init-dist 1` (distance as proof number) | 51 | 1.45 | 2.06 | uniformly worse |

**Seven refinements, no reliable total gain *in this sample*.** Two of them
(`--narrow`, `--dist-order`) turned out to be real ~5 % gains when measured
on the benchmark instead — see "The regime, not the effect" below. Four of them improve the
median by 7–9 %; in every one of those four the total is decided by a single
run of 72, and removing that run brings the total to 0.97–1.04 — i.e. to
nothing. The two that are uniformly worse are uniformly worse for a reason
(both put forcing or tactically-close moves first, and most of those do not
win). This is not seven separate tuning failures. It is one property of the
cost distribution, measured seven times.

## What does work, and why it is different in kind

Two things in ideas 44–51 did move the total, and neither is a reordering:

**1. Restricting how many deviations the search may make** (idea 45, limited
discrepancy search). X follows the ordering's first move and may deviate at
most D times on a path; the restricted attempt runs before each probe, and
only its wins are kept. At D = 2: **0.75 geo / 0.62 total** against the same
run without it. A reordering changes *which* move is first and leaves the
search free to wander; a discrepancy bound changes *how far the search may
wander at all*, which is the thing that produces the tail.

**2. Buying independent samples** (ideas 15, 50, 51). Run several searches
and take the first proof. What matters is how independent the members are,
and that is directly measurable as the correlation of
log(nodes / baseline nodes) across the 24 positions:

| Second member | Correlation with the first | 2 cores: geo / total |
|---|---|---|
| another seed (noise ±50 %) | +0.52 (seed 1 vs seed 2) | 0.57 / 0.69 |
| line-distance ordering (idea 51) | **+0.13** (vs seed 1), +0.34 (vs seed 2) | **0.50 / 0.64** |
| X's 2nd root move (idea 50) | different subproblem | 0.47 / 0.61 |

A member that *reasons differently* is less correlated with the first than a
second seed is, and buys more. Randomization produces a member that is both
worse on its own (seeds 1-2 are 1.4-1.9x slower than seed 0) and more
correlated. Three seeds on three cores (0.49 / 0.61) are matched by seed 0
plus one distance run on two cores (0.50 / 0.64).

### A third kind of member: the discrepancy depth

`--rule-ddepth D` (idea 45) allows the restricted attempt to deviate only
within the first D X moves. Sweeping D = 2..6 over the 24 positions at seed 0
(`ddepth-sweep.txt`, `ddepth.py`) gives the same median/total split again
(relative to D = 3, the setting the jobs use):

| D | geo | total | fastest on |
|---|---|---|---|
| 2 | 1.13 | 1.80 | 10 of 24 |
| 3 | 1.00 | 1.00 | 7 |
| 4 | 0.88 | 1.17 | 4 |
| 5 | 0.84 | 1.21 | 2 |
| 6 | 0.97 | 1.20 | 1 |

Half the positions do not care at all (every D within 10 %), and a few care
enormously: `…7a9ea0ae` is **130x** slower at D = 3 than at D = 4,
`…7a9e7494` is 56x slower at D = 6 than at D = 2. An oracle picking D per
position would give **0.68 geo / 0.91 total** — but nothing predicts it (see
idea 53 for a hypothesis that failed), so that headroom is only reachable by
racing.

Racing it works, and the correlations say why (`race.py`):

| Member added to the seed-0 run | Correlation with a second seed | 2 cores: geo / total |
|---|---|---|
| another seed | +0.52 | 0.57 / 0.69 |
| `--dist-order 4` (idea 51) | +0.13 | 0.50 / 0.64 |
| `--rule-ddepth 5` | +0.13 | **0.45** / 0.71 |
| `--rule-ddepth 4` | +0.09 | 0.46 / 0.71 |
| `--rule-ddepth 2` | −0.09 | — |

| Portfolio | Cores | geo | total |
|---|---|---|---|
| seeds 0, 1, 2 | 3 | 0.49 | **0.61** |
| ddepth 5 + `--dist-order 4` | 3 | **0.39** | 0.63 |
| ddepth 4, 5 + `--dist-order 4` | 4 | 0.385 | 0.63 |
| all of ddepth 2–6 | 5 | 0.41 | 0.67 |

Every *structural* member sits at |correlation| ≤ 0.13 against a seed, while
two seeds sit at +0.52 with each other. Structural members win clearly on the
median (0.39 against 0.49 at three cores) and stay slightly behind on the
total (0.63 against 0.61) — the tail is the one thing none of them fixes,
which is the whole point of this note.

## The regime, not the effect

A follow-up measurement makes the point sharper. `--dist-order 4` is
invisible on the 24 proof positions (geo 0.92, total 1.06). On the endgame
benchmark — 1000 positions per difficulty, same ordering code, deterministic
— the same flag gives **5–7 % fewer nodes and 3–4 % less time, in the same
direction at all five difficulties** (idea 51, `bench.txt`).

The same happened to idea 48's `--narrow W`, called unreliable on the proof
positions (0.93 geo, 1.40 total): on the benchmark `--narrow 4` gives 0.948,
and combined with `--dist-order 4` the two give **0.927 of the nodes over
5000 positions**, with identical results. Two of the seven "neutral"
refinements were real gains that this sample could not resolve.

The effect was always there. The 24-position proof sample cannot see a 5 %
change, because its largest run alone is 11 % of the total. That is worth
stating as a rule for this repository: *an effect of a few per cent is
measurable on the benchmark and not measurable on the proof positions*, and
several "no effect" conclusions in ideas 44–51 are really "not measurable
here".

It cuts the other way too, and that is the useful half: `--windist` and
`--def-block` are negative in **both** regimes (`--def-block 4` costs 4.1×
on the benchmark), which is much stronger evidence that their negatives are
structural rather than sample noise.

## Reading guide for ideas 44–51

* A median (geometric-mean) gain of under ~15 % on 24 positions is not
  evidence of anything. The noise from the seed alone is 2× at the median
  position. If an effect of a few per cent is plausible, measure it on the
  endgame benchmark instead, where 1000 positions per difficulty average the
  tail away — and only then ask whether it survives in the proof regime.
* A total on 24 positions is one number dominated by two or three runs.
  Report both, and report what the total looks like without its worst run —
  idea 48 and idea 51 both needed that correction after the fact.
* The informative comparisons are the ones with a mechanism behind them:
  "forcing moves first loses because most forcing moves do not win" (ideas
  48, 49) survives, because it was predicted and then held in several
  independent measurements.

## Open question

Nothing here beats the tail; the portfolio only samples around it. The tail
itself comes from positions where the attacker's win needs a long quiet
build-up (idea 46: X usually completes its line with one of its last three
stones). A method aimed at *that* — rather than at move ordering — is where
the remaining factor is. Idea 45's discrepancy bound is the only thing so far
that touches it.

## Files

* `dist.py`: the distribution and tail statistics (reads
  `ideas/51-win-distance/results.txt`).
* `ddepth-sweep.txt`, `ddepth.py`: the D = 2..6 sweep and the per-position
  oracle. `race.py`: the portfolio and correlation tables.
* Raw runs: `ideas/45-limited-discrepancy/results.txt`,
  `ideas/48-proof-size/real-solver-narrow.txt`,
  `ideas/49-move-classes/real-solver-interleave.txt`,
  `ideas/51-win-distance/results.txt`.
