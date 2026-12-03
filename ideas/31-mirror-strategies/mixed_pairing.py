"""Idea 31, part E: X's first stone, then a mixed column strategy for X.

Every column gets a type: k "H" layers at the bottom (level pairs with a
partner column of the same type, answered at the same height), then "V"
pairs above (O plays, X answers directly on top). An odd V part leaves a
lone cell "L": if O takes it, X has a free move (counted, not used).

Owner strings, layer 0 (bottom) first:
  columns != s:  k0 OXOX | k1 HLOX, HOXL | k2 HHOX | k3 HHHL | k4 HHHH
  column s (X stone at layer 0): XOXL, XLOX (self) or shifted with a
  partner t: XSOX/SLOX|SOXL (j=1), XSSL/SSOX (j=2), XSSS/SSSL (j=3),
  where (s, z+1)-(t, z) is a pair for z < j.
A line is closed if it holds an X cell or both cells of a pair; open
otherwise. CP-SAT finds the minimum number of open lines, then the fewest
lone cells among those.

Run: python3 mixed_pairing.py   (needs: pip install ortools)
"""
import itertools, sys
from ortools.sat.python import cp_model

def lines():
    cells = list(itertools.product(range(4), repeat=3))
    out = set()
    for d in itertools.product((-1, 0, 1), repeat=3):
        if d == (0, 0, 0):
            continue
        for (x, y, z) in cells:
            l = [(x + i * d[0], y + i * d[1], z + i * d[2]) for i in range(4)]
            if all(0 <= v < 4 for p in l for v in p):
                out.add(frozenset(p[0] + 4 * p[1] + 16 * p[2] for p in l))
    return [sorted(l) for l in out]

LINES = lines()
assert len(LINES) == 76
COL = ["OXOX", "HLOX", "HOXL", "HHOX", "HHHL", "HHHH"]
KOF = lambda o: o.count("H")
S_SELF = ["XOXL", "XLOX"]
SHIFT = {1: ("XSOX", ["SLOX", "SOXL"]), 2: ("XSSL", ["SSOX"]), 3: ("XSSS", ["SSSL"])}

def kind(l):
    cs = {i & 15 for i in l}
    zs = {i >> 4 for i in l}
    return "vertical" if len(cs) == 1 else "flat" if len(zs) == 1 else "rising"

def solve(s, col_opts=COL, s_self=S_SELF, shifts=(1, 2, 3), min_lone=True, time=600, max_lone=None, forbid=(), closed_below=0):
    m = cp_model.CpModel()
    cols = [c for c in range(16) if c != s]
    opt = {}  # (c, owner string, tag) -> bool
    for c in cols:
        for o in col_opts:
            opt[c, o, "n"] = m.NewBoolVar("")
        for j in shifts:
            for o in SHIFT[j][1]:
                opt[c, o, j] = m.NewBoolVar("")
    sopt = {o: m.NewBoolVar("") for o in s_self}
    for j in shifts:
        sopt[SHIFT[j][0]] = m.NewBoolVar("")
    m.AddExactlyOne(sopt.values())
    for c in cols:
        m.AddExactlyOne([v for (cc, o, t), v in opt.items() if cc == c])
    for j in shifts:
        m.Add(sum(v for (c, o, t), v in opt.items() if t == j) == sopt[SHIFT[j][0]])
    # level pairs among normal columns with equal k >= 1
    K = {(c, k): sum(v for (cc, o, t), v in opt.items() if cc == c and t == "n" and KOF(o) == k) for c in cols for k in range(5)}
    P = {}
    for c, d in itertools.combinations(cols, 2):
        P[c, d] = m.NewBoolVar("")
        for k in range(5):
            m.Add(K[c, k] == K[d, k]).OnlyEnforceIf(P[c, d])
    for c in cols:
        m.Add(sum(P[min(c, d), max(c, d)] for d in cols if d != c) == sum(K[c, k] for k in range(1, 5)))
    def owner(c, z, ch):
        if c == s:
            return sum(v for o, v in sopt.items() if o[z] == ch)
        return sum(v for (cc, o, t), v in opt.items() if cc == c and o[z] == ch)
    closed = []
    for l in LINES:
        ev = []
        for cell in l:
            c, z = cell & 15, cell >> 4
            ev.append(owner(c, z, "X"))
        for a, b in itertools.combinations(l, 2):
            ca, za, cb, zb = a & 15, a >> 4, b & 15, b >> 4
            if za == zb and ca != s and cb != s:  # level pair at layer z
                e = m.NewBoolVar("")
                m.AddImplication(e, P[min(ca, cb), max(ca, cb)])
                m.Add(e <= owner(ca, za, "H"))
                ev.append(e)
            for (u, zu), (w, zw) in (((ca, za), (cb, zb)), ((cb, zb), (ca, za))):
                if u == s and w != s and zu == zw + 1:  # shifted pair (s, z+1)-(t, z)
                    e = m.NewBoolVar("")
                    m.Add(e <= owner(u, zu, "S"))
                    m.Add(e <= owner(w, zw, "S"))
                    ev.append(e)
        cl = m.NewBoolVar("")
        m.Add(cl <= sum(ev))
        closed.append(cl)
    for l, cl in zip(LINES, closed):
        if min(i >> 4 for i in l) < closed_below:
            m.Add(cl == 1)
    for plan in forbid:  # exclude these plans (types of all columns)
        lits = [opt[c, o, t] for (c, o, t) in opt if plan[c] == o] + [v for o, v in sopt.items() if plan[s] == o]
        m.Add(sum(lits) <= 15)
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
    if min_lone:
        m.Add(sum(closed) >= 76 - best)
        m.Minimize(lone)
        st = sv.Solve(m)
    plan = {}
    for c in range(16):
        if c == s:
            plan[c] = next(o for o, v in sopt.items() if sv.Value(v))
        else:
            plan[c] = next(o for (cc, o, t), v in opt.items() if cc == c and sv.Value(v))
    pairs = [(c, d) for (c, d), v in P.items() if sv.Value(v)]
    return best, proven, plan, pairs

