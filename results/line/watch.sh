#!/bin/bash
# Commit finished df-pn results of the line runs as soon as they appear.
cd /home/user/connect_four_3d
declare -A done
while true; do
  # live logs of job.sh runs are outside the repository: copy finished ones in
  for g in /home/user/ckpt/logs/*.txt; do
    if [ -f "$g" ] && grep -q "Some\|None" "$g"; then
      cp "$g" results/line/dfpn/
      # the checkpoint (2 GB) of a finished job is no longer needed
      n=$(basename "$g" .txt); rm -f /home/user/ckpt/$n /home/user/ckpt/$n.stats /home/user/ckpt/$n.tmp
    fi
  done
  for f in results/line/dfpn/*.txt results/line/dfpn9/r*.txt; do
    [ -f "$f" ] || continue
    [ -n "${done[$f]}" ] && continue
    line=$(grep -h "Some\|None" "$f" | head -1)
    [ -z "$line" ] && continue
    done[$f]=1
    pos=$(echo "$line" | cut -d' ' -f1)
    total=$(echo "$line" | grep -o "total [0-9]*" | cut -d' ' -f2)
    case "$f" in *attackerO*) att=1 ;; *) att=0 ;; esac
    case "$line" in
      *"Some(true)"*) r=true ;;
      *"Some(false)"*) r=false ;;
      *) r="" ;;
    esac
    # verification runs (v_*) go to their own log
    log=results/line/log.txt
    case "$f" in */v_*) log=results/line/verify_log.txt ;; esac
    touch $log
    # results already in the log (e.g. after a restart of this script) are not committed again
    [ -n "$r" ] && ! grep -q "^$pos $att " $log || continue
    echo "$pos $att $r $total" >> $log
    git add -A results/line >/dev/null 2>&1
    git commit -qm "Line: $pos attacker $att: $(echo "$line" | cut -d' ' -f2) ($f)

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01WhJmAoxwDDVQbYNEH9HhbU" >/dev/null 2>&1
    for i in 1 2 3 4; do git push -q origin c43d-solver >/dev/null 2>&1 && break; sleep $((2**i)); done
  done
  sleep 120
done
