#!/bin/bash
# run-trace.sh POS SEED: LDS D = 2 in the first 3 X moves, root numbers every 5 s
# (time-based reports; the log lines carry the node counts)
cd "$(dirname "$0")/../.."
F="--pairing --oddthreat --oddthreat2 --xae --aftereven --twothreats --dfs-probe 1024 --eps 2.0 --mobility --vcf-or 4 --vcf-sib --log /dev/null --pn-mb 64 --tt-mb 64 --rule-first 8 --rule-disc 2 --rule-ddepth 3 --report 5"
./target/release/c43d dfpn $1 $F --seed $2 2>&1 | grep -E "root pn|replies won|Some|total" > ideas/45-limited-discrepancy/traces/$1-$2.txt