def check(s, plan, pairs):
    """independent recount of the open lines of a plan"""
    partner = {}
    for c, d in pairs:
        assert KOF(plan[c]) == KOF(plan[d]) >= 1 and plan[c][0] == "H"
        partner[c], partner[d] = d, c
    for c in range(16):
        assert c == s or (plan[c][0] == "H") == (c in partner) or plan[c][0] == "S"
    t = [c for c in range(16) if c != s and plan[c][0] == "S"]
    assert len(t) == plan[s].count("S") // max(1, plan[s].count("S")) * (1 if "S" in plan[s] else 0)
    openl = []
    for l in LINES:
        cl = False
        for cell in l:
            if plan[cell & 15][cell >> 4] == "X":
                cl = True
        for a, b in itertools.combinations(l, 2):
            ca, za, cb, zb = a & 15, a >> 4, b & 15, b >> 4
            if za == zb and partner.get(ca) == cb and plan[ca][za] == "H":
                cl = True
            for (u, zu), (w, zw) in (((ca, za), (cb, zb)), ((cb, zb), (ca, za))):
                if u == s and w in t and zu == zw + 1 and plan[u][zu] == "S" and plan[w][zw] == "S":
                    cl = True
        if not cl:
            openl.append(l)
    return openl

def show(s, plan, pairs):
    print("    column types (x=0..3 across, y=0..3 down; layers bottom to top):")
    for y in range(4):
        print("     " + "  ".join(plan[x + 4 * y] + ("*" if x + 4 * y == s else " ") for x in range(4)))
    print("    level pairs:", " ".join(f"{c:x}{d:x}" for c, d in pairs) or "-")
    openl = check(s, plan, pairs)
    kinds = {}
    for l in openl:
        kinds[kind(l)] = kinds.get(kind(l), 0) + 1
    lone = sum(o.count("L") for o in plan.values())
    print(f"    open (recounted): {len(openl)} {kinds}; lone cells (free moves of X): {lone}")
    print("    open lines:", " ".join("-".join(f"{i & 15:x}{(i >> 4) + 1}" for i in l) for l in openl))
    return len(openl)

if __name__ == "__main__" and sys.argv[1:2] == ["tradeoff"]:
    for name, s in [("corner (0,0)", 0), ("edge (1,0)", 1), ("centre (1,1)", 5)]:
        for L in range(1, 8):
            b, pr, plan, pairs = solve(s, max_lone=L)
            print(f"== {name}, at most {L} lone cells: min open {b} (proven optimal: {pr})")
            assert show(s, plan, pairs) == b
            sys.stdout.flush()
elif __name__ == "__main__":
    for name, s in [("corner (0,0)", 0), ("edge (1,0)", 1), ("centre (1,1)", 5)]:
        b, pr, plan, pairs = solve(s, col_opts=["OXOX", "HHHH"], s_self=["XOXL"], shifts=(3,))
        print(f"== {name}, check against part D (types k0, k4 only): min open {b} (proven: {pr})")
        b, pr, plan, pairs = solve(s)
        print(f"== {name}, all mixed types: min open {b} (proven optimal: {pr})")
        assert show(s, plan, pairs) == b
        sys.stdout.flush()
