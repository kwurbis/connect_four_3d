#!/usr/bin/env bash
# progress.sh: one line per unfinished job: probe nodes, root pn/dn, and from
# the report line "replies won/lost/all" (runs started after 2026-12-05):
# the root X move with the most O replies already won, and how many root X
# moves are refuted (some reply lost). This is the real progress signal: a
# root move is proven when all its replies are won. (The older line
# "children pn/dn" lists only moves that have a table entry right now, so it
# says nothing about refutations.) Root pn/dn change only when df-pn returns
# to the root, so they can stay the same for hours.
# Appended to $CKPT/progress.log.
source "$(dirname "$0")/env.sh"
# printf %e must use a dot: a German or French locale would print "4,7e+08"
export LC_NUMERIC=C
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
  # newer runs also report, per root move, its replies won/lost/all
  g=$(grep "replies won/lost/all" "$f" | tail -n 1 | sed 's/.*all //')
  best="-"; dead="-"
  if [ -n "$g" ]; then
    best=$(echo "$g" | tr ' ' '\n' | awk -F'[:/]' '$3 == 0 { printf "%d %s:%s/%s\n", $2, $1, $2, $4 }' | sort -rn | head -1 | cut -d' ' -f2)
    dead=$(echo "$g" | tr ' ' '\n' | awk -F'[:/]' '$3 > 0' | wc -l)
  fi
  printf "%s %-4s nodes %.2e  root pn %5s dn %7s  best X move (replies won) %s  X moves refuted %s\n" \
    "$now" "$n" "$nodes" "$pn" "$dn" "$best" "$dead"
done | tee -a "$CKPT/progress.log"
