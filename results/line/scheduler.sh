#!/bin/bash
# Keeps N checkpointed df-pn jobs running: starts the next entry of
# /home/user/ckpt/queue.txt (name position options) whenever a slot is free.
# N is read from /home/user/ckpt/slots on every round (default 4), so it can
# be changed while the scheduler runs. Entries with a result in their own log
# or in results/line/log.txt are skipped, and a running proof job whose
# position has meanwhile been solved (for example by a sibling running with
# another --seed) is stopped and its checkpoint deleted. Verification jobs
# (v_*) are never stopped.
cd /home/user/connect_four_3d
solved() { grep -q "^$1 0 \(true\|false\)" results/line/log.txt; }
while true; do
  slots=$(cat /home/user/ckpt/slots 2>/dev/null || echo 4)
  running=0
  for p in $(pgrep -x c43d); do
    cmd=$(tr '\0' ' ' < /proc/$p/cmdline 2>/dev/null) || continue
    case "$cmd" in *--checkpoint*) ;; *) continue ;; esac
    name=$(echo "$cmd" | grep -o -- "--checkpoint /home/user/ckpt/[^ ]*" | sed 's#.*/##')
    pos=$(echo "$cmd" | awk '{for (i = 1; i < NF; i++) if ($i == "dfpn") { print $(i + 1); exit }}')
    case "$name" in v_*) ;; *)
      if solved "$pos"; then
        kill "$p"
        rm -f /home/user/ckpt/$name /home/user/ckpt/$name.stats /home/user/ckpt/$name.tmp
        echo "stopped by scheduler.sh: $pos already solved" >> /home/user/ckpt/logs/$name.txt
        continue
      fi ;;
    esac
    running=$((running + 1))
  done
  while [ $running -lt $slots ] && [ -s /home/user/ckpt/queue.txt ]; do
    read -r name pos opts < /home/user/ckpt/queue.txt
    sed -i 1d /home/user/ckpt/queue.txt
    grep -q "Some\|None" /home/user/ckpt/logs/$name.txt 2>/dev/null && continue
    case "$name" in v_*) ;; *) solved "$pos" && continue ;; esac
    results/line/job.sh $name $pos $opts
    running=$((running + 1))
  done
  sleep 60
done
