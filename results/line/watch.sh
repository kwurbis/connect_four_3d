#!/usr/bin/env bash
# Commit finished df-pn results of the line runs as soon as they appear
# (set C43D_NO_PUSH=1 to commit without pushing).
source "$(dirname "$0")/env.sh"
cd "$REPO"
branch=$(git rev-parse --abbrev-ref HEAD)
while true; do
  # live logs of job.sh runs are outside the repository: copy finished ones in
  for g in "$CKPT"/logs/*.txt; do
    if [ -f "$g" ] && grep -q "Some\|None" "$g"; then
      cp "$g" results/line/dfpn/
      # the checkpoint (2 GB) of a finished job is no longer needed
      n=$(basename "$g" .txt); rm -f "$CKPT/$n" "$CKPT/$n.stats" "$CKPT/$n.tmp"
    fi
  done
  for f in results/line/dfpn/*.txt results/line/dfpn9/r*.txt; do
    [ -f "$f" ] || continue
    line=$(grep -h "Some\|None" "$f" | head -1)
    [ -z "$line" ] && continue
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
    # results already in the log are not committed again
    [ -n "$r" ] && ! grep -q "^$pos $att " $log || continue
    echo "$pos $att $r $total" >> $log
    git add -A results/line >/dev/null 2>&1
    git commit -qm "Line: $pos attacker $att: $(echo "$line" | cut -d' ' -f2) ($f)

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01WhJmAoxwDDVQbYNEH9HhbU" >/dev/null 2>&1
    [ -n "${C43D_NO_PUSH:-}" ] && continue
    for i in 1 2 3 4; do git push -q origin "$branch" >/dev/null 2>&1 && break; sleep $((2**i)); done
  done
  sleep 120
done
