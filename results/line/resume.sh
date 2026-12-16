#!/usr/bin/env bash
# After a restart or reboot: relaunch every job in $CKPT/jobs.txt whose output
# has no result yet (each resumes from its checkpoint), the watcher and the
# scheduler. Idempotent: jobs whose process is still running are kept as they
# are, and nothing is started twice.
source "$(dirname "$0")/env.sh"
cd "$REPO"
touch "$CKPT/jobs.txt"
cp "$CKPT/jobs.txt" "$CKPT/jobs.prev"
: > "$CKPT/jobs.txt"
while read -r name pos opts; do
  [ -n "$name" ] || continue
  if grep -q "Some\|None" "$CKPT/logs/$name.txt" 2>/dev/null; then echo "$name $pos $opts" >> "$CKPT/jobs.done"; continue; fi
  # decided meanwhile (by a sibling with another --seed, or by a root-split
  # member proving one of X's moves): not restarted
  case "$name" in v_*) ;; *) job_done "$name" "$pos" && continue ;; esac
  if job_running "$name"; then
    echo "$name $pos $opts" >> "$CKPT/jobs.txt"
  else
    results/line/job.sh $name $pos $opts
  fi
done < "$CKPT/jobs.prev"
ps -ww -eo args | grep -q "[w]atch.sh" || nohup results/line/watch.sh >/dev/null 2>&1 &
ps -ww -eo args | grep -q "[s]cheduler.sh" || nohup results/line/scheduler.sh >/dev/null 2>&1 &
