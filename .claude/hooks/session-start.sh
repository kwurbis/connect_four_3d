#!/bin/bash
# SessionStart hook: after a container restart, resume the checkpointed df-pn
# proof jobs of results/line (see results/line/job.sh and resume.sh).
# Does nothing outside Claude Code cloud sessions, when there are no jobs to
# resume (fresh container), or when the jobs are already running.
set -euo pipefail

if [ "${CLAUDE_CODE_REMOTE:-}" != "true" ]; then
  exit 0
fi
jobs=/home/user/ckpt/jobs.txt
if [ ! -s "$jobs" ]; then
  exit 0
fi
cd "$CLAUDE_PROJECT_DIR"

# all jobs already running?
missing=0
while read -r name _; do
  [ -n "$name" ] || continue
  grep -q "Some\|None" "/home/user/ckpt/logs/$name.txt" 2>/dev/null && continue
  found=0
  for p in $(pgrep -x c43d || true); do
    tr '\0' ' ' < /proc/$p/cmdline 2>/dev/null | grep -q -- "--checkpoint /home/user/ckpt/$name " && found=1
  done
  [ $found = 1 ] || missing=$((missing + 1))
done < "$jobs"
if [ $missing = 0 ]; then
  echo "proof jobs already running"
  exit 0
fi

# the binary is built for the native CPU; a restart can land on another CPU
check() { ./target/release/c43d dfpn 0fc3484b79a944 --pairing --oddthreat --dfs-probe 64 --limit 20000 --pn-mb 16 --tt-mb 16 >/dev/null 2>&1; }
if ! check; then
  touch src/lib.rs
  cargo build --release >/dev/null 2>&1
fi

results/line/resume.sh
echo "resumed $missing proof job(s) from their checkpoints (results/line/resume.sh)"
