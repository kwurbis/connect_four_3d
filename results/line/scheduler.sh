#!/usr/bin/env bash
# Keeps N checkpointed df-pn jobs running: starts the next entry of
# $CKPT/queue.txt (name position options) whenever a slot is free.
# N is read from $CKPT/slots on every round (default 4), so it can be changed
# while the scheduler runs. Entries with a result in their own log or in
# results/line/log.txt are skipped, and a running proof job whose position has
# meanwhile been solved (by a sibling running with another --seed, or by a
# root-split member proving one of X's moves) is stopped and its checkpoint
# deleted; a root-split member (name ending in .mC) is stopped once its parent
# position is solved. Verification jobs (v_*) are never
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
      if job_done "$name" "$pos"; then
        kill "$p"
        rm -f "$CKPT/$name" "$CKPT/$name.stats" "$CKPT/$name.tmp"
        echo "stopped by scheduler.sh: $pos (or its parent) already solved" >> "$CKPT/logs/$name.txt"
        continue
      fi ;;
    esac
    running=$((running + 1))
  done
  while [ $running -lt $slots ] && [ -s "$CKPT/queue.txt" ]; do
    read -r name pos opts < "$CKPT/queue.txt"
    drop_first_line "$CKPT/queue.txt"
    grep -q "Some\|None" "$CKPT/logs/$name.txt" 2>/dev/null && continue
    case "$name" in v_*) ;; *) job_done "$name" "$pos" && continue ;; esac
    results/line/job.sh $name $pos $opts
    running=$((running + 1))
  done
  sleep 60
done
