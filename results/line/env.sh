# Shared settings of the line-proof scripts (sourced, not run). Works on
# Linux, macOS (bash 3.2) and WSL.
#   REPO  the repository (found from this file's location)
#   CKPT  checkpoints, live logs and the job lists, outside the repository:
#         $C43D_CKPT if set, else ~/c43d-ckpt
REPO=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
CKPT=${C43D_CKPT:-$HOME/c43d-ckpt}
mkdir -p "$CKPT/logs"

# full command line of a process (no /proc on macOS)
cmdline() { ps -ww -o args= -p "$1" 2>/dev/null; }
# pids of running solver processes
solver_pids() { pgrep -x c43d 2>/dev/null || true; }
# removes the first line of a file (GNU and BSD sed differ in -i)
drop_first_line() { tail -n +2 "$1" > "$1.tmp" && mv "$1.tmp" "$1"; }
# position proven or disproven in the line log
solved() { grep -q "^$1 0 \(true\|false\)" "$REPO/results/line/log.txt"; }
# X to move at POS (even number of stones) and X wins after one of its moves
won_by_child() {
  [ $((${#1} % 2)) -eq 0 ] && grep -q "^$1[0-9a-f] 0 true" "$REPO/results/line/log.txt"
}
# job NAME on POS is no longer needed: POS is decided, X wins POS through
# another move, or NAME is a root-split member (NAME.mC, see RUNNING.md) whose
# parent position is decided
job_done() {
  if solved "$2" || won_by_child "$2"; then return 0; fi
  case "$1" in *.m?) solved "${2%?}" || won_by_child "${2%?}" ;; *) return 1 ;; esac
}
# is the job NAME running?
job_running() {
  local p
  for p in $(solver_pids); do
    cmdline "$p" | grep -q -- "--checkpoint $CKPT/$1 " && return 0
  done
  return 1
}
