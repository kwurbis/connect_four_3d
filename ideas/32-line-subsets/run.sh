#!/bin/bash
# Idea 32: solve family boards with only some line classes counting.
# Classes (FAMILY_LINES): v vertical, h flat (x, y, f), r rising (s, d);
# finer: x, y, f, s, d. Each run: value and nodes, at most $LIMIT seconds.
# Usage: run.sh <board columns> <line sets ...>
cd "$(dirname "$0")/../.." || exit 1
LIMIT=${LIMIT:-1800}
b=$1; shift
for L in "$@"; do
  out=$(FAMILY_LINES=$L timeout $LIMIT ./target/release/examples/family $b "" 1024 2>/dev/null | tr '\n' ' ')
  [ -z "$out" ] && out="(no output)"
  echo "$b | $L | ${out:-timeout}" | sed 's/columns [0-9a-f]* //'
done
