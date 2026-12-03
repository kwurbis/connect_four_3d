#!/bin/bash
# The ring (border of the floor, columns 0123478bcdef, 48 cells): all 8
# floor symmetries map it onto itself, so X has two first moves up to
# symmetry: corner 0 and edge middle 1. Resumable searches with checkpoints
# and the sound static rules of idea 28 (FAMILY_RULES=7). Starts a job only
# if it is neither running nor finished; safe to call again after a
# container restart.
cd "$(dirname "$0")/../.." || exit 1
OUT=ideas/27-game-family/out
mkdir -p $OUT/ckpt
cargo build --release --example family 2>&1 | grep -E "^error" && exit 1
# job: <attacker> <moves> <table MB>
for job in "O 1 3072" "X 0 3072" "O 0 4096" "X 1 3072"; do
  set -- $job
  A=$1; M=$2; MB=$3
  log=$OUT/R${M}_$A.txt
  if grep -q "can win" $log 2>/dev/null; then echo "$A after $M: done: $(grep 'can win' $log)"; continue; fi
  if ps -eo args | grep -q "[f]amily 0123478bcdef prove=$A:$M $MB ring"; then echo "$A after $M: running"; continue; fi
  FAMILY_RULES=7 FAMILY_CKPT=$OUT/ckpt/R${M}_$A.tt FAMILY_EVERY=2147483648 \
    nohup ./target/release/examples/family 0123478bcdef prove=$A:$M $MB ring >> $log 2>&1 &
  echo "$A after $M: started"
done
