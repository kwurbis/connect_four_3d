"""Idea 34: does a *blind* draw strategy exist on a small board?

The defender D answers every attacker move by a column that depends only on
(height profile after the attacker's move, attacker's column) -- not on who
owns which stones.  SAT: one choice literal per (profile, column, answer),
one reach literal per position; the attacker must never complete a line
before the defender does.

usage: python3 wall_sat.py <hex columns> <defender O|X>
"""
import sys
from itertools import product
from pysat.solvers import Cadical153

cols = [int(ch, 16) for ch in sys.argv[1]]
defender = sys.argv[2] if len(sys.argv) > 2 else "O"
colset = set(cols)

# all 76 lines of the 4x4x4 cube, cell = x + 4y + 16z
def lines76():
    out = set()
    dirs = [(dx, dy, dz) for dx in (-1, 0, 1) for dy in (-1, 0, 1) for dz in (-1, 0, 1) if (dx, dy, dz) != (0, 0, 0)]
    for x, y, z in product(range(4), repeat=3):
        for dx, dy, dz in dirs:
            cells = []
            for k in range(4):
                a, b, c = x + k * dx, y + k * dy, z + k * dz
                if not (0 <= a < 4 and 0 <= b < 4 and 0 <= c < 4):
                    break
                cells.append(a + 4 * b + 16 * c)
            if len(cells) == 4:
                out.add(tuple(sorted(cells)))
    return sorted(out)

L = [l for l in lines76() if all(c % 16 in colset for c in l)]
LM = [sum(1 << c for c in l) for l in L]
def has_line(m):
    return any(m & lm == lm for lm in LM)

ncell = 4 * len(cols)
nvar = [0]
def new():
    nvar[0] += 1
    return nvar[0]

reach = {}
choice = {}
clauses = []

def R(pos):
    if pos not in reach:
        reach[pos] = new()
    return reach[pos]

def heights(a, b):
    occ = a | b
    return tuple(sum(1 for z in range(4) if occ >> (c + 16 * z) & 1) for c in cols)

def legal(a, b):
    h = heights(a, b)
    return [(i, c + 16 * h[i]) for i, c in enumerate(cols) if h[i] < 4]

# positions are (attacker mask, defender mask) with the attacker to move
att_first = defender == "O"
root = (0, 0)
if not att_first:
    # X (defender) must move first: try every first move -- handled by an extra choice
    pass

clauses.append([R(root)] if att_first else [])
todo = [root] if att_first else []
first_choice = []
if not att_first:
    # defender X plays its first stone in any column (choice literal), then attacker O moves
    for i, c in legal(0, 0):
        v = new()
        first_choice.append(v)
        p = (0, 1 << c)
        clauses.append([-v, R(p)])
        todo.append(p)
    clauses.append(first_choice)

seen = set(todo)
while todo:
    a, d = todo.pop()
    r = reach[(a, d)]
    for i, cell in legal(a, d):
        a2 = a | (1 << cell)
        if has_line(a2):
            clauses.append([-r])      # attacker completes a line: must be unreachable
            break
        if (a2 | d).bit_count() == ncell:
            continue
        key = (heights(a2, d), i)
        opts = legal(a2, d)
        if key not in choice:
            choice[key] = {j: new() for j, _ in opts}
            clauses.append(list(choice[key].values()))
        for j, cell2 in opts:
            d2 = d | (1 << cell2)
            if has_line(d2):
                continue                # defender wins: game over, fine
            if (a2 | d2).bit_count() == ncell:
                continue                # full board: draw
            p = (a2, d2)
            clauses.append([-r, -choice[key][j], R(p)])
            if p not in seen:
                seen.add(p)
                todo.append(p)

clauses = [c for c in clauses if c]
s = Cadical153(bootstrap_with=clauses)
ok = s.solve()
print(f"columns {sys.argv[1]} defender {defender}: lines {len(L)}, positions {len(reach)}, "
      f"profile keys {len(choice)}, clauses {len(clauses)} -> {'BLIND DRAW STRATEGY EXISTS' if ok else 'no blind strategy'}")
if ok:
    m = set(v for v in s.get_model() if v > 0)
    used = sum(1 for p, v in reach.items() if v in m)
    print(f"  reached positions under the strategy: {used}")
