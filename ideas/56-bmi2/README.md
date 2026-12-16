# 56 A build flag for the wrong CPU cost a factor of two

The column key (`ntt::key_columns`, idea 16) has two implementations chosen
at compile time: `pdep`/`pext` when the build has BMI2, and a lookup table
otherwise. They are bit-identical — `ntt::key_columns_matches_table` checks
300,000 positions × 3 key modes × 8 symmetries — so the only difference is
speed, and **nothing in the output reveals which one is running**. Node
counts, results and checkpoints are all the same.

`results/line/RUNNING.md` offers `-C target-feature=-bmi2` as an *alternative*
for AMD Zen 1 / Zen 2 (Ryzen 1000–3000), where `pdep`/`pext` are microcoded
and slow. On every other x86-64 CPU they are 3-cycle instructions, and the
repository's default build (`.cargo/config.toml`, `-C target-cpu=native`)
enables them.

This session ran every measurement on an i9-13900H with that Zen-specific
flag carried over by mistake. Correcting it:

| | nodes | without BMI2 | with BMI2 | speedup |
|---|---|---|---|---|
| `0fc3484b79a3` (proof) | 12 047 429 | 3.86 s | 1.85 s | **2.09×** |
| `0fc3484b777756c85ceb` (proof) | 17 082 333 | 5.54 s | 2.60 s | **2.13×** |
| benchmark, difficulty 34 | 30 515 854 | 11.24 s | 5.68 s | 1.98× |
| benchmark, difficulty 33 | 38 453 283 | 14.29 s | 7.15 s | 2.00× |
| benchmark, difficulty 32 | 89 318 101 | 32.58 s | 16.39 s | 1.99× |
| benchmark, difficulty 31 | 185 837 213 | 68.69 s | 34.17 s | **2.01×** |

Node counts are identical in every pair, and the full test suite passes on
both builds. Time per node goes from ~368 ns to ~185 ns.

## Why it was invisible

A profile of the slow build (`perf`, proof configuration) puts
`ntt::key_columns_table` at 12 % of samples in one position and 50 % in
another — the single largest leaf cost. The fast build removes it from the
profile entirely:

| symbol | slow build | fast build |
|---|---|---|
| `Solver::search_body` | 30–55 % | 61 % |
| `ntt::key_columns_table` | **12–50 %** | — |
| `solver::find_forcing` | 2–5 % | 9.9 % |
| `solver::move_score` | 4–12 % | 6.2 % |
| `board::lines_within` | 2.3 % | 5.7 % |
| `ntt::key_sym` | — | 3.3 % |
| the knowledge rules together | ~7 % | ~9 % |

The speed-check reference in `RUNNING.md` (36 316 734 nodes in 6.5 s, i.e.
179 ns per node) was measured on a BMI2 build, so a machine reporting ~370 ns
per node was already failing that check by 2× — but nothing connected the two
numbers.

## The guard

`main.rs` now warns at startup when the CPU reports BMI2 and the binary was
built without it:

```
warning: this CPU has BMI2 but the binary was built without it, which is about 2x slower.
         Rebuild with `cargo build --release` (no `-C target-feature=-bmi2`).
         Keep the no-BMI2 build only on Zen 1 / Zen 2 (Ryzen 1000-3000), where
         pdep/pext are microcoded; set C43D_NO_BMI2_WARN=1 to silence this.
```

`std::arch::is_x86_feature_detected!("bmi2")` against
`cfg!(target_feature = "bmi2")`, silenced by `C43D_NO_BMI2_WARN=1` for the
Zen builds that want it.

## What this does and does not invalidate

* **Node counts are unaffected.** Every conclusion in ideas 44–55 that is
  stated in nodes stands exactly as measured.
* **Ratios between configurations are unaffected**, because both sides of
  every comparison ran on the same binary.
* **Absolute times and ns/node figures from this session were 2× too slow**:
  idea 19's "441 ns against 482 ns per node" and the December benchmark table
  in the top-level README. The README table has been re-measured.

## The lesson worth keeping

Two implementations that are bit-identical in output and 2× apart in speed,
selected by a compile-time flag, with no runtime indication of which is
active, is a trap that costs a factor of two silently. The repository had the
right advice in the right place; it still went wrong, because the flag was
copied from a machine where it was correct. Anything selected per
microarchitecture should announce itself.
