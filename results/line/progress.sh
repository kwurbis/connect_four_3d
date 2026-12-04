#!/bin/bash
# progress.sh: one line per unfinished job: probe nodes, root pn/dn, how many
# X moves at the root are still open (refuted ones drop out of the list) and
# the smallest child pn. Appended to $CKPT/progress.log, so successive calls
# show whether a proof still moves: fewer open root moves, a falling
# smallest pn, or a rising root dn.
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
  open=$(echo "$c" | wc -w)
  minpn=$(echo "$c" | tr ' ' '\n' | cut -d: -f2 | cut -d/ -f1 | sort -n | head -1)
  printf "%s %-4s nodes %.2e  root pn %5s dn %7s  open X moves %2s  min child pn %s\n" \
    "$now" "$n" "$nodes" "$pn" "$dn" "$open" "$minpn"
done | tee -a "$CKPT/progress.log"
