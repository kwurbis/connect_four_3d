#!/bin/bash
# Commit finished df-pn results of the line runs as soon as they appear.
cd /home/user/connect_four_3d
declare -A done
while true; do
  # live logs of job.sh runs are outside the repository: copy finished ones in
  for g in /home/user/ckpt/logs/*.txt; do
    [ -f "$g" ] && grep -q "Some\|None" "$g" && cp "$g" results/line/dfpn/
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
    # results already in the log (e.g. after a restart of this script) are not committed again
    [ -n "$r" ] && ! grep -q "^$pos $att " results/line/log.txt || continue
    echo "$pos $att $r $total" >> results/line/log.txt
    git add -A results/line >/dev/null 2>&1
    git commit -qm "Line: $pos attacker $att: $(echo "$line" | cut -d' ' -f2) ($f)

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01WhJmAoxwDDVQbYNEH9HhbU" >/dev/null 2>&1
    for i in 1 2 3 4; do git push -q origin c43d-solver >/dev/null 2>&1 && break; sleep $((2**i)); done
  done
  sleep 120
done
