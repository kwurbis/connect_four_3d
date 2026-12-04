#!/bin/bash
# df-pn parameter scan on medium positions (one core).
cd /home/user/connect_four_3d
R="--pairing --oddthreat --oddthreat2 --xae --aftereven --twothreats --pn-mb 1024 --tt-mb 768"
for pos in 0fc3484b79ac 0fc3484b79a0; do
for f in "--eps 1.0 --dfs-probe 1024 --mobility" "--eps 1.0 --dfs-probe 256 --mobility" "--eps 1.0 --dfs-probe 4096 --mobility" "--eps 2.0 --dfs-probe 1024 --mobility" "--eps 4.0 --dfs-probe 1024 --mobility" "--eps 1.0 --dfs-probe 1024 --mobility --weak" "--eps 1.0 --dfs-probe 1024"; do
  echo "$pos [$f] $(timeout 1800 ./target/release/c43d dfpn $pos $R $f 2>/dev/null | tr '\n' ' ')"
done
done
