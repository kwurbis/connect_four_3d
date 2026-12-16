#!/usr/bin/env bash
# run.sh ROOT POS CAP: prove POS (X to move) with a node cap
cd /home/simon/dev/connect_four_3d
F="--pairing --oddthreat --oddthreat2 --xae --aftereven --twothreats --dfs-probe 1024 --eps 2.0 --mobility --vcf-or 4 --vcf-sib --log /dev/null --pn-mb 64 --tt-mb 64 --rule-first 8 --rule-disc 2 --rule-ddepth 3 --seed 0"
out=$(timeout 3600 ./target/release/c43d dfpn $2 $F --limit $3 2>&1)
echo "$1 $2 $(echo "$out" | grep -oE 'Some\(true\)|Some\(false\)|None' | head -1) $(echo "$out" | grep -oE 'total [0-9]+' | grep -oE '[0-9]+')"
