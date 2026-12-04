#!/bin/bash
# Hybrid scan: df-pn above S stones, plain depth-first below (one core).
cd /home/user/connect_four_3d
R="--pairing --oddthreat --oddthreat2 --xae --aftereven --twothreats --pn-mb 1024 --tt-mb 768 --eps 2.0 --dfs-probe 1024 --mobility"
for pos in 0fc3484b79ac 0fc3484b79a1 c4518ec6050c7b73643b; do
for f in "" "--dfs-from 44" "--dfs-from 40" "--dfs-from 36"; do
  echo "$pos [$f] $(timeout 1800 ./target/release/c43d dfpn $pos $R $f 2>/dev/null | tr '\n' ' ')"
done
done
