#!/usr/bin/env bash
# chain2.sh POS: "POS forced_X_moves real_replies_at_branch branch_position"
cd /home/simon/dev/connect_four_3d
S=/tmp/claude-1000/-home-simon-dev-connect-four-3d/524aa560-c19b-4d38-a9f9-a9216bade15f/scratchpad
pos=$1
for step in 1 2 3 4 5 6 7 8; do
  m=$(./target/release/examples/rootorder $pos | cut -d' ' -f2 | cut -c1)
  [ -z "$m" ] && { echo "$1 $((step-1)) 0 $pos"; exit; }
  pos="$pos$m"; real=()
  for r in $($S/i53/replies.sh $pos ""); do
    n=$($S/i53/run.sh x $r 3000 | awk '{print $4}')
    [ "${n:-1}" -gt 1000 ] && real+=("$r")
  done
  if [ "${#real[@]}" -ne 1 ]; then echo "$1 $step ${#real[@]} $pos"; exit; fi
  pos="${real[0]}"
done
echo "$1 8+ ? $pos"
