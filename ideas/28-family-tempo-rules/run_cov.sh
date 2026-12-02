#!/bin/bash
# Step 1 of idea 28: rule coverage on the family boards (out/cov_<board>.txt).
cd "$(dirname "$0")/../.." || exit 1
OUT=ideas/28-family-tempo-rules/out
mkdir -p $OUT
cargo build --release --example coverage 2>&1 | grep -E "^error" && exit 1
B=./target/release/examples/coverage
seq28=$(seq -s, 4 1 24)
( $B 012348c  $seq28 300 512 > $OUT/cov_L.txt
  $B 0123159d $seq28 300 512 > $OUT/cov_T.txt
  $B 4567159d $seq28 300 512 > $OUT/cov_plus.txt ) &
( $B 012348c69 $(seq -s, 32 -1 12) 300 1024 > $OUT/cov_triangle.txt
  $B 0123478bcf $(seq -s, 36 -1 18) 300 1024 > $OUT/cov_U.txt ) &
wait
