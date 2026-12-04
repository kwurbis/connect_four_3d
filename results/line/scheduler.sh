#!/bin/bash
# Keeps N checkpointed df-pn jobs running: starts the next entry of
# $CKPT/queue.txt (name position options) whenever a slot is free.
# N is read from $CKPT/slots on every round (default 4), so it can be changed
# while the scheduler runs. Entries with a result in their own log or in
# results/line/log.txt are skipped, and a running proof job whose position has
# meanwhile been solved (for example by a sibling running with another --seed)
# is stopped and its checkpoint deleted. Verification jobs (v_*) are never
# stopped.
source "$(dirname "$0")/env.sh"
cd "$REPO"
while true; do
  slots=$(cat "$CKPT/slots" 2>/dev/null || echo 4)
  running=0
  for p in $(solver_pids); do
    cmd=$(cmdline "$p") || continue
    case "$cmd" in *--checkpoint*) ;; *) continue ;; esac
    name=$(echo "$cmd" | grep -o -- "--checkpoint [^ ]*" | sed 's#.*/##')
    pos=$(echo "$cmd" | awk '{for (i = 1; i < NF; i++) if ($i == "dfpn") { print $(i + 1); exit }}')
    case "$name" in v_*) ;; *)
      if solved "$pos"; then
        kill "$p"
        rm -f "$CKPT/$name" "$CKPT/$name.stats" "$CKPT/$name.tmp"
        echo "stopped by scheduler.sh: $pos already solved" >> "$CKPT/logs/$name.txt"
        continue
      fi ;;
    esac
    running=$((running + 1))
  done
  while [ $running -lt $slots ] && [ -s "$CKPT/queue.txt" ]; do
    read -r name pos opts < "$CKPT/queue.txt"
    drop_first_line "$CKPT/queue.txt"
    grep -q "Some\|None" "$CKPT/logs/$name.txt" 2>/dev/null && continue
    case "$name" in v_*) ;; *) solved "$pos" && continue ;; esac
    results/line/job.sh $name $pos $opts
    running=$((running + 1))
  done
  sleep 60
done
