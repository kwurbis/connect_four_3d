"""Idea 31, part G: an H/V answer table for O (the second player).

X moves first, O answers every X move from a fixed table. Column types
(layers bottom first), from O's point of view:
  k0 XOXO (X plays, O on top) | k2 HHXO | k4 HHHH (level pairs with a
  partner column of the same type) | k1 HXOL, HLXO | k3 HHHL (lone cell L:
  if X takes it, O has a free move).
With k in {0, 2, 4} there is no lone cell: 64 cells, every X move has
an answer, and the answer is always legal. A table with 0 open X lines
would then prove that X cannot win.

A line is closed for X if it holds an O cell or a complete level pair.
CP-SAT minimises the open lines (then the lone cells).

Run: python3 o_table.py
"""
import itertools, sys
from ortools.sat.python import cp_model
from mixed_pairing import LINES, kind

ALL = ["XOXO", "HXOL", "HLXO", "HHXO", "HHHL", "HHHH"]
KOF = lambda o: o.count("H")

def solve(types, time=600, max_lone=None, sym=None):
    m = cp_model.CpModel()
    opt = {(c, o): m.NewBoolVar("") for c in range(16) for o in types}
    for c in range(16):
        m.AddExactlyOne(opt[c, o] for o in types)
    K = {(c, k): sum(opt[c, o] for o in types if KOF(o) == k) for c in range(16) for k in range(5)}
    P = {}
    for c, d in itertools.combinations(range(16), 2):
        P[c, d] = m.NewBoolVar("")
        for k in range(5):
            m.Add(K[c, k] == K[d, k]).OnlyEnforceIf(P[c, d])
    for c in range(16):
        m.Add(sum(P[min(c, d), max(c, d)] for d in range(16) if d != c) == sum(K[c, k] for k in range(1, 5)))
    if sym:  # floor symmetry: types and pairs invariant
        for c in range(16):
            for o in types:
                m.Add(opt[c, o] == opt[sym[c], o])
        for (c, d), v in P.items():
            a, b = sorted((sym[c], sym[d]))
            m.Add(v == P[a, b])
    owner = lambda c, z, ch: sum(opt[c, o] for o in types if o[z] == ch)
    closed = []
    for l in LINES:
        ev = [owner(i & 15, i >> 4, "O") for i in l]
        for a, b in itertools.combinations(l, 2):
            ca, za, cb, zb = a & 15, a >> 4, b & 15, b >> 4
            if za == zb:
                e = m.NewBoolVar("")
                m.AddImplication(e, P[min(ca, cb), max(ca, cb)])
                m.Add(e <= owner(ca, za, "H"))
                ev.append(e)
        cl = m.NewBoolVar("")
        m.Add(cl <= sum(ev))
        closed.append(cl)
    lone = sum(owner(c, z, "L") for c in range(16) for z in range(4))
    if max_lone is not None:
        m.Add(lone <= max_lone)
    m.Maximize(sum(closed))
    sv = cp_model.CpSolver()
    sv.parameters.max_time_in_seconds = time
    sv.parameters.num_workers = 4
    st = sv.Solve(m)
    if st not in (cp_model.OPTIMAL, cp_model.FEASIBLE):
        return None
    best = 76 - round(sv.ObjectiveValue())
    proven = st == cp_model.OPTIMAL
    m.Add(sum(closed) >= 76 - best)
    m.Minimize(lone)
    sv.Solve(m)
    plan = {c: next(o for o in types if sv.Value(opt[c, o])) for c in range(16)}
    pairs = [(c, d) for (c, d), v in P.items() if sv.Value(v)]
    return best, proven, plan, pairs

def recount(plan, pairs):
    partner = {}
    for c, d in pairs:
        assert KOF(plan[c]) == KOF(plan[d]) >= 1
        partner[c], partner[d] = d, c
    assert all((KOF(plan[c]) >= 1) == (c in partner) for c in range(16))
    out = []
    for l in LINES:
        cl = any(plan[i & 15][i >> 4] == "O" for i in l)
        for a, b in itertools.combinations(l, 2):
            if a >> 4 == b >> 4 and partner.get(a & 15) == b & 15 and plan[a & 15][a >> 4] == "H":
                cl = True
        if not cl:
            out.append(l)
    return out

def show(plan, pairs):
    for y in range(4):
        print("     " + "  ".join(plan[x + 4 * y] for x in range(4)))
    print("    level pairs:", " ".join(f"{c:x}{d:x}" for c, d in pairs) or "-")
    op = recount(plan, pairs)
    ks = {}
    for l in op:
        ks[kind(l)] = ks.get(kind(l), 0) + 1
    print(f"    open (recounted): {len(op)} {ks}; lone cells: {sum(o.count('L') for o in plan.values())}")
    print("    open lines:", " ".join("-".join(f"{i & 15:x}{(i >> 4) + 1}" for i in l) for l in op))
    return len(op)

if __name__ == "__main__":
    pm = [15 - c for c in range(16)]
    for name, types, ml, sym in [
        ("check: k0/k4 only (part A, expect 20)", ["XOXO", "HHHH"], None, None),
        ("no lone cells: k0, k2, k4", ["XOXO", "HHXO", "HHHH"], None, None),
        ("no lone cells, point-symmetric", ["XOXO", "HHXO", "HHHH"], None, pm),
        ("all types, at most 2 lone cells", ALL, 2, None),
        ("all types, any number of lone cells", ALL, None, None),
    ]:
        r = solve(types, max_lone=ml, sym=sym)
        if r is None:
            print(f"== {name}: infeasible")
            continue
        b, pr, plan, pairs = r
        print(f"== {name}: min open X lines {b} (proven optimal: {pr})")
        assert show(plan, pairs) == b
        sys.stdout.flush()
