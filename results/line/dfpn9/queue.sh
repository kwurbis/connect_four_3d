#!/bin/bash
# Worker: prove the 10-stone replies of the 9-stone line node 0fc3484b7, one
# df-pn process at a time; skip replies that already have a result file.
cd /home/user/connect_four_3d
R="--pairing --oddthreat --oddthreat2 --xae --aftereven --twothreats"
for m in "$@"; do
  f=results/line/dfpn9/r$m.txt
  [ -s $f ] && grep -q "Some" $f && continue
  ./target/release/c43d dfpn 0fc3484b7$m $R --pn-mb 1536 --tt-mb 768 --dfs-probe 1024 --mobility --eps 2.0 --report 1800 > $f 2>&1
done
