#!/bin/bash
# After a container restart: relaunch every job in /home/user/ckpt/jobs.txt
# whose output has no result yet (each resumes from its checkpoint), the
# watcher and the scheduler. Idempotent: jobs whose process is still running
# are kept as they are, and nothing is started twice.
cd /home/user/connect_four_3d
cp /home/user/ckpt/jobs.txt /home/user/ckpt/jobs.prev
: > /home/user/ckpt/jobs.txt
while read -r name pos opts; do
  [ -n "$name" ] || continue
  f=/home/user/ckpt/logs/$name.txt
  if grep -q "Some\|None" "$f" 2>/dev/null; then echo "$name $pos $opts" >> /home/user/ckpt/jobs.done; continue; fi
  # solved meanwhile (e.g. by a sibling with another --seed): not restarted
  case "$name" in v_*) ;; *) grep -q "^$pos 0 \(true\|false\)" results/line/log.txt && continue ;; esac
  running=0
  for p in $(pgrep -x c43d); do
    tr '\0' ' ' < /proc/$p/cmdline 2>/dev/null | grep -q -- "--checkpoint /home/user/ckpt/$name " && running=1
  done
  if [ $running = 1 ]; then
    echo "$name $pos $opts" >> /home/user/ckpt/jobs.txt
  else
    results/line/job.sh $name $pos $opts
  fi
done < /home/user/ckpt/jobs.prev
ps -eo args | grep -q "[w]atch.sh" || nohup results/line/watch.sh >/dev/null 2>&1 &
ps -eo args | grep -q "[s]cheduler.sh" || nohup results/line/scheduler.sh >/dev/null 2>&1 &
