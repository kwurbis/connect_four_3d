#!/usr/bin/env bash
# replies.sh POS XMOVE: list the legal O replies after POS+XMOVE as "POS XMOVE O"
pos=$1$2
for c in 0 1 2 3 4 5 6 7 8 9 a b c d e f; do
  n=$(echo -n "$pos" | tr -cd "$c" | wc -c)
  [ "$n" -lt 4 ] && echo "$pos$c"
done
