#!/bin/bash
# progress.sh: one line per unfinished job: probe nodes, root pn/dn, and the
# root's X moves as the last report shows them: refuted (pn inf), proven
# (dn inf, the proof is then done) and the rest. A move missing from the
# report only has no entry in the proof-number table right now (replaced or
# collected), which says nothing about its value. Root pn/dn are updated only
# when df-pn returns to the root, so they can stay the same for hours.
# Appended to $CKPT/progress.log.
source "$(dirname "$0")/env.sh"
now=$(date -u +%FT%H:%M)
for f in "$CKPT"/logs/*.txt; do
  n=$(basename "$f" .txt)
  grep -q "Some\|None\|stopped by" "$f" && continue
  r=$(grep "root pn" "$f" | tail -n 1)
  [ -z "$r" ] && continue
  c=$(grep "children pn/dn" "$f" | tail -n 1 | sed 's/.*pn\/dn //')
  nodes=$(echo "$r" | grep -o "[0-9]* probe nodes" | cut -d' ' -f1)
  pn=$(echo "$r" | grep -o "root pn [0-9]*" | cut -d' ' -f3)
  dn=$(echo "$r" | grep -o "dn [0-9]*" | head -1 | cut -d' ' -f2)
  listed=$(echo "$c" | wc -w)
  refuted=$(echo "$c" | tr ' ' '\n' | grep -c ":inf/")
  minpn=$(echo "$c" | tr ' ' '\n' | grep -v ":inf/" | cut -d: -f2 | cut -d/ -f1 | sort -n | head -1)
  printf "%s %-4s nodes %.2e  root pn %5s dn %7s  X moves in table %2s, refuted %s  min child pn %s\n" \
    "$now" "$n" "$nodes" "$pn" "$dn" "$listed" "$refuted" "$minpn"
done | tee -a "$CKPT/progress.log"
