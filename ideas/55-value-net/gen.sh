#!/usr/bin/env bash
# gen.sh POS: run one proof with the job configuration and dump settled nodes
cd /home/simon/dev/connect_four_3d
S=/tmp/claude-1000/-home-simon-dev-connect-four-3d/524aa560-c19b-4d38-a9f9-a9216bade15f/scratchpad
F="--pairing --oddthreat --oddthreat2 --xae --aftereven --twothreats --dfs-probe 1024 --eps 2.0 --mobility --vcf-or 4 --vcf-sib --log /dev/null --pn-mb 64 --tt-mb 64 --rule-first 8 --rule-disc 2 --rule-ddepth 3 --seed 0"
timeout 1800 ./target/release/c43d dfpn $1 $F --dump $S/cnn/d_$1.txt > /dev/null 2>&1
echo "$1 $(wc -l < $S/cnn/d_$1.txt)"
