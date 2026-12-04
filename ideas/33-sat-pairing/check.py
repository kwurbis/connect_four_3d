"""Idea 33: does a general H/V answer table refute the attacker?

Position: X to move, X attacks, O (the defender) answers every X move.
Each column c with height h and e = 4 - h empty cells is either
  * V: X plays, O on top (O gets the cells h+1, h+3), e even, or
  * paired with a column d for k levels (both columns' next k cells form
    lock-step pairs (c, h_c+i)-(d, h_d+i), any height difference), then V
    for the rest; k has the parity of e_c and e_d.
No cell is left over, so O always has a legal answer. If every X line
holds an O stone, an O cell of a V part, or a whole pair, X cannot win.
The solver's pairing rule is the special case: V for even columns, pairs
only between odd columns.

Reads collect33 lines from stdin; prints per position: moves value nodes
pairing pairing_ae sat seconds. Run: python3 check.py < out/positions.txt
"""
import itertools, sys, time
from ortools.sat.python import cp_model
sys.path.insert(0, __file__.rsplit("/", 2)[0] + "/31-mirror-strategies")
from mixed_pairing import LINES

def table_exists(x, o, time_limit=10.0):
    occ = x | o
    h = [sum(occ >> (c + 16 * z) & 1 for z in range(4)) for c in range(16)]
    e = [4 - v for v in h]
    att = [l for l in LINES if not any(o >> i & 1 for i in l)]
    if not att:
        return True
    m = cp_model.CpModel()
    V = {c: m.NewBoolVar("") for c in range(16) if e[c] % 2 == 0}
    P = {}
    for c, d in itertools.combinations(range(16), 2):
        if e[c] % 2 == e[d] % 2:
            for k in range(1, min(e[c], e[d]) + 1):
                if k % 2 == e[c] % 2:
                    P[c, d, k] = m.NewBoolVar("")
    for c in range(16):
        terms = ([V[c]] if c in V else []) + [v for (a, b, k), v in P.items() if c in (a, b)]
        if not terms:
            return False
        m.AddExactlyOne(terms)
    def o_cell(c, z):
        if z < h[c]:
            return []
        t = [V[c]] if c in V and (z - h[c]) % 2 == 1 else []
        t += [v for (a, b, k), v in P.items() if c in (a, b) and z >= h[c] + k and (z - h[c] - k) % 2 == 1]
        return t
    for l in att:
        ev = []
        for i in l:
            if not (occ >> i & 1):
                ev += o_cell(i & 15, i >> 4)
        for a, b in itertools.combinations(l, 2):
            ca, za, cb, zb = a & 15, a >> 4, b & 15, b >> 4
            if ca == cb or (occ >> a & 1) or (occ >> b & 1):
                continue
            ia, ib = za - h[ca], zb - h[cb]
            if ia == ib:
                key = (min(ca, cb), max(ca, cb))
                ev += [v for (p, q, k), v in P.items() if (p, q) == key and k > ia]
        if not ev:
            return False
        m.AddBoolOr(ev)
    sv = cp_model.CpSolver()
    sv.parameters.max_time_in_seconds = time_limit
    sv.parameters.num_workers = 1
    st = sv.Solve(m)
    if st == cp_model.UNKNOWN:
        return None
    return st in (cp_model.OPTIMAL, cp_model.FEASIBLE)

if __name__ == "__main__":
    for line in sys.stdin:
        f = line.split()
        if len(f) < 7:
            continue
        x, o = int(f[0], 16), int(f[1], 16)
        t = time.time()
        r = table_exists(x, o)
        print(f"{f[2]} {f[3]} {f[4]} {f[5]} {f[6]} {'?' if r is None else int(r)} {time.time() - t:.4f}")
        sys.stdout.flush()
