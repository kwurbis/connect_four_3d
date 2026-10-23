#!/bin/bash
# usage: bench.sh "opts" OUT  (SET=file to choose the position list; default set_small.txt)
D=$(cd "$(dirname "$0")" && pwd)
cd "$D/../.."
R="--pairing --oddthreat --oddthreat2 --xae --aftereven --twothreats"
: > $2
while read p; do
  out=$(./target/release/c43d dfpn $p $R --dfs-probe 1024 --mobility --pn-mb 512 --tt-mb 512 $1 2>&1 | grep "dfpn nodes")
  echo "$p $(echo $out | awk '{print $2, $NF, $3}')" >> $2
done < ${SET:-$D/set_small.txt}
awk -v o="$1" '{n+=$3; t+=$4} END {print "TOTAL [" o "] nodes " n " time " t}' $2 >> $2
