#!/usr/bin/env bash
# job.sh NAME POSITION [extra df-pn options]: runs (or resumes) one df-pn
# proof with a checkpoint in $CKPT/NAME; output appended to
# $CKPT/logs/NAME.txt (outside the repository; the watcher copies it into
# results/line/dfpn/ when the run has a result). See env.sh for $CKPT.
source "$(dirname "$0")/env.sh"
cd "$REPO"
name=$1; pos=$2; shift 2
R="--pairing --oddthreat --oddthreat2 --xae --aftereven --twothreats"
# limited discrepancy search (idea 45): a restricted attempt before each
# probe, X may deviate from the ordering's first move at most twice within
# its first 3 moves. 0.75x the nodes and 0.62x the total over 24 test
# positions x 3 seeds; only its wins are kept, so it cannot change a result.
LDS="--rule-first 8 --rule-disc 2 --rule-ddepth 3"
LOG="--log results/line/log.txt"
# independent verification (--plain): exact plain keys, only the basic rules,
# nothing seeded from the log
case " $* " in *" --plain "*) R="--pairing --oddthreat"; LDS=""; LOG="" ;; esac
nohup ./target/release/c43d dfpn $pos $R $LDS --dfs-probe 1024 --report 1800 $LOG \
  --checkpoint "$CKPT/$name" --checkpoint-secs 600 --gc-above 0.8 "$@" >> "$CKPT/logs/$name.txt" 2>&1 &
echo "$name $pos $*" >> "$CKPT/jobs.txt"
