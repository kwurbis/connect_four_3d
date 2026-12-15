#!/bin/bash
# run3.sh POS SEED LABEL TIMEOUT EXTRA-FLAGS...
cd /home/user/connect_four_3d
pos=$1; sd=$2; lab=$3; to=$4; shift 4
F="--pairing --oddthreat --oddthreat2 --xae --aftereven --twothreats --dfs-probe 1024 --eps 2.0 --mobility --vcf-or 4 --vcf-sib --log /dev/null --pn-mb 64 --tt-mb 64"
out=$(timeout $to ./target/release/c43d dfpn $pos $F --seed $sd "$@" 2>&1)
res=$(echo "$out" | grep -oE "Some\(true\)|Some\(false\)|None" | head -1)
tot=$(echo "$out" | grep -oE "total [0-9]+" | grep -oE "[0-9]+")
rp=$(echo "$out" | grep "rule-first" | grep -oE "[0-9]+" | tr '\n' ' ')
echo "$pos $sd $lab x ${res:-timeout} ${tot:-0} $rp"
