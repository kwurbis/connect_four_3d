"""Idea 33: how much of a real search would the SAT table test save?

Reads dump33 output (DUMP lines, then ROOT i nodes). For every dumped
node (X to move, X fails, subtree >= dump min) asks check.table_exists.
A hit would have cut the node's subtree; nested hits are counted once
(topmost). Prints per root and in total: dumped nodes, hits, saved nodes,
share of all nodes, SAT time.

Run: python3 analyze.py < out/dump.txt
"""
import sys, time
from check import table_exists

cache = {}
tot = dict(roots=0, nodes=0, dumped=0, hits=0, saved=0, sat_s=0.0)
dumps = []
for line in sys.stdin:
    f = line.split()
    if not f:
        continue
    if f[0] == "DUMP":
        dumps.append((int(f[1], 16), int(f[2], 16), int(f[3]), int(f[4]), int(f[5])))
    elif f[0] == "ROOT":
        nodes = int(f[2])
        hits = []
        for x, o, mv, st, en in dumps:
            if (x, o) not in cache:
                t = time.time()
                cache[x, o] = table_exists(x, o)
                tot["sat_s"] += time.time() - t
            if cache[x, o]:
                hits.append((st, en, mv))
        top = [h for h in hits if not any(g[0] <= h[0] and h[1] <= g[1] and g != h for g in hits)]
        saved = sum(en - st - 1 for st, en, _ in top)
        print(f"root {f[1]} ({f[3]}): {nodes} nodes, {len(dumps)} dumped, {len(hits)} hits, saved {saved} ({100 * saved / nodes:.2f} %), hit depths {sorted(set(m for _, _, m in top))}")
        tot["roots"] += 1; tot["nodes"] += nodes; tot["dumped"] += len(dumps); tot["hits"] += len(hits); tot["saved"] += saved
        dumps = []
        sys.stdout.flush()
print(f"TOTAL: {tot['roots']} roots, {tot['nodes']} nodes, {tot['dumped']} dumped nodes, {tot['hits']} SAT hits, saved {tot['saved']} nodes = {100 * tot['saved'] / max(1, tot['nodes']):.2f} %, SAT time {tot['sat_s']:.1f} s for {len(cache)} distinct positions")
