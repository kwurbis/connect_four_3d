#!/bin/bash
# run.sh POS MOVE CAP: prove X's root move MOVE alone (LDS D=2 first 3, seed 0), capped
cd /home/user/connect_four_3d
F="--pairing --oddthreat --oddthreat2 --xae --aftereven --twothreats --dfs-probe 1024 --eps 2.0 --mobility --vcf-or 4 --vcf-sib --log /dev/null --pn-mb 64 --tt-mb 64 --rule-first 8 --rule-disc 2 --rule-ddepth 3 --seed 0"
out=$(timeout 7200 ./target/release/c43d dfpn $1$2 $F --limit $3 2>&1)
r=$(echo "$out" | grep -oE "Some\(true\)|Some\(false\)|None" | head -1); t=$(echo "$out" | grep -oE "total [0-9]+" | grep -oE "[0-9]+")
echo "$1 $2 split x ${r:-timeout} ${t:-0} cap $3"
