#!/bin/bash
# run.sh POS BASE: proof skeleton against an O limited to its K best moves (unsound, hints only),
# then the real proof with the skeleton's X moves as strong hints, capped at 4x the base run
S=/tmp/claude-0/s/873600092178/scratchpad
cd /home/user/connect_four_3d
F="--pairing --oddthreat --oddthreat2 --xae --aftereven --twothreats --dfs-probe 1024 --eps 2.0 --mobility --vcf-or 4 --vcf-sib --log /dev/null --pn-mb 64 --tt-mb 64 --seed 0"
pos=$1; base=$2; K=${K:-3}
o1=$(timeout 1200 ./target/release/c43d dfpn $pos $F --defender-limit $K --record-out $S/skel/$pos.k$K --limit 20000000 2>&1)
r1=$(echo "$o1" | grep -oE "Some\(true\)|Some\(false\)|None" | head -1); n1=$(echo "$o1" | grep -oE "total [0-9]+" | grep -oE "[0-9]+")
if [ "$r1" != "Some(true)" ]; then echo "$pos k$K skel ${r1:-timeout} ${n1:-0} hinted - 0"; exit; fi
o2=$(timeout 2400 ./target/release/c43d dfpn $pos $F --hints $S/skel/$pos.k$K --hint-factor 1000 --limit $((4*base)) 2>&1)
r2=$(echo "$o2" | grep -oE "Some\(true\)|Some\(false\)|None" | head -1); n2=$(echo "$o2" | grep -oE "total [0-9]+" | grep -oE "[0-9]+")
echo "$pos k$K skel $r1 ${n1:-0} hinted ${r2:-timeout} ${n2:-0}"
