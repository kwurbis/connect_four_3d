#!/bin/bash
# Progressive probes vs one probe per node (one core).
cd /home/user/connect_four_3d
R="--pairing --oddthreat --oddthreat2 --xae --aftereven --twothreats --pn-mb 1024 --tt-mb 768 --eps 2.0 --mobility"
for pos in 0fc3484b79ac 0fc3484b79a1 c4518ec6050c7b73643b 1836787f365ed977a48d; do
for f in "--dfs-probe 1024" "--dfs-probe 128 --probe-levels 3" "--dfs-probe 64 --probe-levels 4" "--dfs-probe 256 --probe-levels 2"; do
  echo "$pos [$f] $(timeout 1800 ./target/release/c43d dfpn $pos $R $f 2>/dev/null | tr '\n' ' ')"
done
done
