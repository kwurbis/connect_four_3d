#!/bin/bash
# Idea 32: the full board with every union of the classes v (vertical),
# xy (flat rows), f (floor diagonals), s (slanted), d (space diagonals);
# these unions are invariant under the floor symmetries (needed by the
# table). $SECS seconds per question.
cd "$(dirname "$0")/../.." || exit 1
SECS=${SECS:-300}
OUT=ideas/32-line-subsets/out/full.txt
cls=(v xy f s d)
for m in $(seq 1 31); do
  L=""
  for i in 0 1 2 3 4; do (( m >> i & 1 )) && L="$L${cls[$i]}"; done
  grep -q "^$L (" $OUT 2>/dev/null && continue
  ./target/release/examples/lines32 $L $SECS 1024 >> $OUT 2>&1
done
