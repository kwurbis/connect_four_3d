"""Compares X move orderings by the cost of trying moves in order until the
first winning one (losing or unresolved moves cost their full search).
Input: lines of the `movecost` example. Usage: analyze.py FILE..."""
import numpy as np, sys
from collections import defaultdict

NAMES = ['score', 'forcing', 'o_replies', 'x_threats', 'new_z2', 'o_threats', 'z', 'rule', 'probe', 'x_two', 'o_live', 'o_two']
rows = []
for f in sys.argv[1:]:
    for l in open(f):
        v = l.split()
        if len(v) == 5 + len(NAMES):
            rows.append((f + v[0], int(v[1]), int(v[2]), int(v[3]), int(v[4]), [float(x) for x in v[5:]]))
pos = defaultdict(list)
for r in rows:
    pos[r[0]].append(r)
pos = {k: v for k, v in pos.items() if any(m[3] == 1 for m in v)}
# HARD=n: only positions whose cheapest winning move costs more than n nodes
import os
hard = int(os.environ.get('HARD', '0'))
pos = {k: v for k, v in pos.items() if min(m[4] for m in v if m[3] == 1) > hard}
print(f"{len(pos)} positions, {sum(len(v) for v in pos.values())} moves")

def seq_cost(moves, key):
    c = 0
    for m in sorted(moves, key=key):
        c += m[4]
        if m[3] == 1:
            return c
    return c

def oracle(moves):
    return min(m[4] for m in moves if m[3] == 1)

F = lambda m, n: m[5][NAMES.index(n)]
orders = {
    'solver (move score)': lambda m: (-F(m, 'score'), m[2]),
    'fewest O replies': lambda m: (F(m, 'o_replies'), -F(m, 'score'), m[2]),
    'probe win first, then move score': lambda m: (-F(m, 'probe'), -F(m, 'score'), m[2]),
    'probe, then fewest O replies': lambda m: (-F(m, 'probe'), F(m, 'o_replies'), -F(m, 'score'), m[2]),
    'fewest O live lines': lambda m: (F(m, 'o_live'), -F(m, 'score'), m[2]),
    'most X threats': lambda m: (-F(m, 'x_threats'), -F(m, 'score'), m[2]),
    'random (mean of 20)': None,
}

# learned: logistic P(win) and least squares log cost of winning moves, 5-fold by position
keys = sorted(pos)
fold = {k: i % 5 for i, k in enumerate(keys)}
def feat(m):
    x = np.array(m[5]); x[0] = np.log1p(x[0])
    return x
learned = {}
for f in range(5):
    tr = [m for k in keys if fold[k] != f for m in pos[k] if m[3] != 2]
    X = np.array([feat(m) for m in tr]); mu, sd = X.mean(0), X.std(0) + 1e-9
    Xb = np.column_stack([(X - mu) / sd, np.ones(len(X))])
    y = np.array([m[3] for m in tr], float)
    b = np.zeros(Xb.shape[1])
    for _ in range(2000):
        p = 1 / (1 + np.exp(-Xb @ b)); b -= 0.5 * Xb.T @ (p - y) / len(y)
    w = y == 1
    lc = np.log2(np.array([m[4] for m in tr], float) + 1)
    A = Xb[w]; c = np.linalg.solve(A.T @ A + 1e-3 * np.eye(A.shape[1]), A.T @ lc[w])
    for k in keys:
        if fold[k] == f:
            for m in pos[k]:
                xb = np.append((feat(m) - mu) / sd, 1)
                pw = 1 / (1 + np.exp(-xb @ b))
                learned[(k, m[2])] = (xb @ c) - np.log2(max(pw, 1e-6))
orders['learned (expected cost)'] = lambda m: learned[(m[0], m[2])]
orders['probe win first, then learned'] = lambda m: (-F(m, 'probe'), learned[(m[0], m[2])])

def widening(moves, weight=None, b0=1000.0):
    """Iterative widening with kept work: in round k every unresolved move may
    use weight * b0 * 4^k nodes in total; stops when a winning move resolves."""
    w = [1.0] * len(moves) if weight is None else [weight(m) for m in moves]
    b = b0
    while True:
        lim = [wi * b for wi in w]
        if any(m[3] == 1 and m[4] <= l for m, l in zip(moves, lim)):
            return sum(min(m[4], l) for m, l in zip(moves, lim))
        b *= 4

def rank_weight(key, base):
    def make(v):
        order = sorted(v, key=key)
        r = {id(m): i for i, m in enumerate(order)}
        return lambda m: base ** (-r[id(m)])
    return make

hedges = {
    'widening, uniform': None,
    'widening, weight 2^-rank (move score)': rank_weight(lambda m: (-F(m, 'probe'), -F(m, 'score'), m[2]), 2.0),
    'widening, weight 2^-rank (learned)': rank_weight(lambda m: learned[(m[0], m[2])], 2.0),
    'widening, weight 4^-rank (learned)': rank_weight(lambda m: learned[(m[0], m[2])], 4.0),
}

rng = np.random.default_rng(1)
for depth in sorted({v[0][1] for v in pos.values()}) + [None]:
    sel = [v for v in pos.values() if depth is None or v[0][1] == depth]
    orc = np.array([oracle(v) for v in sel], float)
    print(f"\n{'all' if depth is None else depth} stones: {len(sel)} positions; cheapest winning move: median {np.median(orc):.0f} nodes")
    print(f"  {'ordering':32} {'cost / oracle (geomean)':>24} {'total / oracle total':>21} {'first move wins':>16}")
    for name, key in orders.items():
        if key is None:
            costs = np.array([np.mean([seq_cost(v, lambda m: rng.random()) for _ in range(20)]) for v in sel])
            first = np.nan
        else:
            costs = np.array([seq_cost(v, key) for v in sel], float)
            first = np.mean([sorted(v, key=key)[0][3] == 1 for v in sel])
        print(f"  {name:32} {np.exp(np.mean(np.log((costs + 1) / (orc + 1)))):24.2f} {costs.sum() / orc.sum():21.2f} {first:16.2f}")
    for name, mk in hedges.items():
        costs = np.array([widening(v, None if mk is None else mk(v)) for v in sel], float)
        print(f"  {name:40} {np.exp(np.mean(np.log((costs + 1) / (orc + 1)))):16.2f} {costs.sum() / orc.sum():21.2f}")
