#!/bin/bash
# job.sh NAME POSITION [extra df-pn options]: runs (or resumes) one df-pn
# proof with a checkpoint in /home/user/ckpt/NAME; output appended to
# /home/user/ckpt/logs/NAME.txt (outside the repository; the watcher copies it
# into results/line/dfpn/ when the run has a result)
cd /home/user/connect_four_3d
name=$1; pos=$2; shift 2
R="--pairing --oddthreat --oddthreat2 --xae --aftereven --twothreats"
LOG="--log results/line/log.txt"
# independent verification (--plain): exact plain keys, only the basic rules,
# nothing seeded from the log
case " $* " in *" --plain "*) R="--pairing --oddthreat"; LOG="" ;; esac
mkdir -p /home/user/ckpt
nohup ./target/release/c43d dfpn $pos $R --dfs-probe 1024 --report 1800 $LOG \
  --checkpoint /home/user/ckpt/$name --checkpoint-secs 600 --gc-above 0.8 "$@" >> /home/user/ckpt/logs/$name.txt 2>&1 &
echo "$name $pos $*" >> /home/user/ckpt/jobs.txt
