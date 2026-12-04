"""Idea 31, part F: generate answer tables with CP-SAT (mixed_pairing.py)
and play each against a free O with table_play (X blocks direct threats).

For each first stone, lone-cell limit and "lines through the bottom layer
must be closed" flag, take up to N optimal tables (each new one differs
from the earlier ones) and ask: can O win within DEPTH O moves?

Run: python3 table_search.py [N] [DEPTH]
"""
import os, subprocess, sys
from mixed_pairing import solve, check

N = int(sys.argv[1]) if len(sys.argv) > 1 else 5
DEPTH = sys.argv[2] if len(sys.argv) > 2 else "12"
BIN = os.path.join(os.path.dirname(__file__), "../../target/release/examples/table_play")

for name, s in [("centre", 5), ("corner", 0), ("edge", 1)]:
    for max_lone in (1, 3, 5, 7):
        for cb in (0, 1):
            seen = []
            for k in range(N):
                r = solve(s, max_lone=max_lone, forbid=seen, closed_below=cb, time=60)
                if r is None:
                    print(f"{name} lone<={max_lone} bottom-closed={cb}: no (more) tables")
                    break
                b, pr, plan, pairs = r
                seen.append(plan)
                po = ",".join(plan[c] for c in range(16))
                pp = ",".join(f"{c:x}{d:x}" for c, d in pairs)
                out = subprocess.run([BIN, po, pp, f"{s:x}"], env=dict(os.environ, TACTICS="1", DEPTH=DEPTH), capture_output=True, text=True, timeout=1800).stdout
                res = [l for l in out.splitlines() if l.startswith(("O can win", "one game", "O moves"))]
                lone = sum(o.count("L") for o in plan.values())
                print(f"{name} lone<={max_lone} bottom-closed={cb} #{k}: open {b} lone {lone} | {po} | {pp}")
                for l in res:
                    print("    " + l)
                sys.stdout.flush()
