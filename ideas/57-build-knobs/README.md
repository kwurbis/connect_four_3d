# 57 Build knobs after BMI2: LTO, PGO, huge pages

Idea 56 found a factor of two in a build flag. This note checks the rest of
the usual list, so that nobody spends another session on it.

| knob | state | worth |
|---|---|---|
| `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, `opt-level = 3` | **already in `Cargo.toml`** | — |
| `-C target-cpu=native` | **already in `.cargo/config.toml`** | — |
| BMI2 (`pdep`/`pext` column key) | fixed in idea 56 | **2.0×** |
| transparent huge pages for the tables | **already implemented** (`tt::advise_huge_pages`) | not measurable on a 12 M-node proof |
| **PGO** | tested here | **−6 % to −13 %, i.e. worse** |
| table sizes (`--pn-mb`, `--tt-mb`) | measured in idea 43 | **+11 %** and 4× less RAM |

## PGO: measured, and it loses

Full pipeline with matching tool versions (rustc 1.95.0 / LLVM 21.1.8,
`llvm-profdata` 21.1.8): instrumented build with `-Cprofile-generate`,
training on the endgame benchmark (difficulty 34–33, 2000 positions) plus
four proof runs with the job configuration, `llvm-profdata merge`, then
`-Cprofile-use`.

Measured on positions **not** in the training set, three repeats, idle
machine, identical node counts throughout:

| | baseline | PGO |
|---|---|---|
| `…777756c85ceb` (17.1 M nodes) | 2.70 / 2.80 / 2.84 s | 2.89 / 2.90 / 2.98 s |
| `…79a9` (10.8 M nodes) | 1.68 / 1.69 / 1.72 s | 1.86 / 1.88 / 2.14 s |
| benchmark difficulty 32 | 17.70 / 18.12 s (186 ns/node) | 19.54 / 20.12 s (200 ns/node) |

**PGO is 6–13 % slower**, including on the benchmark that supplied most of
the training profile. One trap worth noting for anyone repeating this: every
training run writes the same `default_<hash>_0.profraw` and silently
overwrites the previous one, so `LLVM_PROFILE_FILE=…/c43d_%p.profraw` is
needed or the profile contains only the last run.

Why it loses is not proven here, but the shape is familiar: with fat LTO,
one codegen unit and `target-cpu=native`, the compiler already has the whole
program, and the hot loop is one big recursive function (`search_body`, 61 %
of samples). Profile-driven inlining and block layout have little left to
find and can reorder a loop that was already laid out well. A search whose
branch probabilities swing wildly between positions is also poor material for
a single averaged profile.

Not tried: **BOLT**, which optimises layout post-link from `perf` samples
rather than from instrumentation, and sometimes wins where PGO does not.

## Profile after the BMI2 fix

`perf`, job configuration on `…777756c85ceb`:

| symbol | share |
|---|---|
| `Solver::search_body` | 61 % |
| `solver::find_forcing` | 9.9 % |
| `solver::move_score` | 6.2 % |
| `board::lines_within` | 5.7 % |
| `ntt::key_sym` | 3.3 % |
| knowledge rules together | ~9 % |

The column key has gone from the top of the profile to invisible. What is
left is dominated by one inlined function, so the next step for anyone
chasing node speed is `perf annotate` inside `search_body` rather than
another build flag.

## Parallelism, for the record

`--threads` exists for `solve`, `line` and `suite` (ABDADA, 4 threads 3.3× on
the hard suite) but **not for `dfpn`**, so each proof job is single-threaded.
Probes average ~1 500 nodes, far too small to parallelise individually. On a
machine with more threads than open replies the spare cores therefore have to
go to root-split members (idea 50) or to more concurrent replies, which is
what the smaller tables now allow.

## Files

* `measurements.txt`: the PGO runs and the profile.
