#!/bin/bash
# job.sh NAME POSITION [extra df-pn options]: runs (or resumes) one df-pn
# proof with a checkpoint in /home/user/ckpt/NAME; output appended to
# results/line/dfpn/NAME.txt
cd /home/user/connect_four_3d
name=$1; pos=$2; shift 2
R="--pairing --oddthreat --oddthreat2 --xae --aftereven --twothreats"
mkdir -p /home/user/ckpt
nohup ./target/release/c43d dfpn $pos $R --dfs-probe 1024 --report 1800 --log results/line/log.txt \
  --checkpoint /home/user/ckpt/$name "$@" >> results/line/dfpn/$name.txt 2>&1 &
echo "$name $pos $*" >> /home/user/ckpt/jobs.txt
