"""Searches the cubes of fixpoint_sat.py (DUMP files) for recurring structure.

A cube c of root s_r is a partial assignment of free cells of s_r (values R,
G, or . = empty) such that Red does not win any position extending s_r that
contains c. For each literal (x, v): z = height (1..4), d = free cells below
x in the root's column (d = 0: x is playable at the root).

Reports
 A. literals by height and by d, against the free cells available;
 B. line states: for each line that a cube touches, the cells of the line
    as root stones (R/G), cube literals (r/g/e), or open (?);
 C. sub-patterns of 2-3 literals linked by lines, not all in one column, canonical under
    the 8 symmetries, with the number of distinct roots and the lift
    (count · N / product of the literal counts; > 1: together more often
    than independent literals).

Usage: python3 mine_cubes.py cubes.jsonl [...]
"""
import sys, json, itertools as it, collections
from fixpoint_sat import LINES, THRU

# the 8 symmetries of the 4x4 floor plan
def sym_cell(k, i):
    x, y, z = i % 4, (i // 4) % 4, i // 16
    if k & 4:
        x, y = y, x
    if k & 1:
        x = 3 - x
    if k & 2:
        y = 3 - y
    return x + 4 * y + 16 * z

def name(i):
    return 'abcd'[i % 4] + str((i // 4) % 4 + 1) + '/' + str(i // 16 + 1)

roots = []
for f in sys.argv[1:]:
    for l in open(f):
        r = json.loads(l)
        r['cubes'] = [{int(x): v for x, v in cu.items()} for cu in r['cubes']]
        roots.append(r)
N = sum(len(r['cubes']) for r in roots)
print(f"{len(roots)} roots ({sum(r['result'] is True for r in roots)} Red wins), {N} cubes")

def dfree(root, x):
    c, z = x % 16, x // 16
    return sum(1 for zz in range(z) if root[c + 16 * zz] == '.')

# A. marginals
avail = collections.Counter()
lit = collections.Counter()
for r in roots:
    s = r['root']
    free = [x for x in range(64) if s[x] == '.']
    for cu in r['cubes']:
        for x in free:
            avail[(x // 16 + 1, dfree(s, x))] += 1
        for x, v in cu.items():
            lit[(x // 16 + 1, dfree(s, x), v)] += 1
print("\nA. share of the free cells that a cube fixes, by height z and free cells below d")
print("   z  d   fixed   of which R    G    empty")
for (z, d) in sorted(avail):
    a = avail[(z, d)]
    n = sum(lit[(z, d, v)] for v in 'RG.')
    if a < 50:
        continue
    print(f"   {z}  {d}   {100*n/a:5.1f}%   {100*lit[(z,d,'R')]/max(1,n):5.1f}% {100*lit[(z,d,'G')]/max(1,n):5.1f}% {100*lit[(z,d,'.')]/max(1,n):5.1f}%")

# B. line states
states = collections.Counter()
nlines = 0
for r in roots:
    s = r['root']
    for cu in r['cubes']:
        touched = {L for x in cu for L in THRU[x]}
        for L in touched:
            if any(s[y] == 'R' for y in L) and any(s[y] == 'G' for y in L):
                continue  # dead for both at the root
            R = sum(1 for y in L if s[y] == 'R' or cu.get(y) == 'R')
            G = sum(1 for y in L if s[y] == 'G' or cu.get(y) == 'G')
            E = sum(1 for y in L if cu.get(y) == '.')
            U = 4 - R - G - E
            if R and G:
                key = 'dead (both colours)'
            else:
                key = f"{'Red' if R else 'Yellow' if G else 'empty'} {max(R, G)}, fixed empty {E}, open {U}"
            states[key] += 1
            nlines += 1
print(f"\nB. lines touched by cubes and live at the root ({nlines}): state including the cube")
for k, v in states.most_common(14):
    print(f"   {100*v/nlines:5.1f}%  {k}")

# C. sub-patterns
pairs = [(a, b) for L in LINES for a, b in it.combinations(L, 2)]
related = collections.defaultdict(set)
for a, b in pairs:
    related[a].add(b)
    related[b].add(a)
litc = collections.Counter()
inst = collections.Counter()          # concrete literal tuples -> cubes
instroots = collections.defaultdict(set)
for ri, r in enumerate(roots):
    s = r['root']
    for cu in r['cubes']:
        L = sorted((x, v, dfree(s, x)) for x, v in cu.items())
        for l in L:
            litc[l] += 1
        for k in (2, 3):
            for comb in it.combinations(L, k):
                cells = [c[0] for c in comb]
                # every cell shares a line with another one, and not all in
                # one column (vertical patterns are dominated by gravity)
                if not all(any(b in related[a] for b in cells if b != a) for a in cells):
                    continue
                if len({x % 16 for x in cells}) == 1:
                    continue
                inst[comb] += 1
                instroots[comb].add(ri)
pat = collections.Counter()
expd = collections.Counter()
patroots = collections.defaultdict(set)
for comb, c in inst.items():
    canon = min(tuple(sorted((sym_cell(g, x), v, d) for x, v, d in comb)) for g in range(8))
    e = N
    for l in comb:
        e *= litc[l] / N
    pat[canon] += c
    expd[canon] += e
    patroots[canon] |= instroots[comb]

def show(p):
    return ', '.join(f"{name(x)}={'R' if v == 'R' else 'G' if v == 'G' else 'leer'}(d{d})" for x, v, d in p)

print("\nC. sub-patterns in most roots (cubes = count; lift = count / expected for independent literals)")
for k in (2, 3):
    for title, key in (("most roots", lambda p: (len(patroots[p]), pat[p])), ("highest lift, in >= 15 roots", lambda p: pat[p] / expd[p] if len(patroots[p]) >= 15 else 0)):
        cand = sorted((p for p in pat if len(p) == k), key=key, reverse=True)[:10]
        print(f"   size {k}, {title}:")
        for p in cand:
            print(f"     roots {len(patroots[p]):3}  cubes {pat[p]:6}  lift {pat[p] / expd[p]:6.1f}   {show(p)}")
