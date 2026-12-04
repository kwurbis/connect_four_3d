#!/bin/bash
# restarts.sh POS BUDGET0 GROWTH SEEDBASE: sequential runs with growing
# budgets and new seeds, each importing the settled entries of all earlier
# runs; prints the total work until the proof
cd /home/user/connect_four_3d
S=/tmp/claude-0/-home-user-connect-four-3d/87371272-29f5-542c-a78e-b7b8d7033a90/scratchpad
R="--pairing --oddthreat --oddthreat2 --xae --aftereven --twothreats"
pos=$1; b=$2; g=$3; sb=$4; total=0; files=""
rm -f $S/rs_*.bin
for i in $(seq 1 30); do
  from=""; [ -n "$files" ] && from="--share-from ${files%,}"
  out=$(./target/release/c43d dfpn $pos $R --pn-mb 256 --tt-mb 192 --dfs-probe 1024 --eps 2.0 --mobility --seed $((sb + i)) --limit $b --share $S/rs_$i.bin --share-work 10 --checkpoint-secs 100000 $from 2>/dev/null | head -1)
  # the share file is written at checkpoints only; force one at the end
  n=$(echo "$out" | grep -o "total [0-9]*" | cut -d' ' -f2); total=$((total + n))
  files="$files$S/rs_$i.bin,"
  if echo "$out" | grep -q "Some"; then echo "proved in run $i, total $total"; exit; fi
  b=$((b * g))
done
echo "not proved, total $total"
