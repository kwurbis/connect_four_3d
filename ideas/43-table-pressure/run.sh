#!/bin/bash
# run.sh POS PNKB TTKB SEED TIMEOUT -> "POS pn tt seed result nodes secs"
cd /home/user/connect_four_3d
F="--pairing --oddthreat --oddthreat2 --xae --aftereven --twothreats --dfs-probe 1024 --eps 2.0 --mobility --vcf-or 4 --vcf-sib --log /dev/null"
t0=$(date +%s.%N)
out=$(timeout $5 ./target/release/c43d dfpn $1 $F --pn-kb $2 --tt-kb $3 --seed $4 2>&1 | grep -E "Some|None" | head -1)
t1=$(date +%s.%N)
echo "$1 $2 $3 $4 $(echo "$out" | grep -oE "Some\(true\)|Some\(false\)|None" | head -1) $(echo "$out" | grep -oE "total [0-9]+" | grep -oE "[0-9]+") $(echo "$t1-$t0" | bc)"
