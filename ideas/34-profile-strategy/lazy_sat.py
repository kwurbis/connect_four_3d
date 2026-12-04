"""Idea 34: blind (profile) draw strategies, lazy SAT + independent check.

Defender D answers each attacker move by a column that depends only on
(height profile after the attacker's move, attacker's column).  Positions are
added to the SAT instance only when the current model reaches them, so the
instance stays small when a strategy exists; an UNSAT answer on the partial
instance is final (its clauses are a subset of the full instance).
Found strategies are re-checked by an exhaustive attacker search.

usage: python3 lazy_sat.py <hex columns> <defender O|X> [x-first-column]
"""
import sys, time, os
DEPTH = int(os.environ.get('DEPTH', '99'))  # attacker moves to survive
from itertools import product
from pysat.solvers import Cadical153

cols = [int(ch, 16) for ch in sys.argv[1]]
defender = sys.argv[2]
colset = set(cols)

def lines76():
    out = set()
    dirs = [(dx, dy, dz) for dx in (-1, 0, 1) for dy in (-1, 0, 1) for dz in (-1, 0, 1) if (dx, dy, dz) != (0, 0, 0)]
    for x, y, z in product(range(4), repeat=3):
        for dx, dy, dz in dirs:
            cells = [(x + k*dx) + 4*(y + k*dy) + 16*(z + k*dz) for k in range(4)
                     if 0 <= x + k*dx < 4 and 0 <= y + k*dy < 4 and 0 <= z + k*dz < 4]
            if len(cells) == 4:
                out.add(tuple(sorted(cells)))
    return sorted(out)

LM = [sum(1 << c for c in l) for l in lines76() if all(c % 16 in colset for c in l)]
AT = {}
for lm in LM:
    for c in range(64):
        if lm >> c & 1:
            AT.setdefault(c, []).append(lm)
def has_line(m, cell):
    """does the stone just placed on `cell` complete a line of m?"""
    return any(m & lm == lm for lm in AT.get(cell, ()))
ncell = 4 * len(cols)

def heights(occ):
    return tuple(sum((occ >> (c + 16*z)) & 1 for z in range(4)) for c in cols)

def legal(occ):
    h = heights(occ)
    return [(i, c + 16*h[i]) for i, c in enumerate(cols) if h[i] < 4]

solver = Cadical153()
nv = [0]
def new():
    nv[0] += 1
    return nv[0]
reach, choice, expanded = {}, {}, set()
def R(p):
    if p not in reach:
        reach[p] = new()
    return reach[p]
def C(key, opts):
    if key not in choice:
        choice[key] = {j: new() for j, _ in opts}
        solver.add_clause(list(choice[key].values()))
    return choice[key]

roots = []
if defender == "O":
    roots = [(0, 0)]
    solver.add_clause([R((0, 0))])
else:
    first = [int(sys.argv[3], 16)] if len(sys.argv) > 3 else cols
    fv = []
    for c in first:
        v = new(); fv.append(v)
        p = (0, 1 << c)
        solver.add_clause([-v, R(p)])
        roots.append(p)
    solver.add_clause(fv)

def expand(p):
    a, d = p
    r = reach[p]
    if a.bit_count() >= DEPTH:
        return
    for i, cell in legal(a | d):
        a2 = a | (1 << cell)
        if has_line(a2, cell):
            solver.add_clause([-r]); return
        if (a2 | d).bit_count() == ncell:
            continue
        opts = legal(a2 | d)
        ch = C((heights(a2 | d), i), opts)
        for j, cell2 in opts:
            d2 = d | (1 << cell2)
            if has_line(d2, cell2) or (a2 | d2).bit_count() == ncell:
                continue
            solver.add_clause([-r, -ch[j], R((a2, d2))])

t0 = time.time()
rounds = 0
def model_strategy(m):
    st = {}
    for key, opts in choice.items():
        for j, v in opts.items():
            if v in m:
                st[key] = j; break
    return st
def closure(st, m):
    """positions reached when the defender follows st; returns unexpanded ones"""
    out, seen = [], set()
    stack = [p for p in roots if reach.get(p) in m]
    while stack:
        p = stack.pop()
        if p in seen:
            continue
        seen.add(p)
        if p not in expanded:
            out.append(p); continue
        a, d = p
        if a.bit_count() >= DEPTH:
            continue
        for i, cell in legal(a | d):
            a2 = a | (1 << cell)
            if has_line(a2, cell) or (a2 | d).bit_count() == ncell:
                continue
            occ = a2 | d
            h = heights(occ)
            j = st[(h, i)]
            cell2 = cols[j] + 16*h[j]
            d2 = d | (1 << cell2)
            if has_line(d2, cell2) or (a2 | d2).bit_count() == ncell:
                continue
            stack.append((a2, d2))
    return out, len(seen)
for p in roots:
    R(p)
while True:
    rounds += 1
    if not solver.solve():
        print(f"{sys.argv[1]} defender {defender}: NO blind strategy "
              f"(rounds {rounds}, positions {len(reach)}, expanded {len(expanded)}, keys {len(choice)}, {time.time()-t0:.0f}s)")
        sys.exit(0)
    m = set(v for v in solver.get_model() if v > 0)
    new_pos, nreach = closure(model_strategy(m), m)
    if not new_pos:
        break
    for p in new_pos:
        expanded.add(p); expand(p)
    if rounds % 50 == 0:
        print(f"  round {rounds}: reached {nreach}, expanded {len(expanded)}, keys {len(choice)}, {time.time()-t0:.0f}s", flush=True)

# extract one answer per key and verify independently
strat = {}
for key, opts in choice.items():
    for j, v in opts.items():
        if v in m:
            strat[key] = j; break

memo = {}
def attacker_wins(a, d):
    """attacker to move; defender follows strat; True if attacker can complete a line first"""
    k = (a, d)
    if k in memo:
        return memo[k]
    res = False
    if a.bit_count() >= DEPTH:
        memo[k] = False
        return False
    for i, cell in legal(a | d):
        a2 = a | (1 << cell)
        if has_line(a2, cell):
            res = True; break
        occ = a2 | d
        if occ.bit_count() == ncell:
            continue
        key = (heights(occ), i)
        if key not in strat:
            res = True; break          # strategy undefined here: count as failure
        j = strat[key]
        h = heights(occ)
        assert h[j] < 4, "illegal answer"
        cell2 = cols[j] + 16*h[j]
        d2 = d | (1 << cell2)
        if has_line(d2, cell2) or (a2 | d2).bit_count() == ncell:
            continue
        if attacker_wins(a2, d2):
            res = True; break
    memo[k] = res
    return res

sys.setrecursionlimit(10000)
if defender == "O":
    ok = not attacker_wins(0, 0)
else:
    ok = any(not attacker_wins(0, 1 << c) and reach.get((0, 1 << c)) in m for c in [cc for cc in cols])
print(f"{sys.argv[1]} defender {defender}: BLIND STRATEGY FOUND (rounds {rounds}, positions {len(reach)}, "
      f"keys used {len(strat)}, {time.time()-t0:.0f}s); independent check: {'OK' if ok else 'FAILED'}, "
      f"positions checked {len(memo)}")
