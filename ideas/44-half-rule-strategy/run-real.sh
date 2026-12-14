#!/bin/bash
# run.sh POS SEED MODE B8 TIMEOUT
cd /home/user/connect_four_3d
F="--pairing --oddthreat --oddthreat2 --xae --aftereven --twothreats --dfs-probe 1024 --eps 2.0 --mobility --vcf-or 4 --vcf-sib --log /dev/null --pn-mb 64 --tt-mb 64"
out=$(timeout $5 ./target/release/c43d dfpn $1 $F --seed $2 --rule-first $3 --rule-budget8 $4 --rule-order ${6:-0} 2>&1)
res=$(echo "$out" | grep -oE "Some\(true\)|Some\(false\)|None" | head -1)
tot=$(echo "$out" | grep -oE "total [0-9]+" | grep -oE "[0-9]+")
rp=$(echo "$out" | grep "rule-first" | grep -oE "[0-9]+" | tr '\n' ' ')
echo "$1 $2 $3${6:+o$6} $4 ${res:-timeout} ${tot:-0} $rp"
