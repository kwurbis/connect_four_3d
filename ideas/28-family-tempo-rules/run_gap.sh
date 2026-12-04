#!/bin/bash
# Step 2 of idea 28: pass test and threat shape of the wins (out/gap_<board>.txt).
cd "$(dirname "$0")/../.." || exit 1
OUT=ideas/28-family-tempo-rules/out
cargo build --release --example gap 2>&1 | grep -E "^error" && exit 1
G=./target/release/examples/gap
run() { cat $OUT/cov_$1*.txt | grep '^pos' | $G $2 256 > $OUT/gap_$1.txt; }
run L 012348c; run T 0123159d; run plus 4567159d
run triangle 012348c69; run U 0123478bcf
