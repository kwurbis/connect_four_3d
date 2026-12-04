#!/bin/bash
# Tempo experiment: the small boards with one extra pass for X (X1) or O (O1).
cd "$(dirname "$0")/../.."
B=./target/release/examples/family
OUT=ideas/27-game-family/out
run() { FAMILY_PASS=$2 $B $1 first-moves 1024 > $OUT/pass_$1_$2.txt 2>&1; }
for b in 012348c 0123159d 4567159d; do
  for P in X1 O1; do run $b $P & done; wait
done
