#!/bin/bash
# Keeps 4 checkpointed df-pn jobs running: starts the next entry of
# /home/user/ckpt/queue.txt (name position options) whenever a slot is free.
# Jobs with a result in their log are skipped.
cd /home/user/connect_four_3d
while true; do
  running=0
  for p in $(pgrep -x c43d); do tr '\0' ' ' < /proc/$p/cmdline | grep -q -- "--checkpoint" && running=$((running + 1)); done
  while [ $running -lt 4 ] && [ -s /home/user/ckpt/queue.txt ]; do
    read -r name pos opts < /home/user/ckpt/queue.txt
    sed -i 1d /home/user/ckpt/queue.txt
    grep -q "Some\|None" /home/user/ckpt/logs/$name.txt 2>/dev/null && continue
    results/line/job.sh $name $pos $opts
    running=$((running + 1))
  done
  sleep 60
done
