#!/usr/bin/env bash
# queue10.sh: write the queue for the ten open O replies at the 9-stone node
# 0fc3484b7, in the order recommended by ideas 43, 50 and 58.
#
#   results/line/queue10.sh            # print the plan
#   results/line/queue10.sh --write    # append it to $CKPT/queue.txt
#
# Order: the four replies known to be hard (75-78 each passed 7e11 nodes
# without finishing) go first, because with fewer slots than jobs the makespan
# is set by the longest job. The six never attempted (7a-7f) follow. Root-split
# members (idea 50) come last, so they only start once slots free up; the
# scheduler stops them as soon as their parent is decided.
source "$(dirname "$0")/env.sh"
cd "$REPO"
O="--pn-mb 512 --tt-mb 64 --eps 2.0 --mobility --vcf-or 4 --vcf-sib"

hard="5 6 7 8"
rest="a b c d e f"
plan=""
for r in $hard $rest; do plan="$plan
r$r 0fc3484b7$r $O"; done
# split members for the hard four: X's 2nd and 3rd ranked moves (rootorder).
# 7a is skipped everywhere below: X's move there is forced, nothing to split.
if [ -x ./target/release/examples/rootorder ]; then
  for r in $hard; do
    cols=$(./target/release/examples/rootorder 0fc3484b7$r | cut -d' ' -f2)
    for i in 1 2; do
      c=${cols:$i:1}
      [ -n "$c" ] && plan="$plan
r$r.m$c 0fc3484b7$r$c $O"
    done
  done
else
  plan="$plan
# (build examples/rootorder for the split members: cargo build --release --example rootorder)"
fi

if [ "$1" = "--write" ]; then
  echo "$plan" | grep -v '^$' >> "$CKPT/queue.txt"
  echo "appended $(echo "$plan" | grep -cv '^$') lines to $CKPT/queue.txt"
  echo "set the slot count too, e.g.: echo 8 > $CKPT/slots"
else
  echo "$plan" | grep -v '^$'
  echo
  echo "# $(echo "$plan" | grep -cv '^$') jobs; about 0.7 GB each (idea 43)."
  echo "# Slots: min(threads - 1, (available RAM - 1 GB) / 0.7 GB)."
  echo "# Re-run with --write to append to $CKPT/queue.txt"
fi
