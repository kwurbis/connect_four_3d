#!/usr/bin/env bash
# run.sh LABEL SEED POS EXTRA...: one LDS dds3 run, appends "pos seed label result nodes ms"
cd /home/simon/dev/connect_four_3d
lab=$1; sd=$2; pos=$3; shift 3
F="--pairing --oddthreat --oddthreat2 --xae --aftereven --twothreats --dfs-probe 1024 --eps 2.0 --mobility --vcf-or 4 --vcf-sib --log /dev/null --pn-mb 64 --tt-mb 64 --rule-first 8 --rule-disc 2 --rule-ddepth 3"
s=$(date +%s%3N)
out=$(timeout 3600 ./target/release/c43d dfpn $pos $F --seed $sd "$@" 2>&1)
e=$(date +%s%3N)
echo "$pos $sd $lab $(echo "$out" | grep -oE 'Some\(true\)|Some\(false\)|None' | head -1) $(echo "$out" | grep -oE 'total [0-9]+' | grep -oE '[0-9]+') $((e-s))"
