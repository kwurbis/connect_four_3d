#!/bin/bash
# Resumable U-shape runs: after X 0 (the last open first move), "can X win?"
# and "can O win?" in parallel, each with a checkpointed table. Starts a job
# only if it is neither running nor finished; safe to call again after a
# container restart.
cd "$(dirname "$0")/../.." || exit 1
OUT=ideas/27-game-family/out
mkdir -p $OUT/ckpt
cargo build --release --example family 2>&1 | grep -E "^error" && exit 1
for A in X O; do
  log=$OUT/U0_$A.txt
  if grep -q "can win" $log 2>/dev/null; then echo "$A: done: $(grep 'can win' $log)"; continue; fi
  if ps -eo args | grep -q "[f]amily 0123478bcf prove=$A:0"; then echo "$A: running"; continue; fi
  FAMILY_CKPT=$OUT/ckpt/U0_$A.tt FAMILY_EVERY=2147483648 \
    nohup ./target/release/examples/family 0123478bcf prove=$A:0 4096 >> $log 2>&1 &
  echo "$A: started"
done
