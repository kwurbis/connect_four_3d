#!/bin/bash
# After a container restart: relaunch every job in /home/user/ckpt/jobs.txt
# whose output has no result yet (each resumes from its checkpoint), and
# the watcher.
cd /home/user/connect_four_3d
cp /home/user/ckpt/jobs.txt /home/user/ckpt/jobs.prev
: > /home/user/ckpt/jobs.txt
while read -r name pos opts; do
  f=/home/user/ckpt/logs/$name.txt
  if grep -q "Some\|None" "$f" 2>/dev/null; then echo "$name $pos $opts" >> /home/user/ckpt/jobs.done; continue; fi
  results/line/job.sh $name $pos $opts
done < /home/user/ckpt/jobs.prev
pgrep -f results/line/watch.sh >/dev/null || nohup results/line/watch.sh >/dev/null 2>&1 &
ps -eo args | grep -q "[s]cheduler.sh" || nohup results/line/scheduler.sh >/dev/null 2>&1 &
