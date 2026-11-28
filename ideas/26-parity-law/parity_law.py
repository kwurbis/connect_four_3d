"""Tests parity laws ("who controls zugzwang") on labelled quiet positions.

Position: 64 chars (cell = x + 4y + 16z; R = X = first player, G = O),
X to move, no playable threat for either side; label 1 = X wins.

Threat of a colour: empty cell that completes a line of three own stones.
Per column only the lowest threat of each colour counts. Heights 1..4.
  A = columns whose lowest X threat is odd (1, 3) with no O threat below it
  B = columns whose lowest O threat is even (2, 4) with no X threat below it
  C = columns whose lowest O threat is odd, no X threat below it
  D = columns whose lowest X threat is even, no O threat below it
H1: X wins  <=>  A >= 1 and B = 0.

Usage: python3 parity_law.py FILE...
"""
import sys, itertools as it, collections

LINES = []
_seen = set()
for x, y, z in it.product(range(4), repeat=3):
    for d in it.product([-1, 0, 1], repeat=3):
        if d == (0, 0, 0):
            continue
        pts = [(x + t * d[0], y + t * d[1], z + t * d[2]) for t in range(4)]
        if all(0 <= v < 4 for p in pts for v in p):
            fs = frozenset(p[0] + 4 * p[1] + 16 * p[2] for p in pts)
            if fs not in _seen:
                _seen.add(fs)
                LINES.append(tuple(sorted(fs)))
assert len(LINES) == 76


def threats(b, col):
    out = set()
    for L in LINES:
        own = [j for j in L if b[j] == col]
        emp = [j for j in L if b[j] == '.']
        if len(own) == 3 and len(emp) == 1:
            out.add(emp[0])
    return out


def signature(b, rel=False):
    """rel: parity of d (free cells below the threat) instead of the height;
    X's good parity is d even (= odd height when the column holds an even
    number of stones)."""
    tx, to = threats(b, 'R'), threats(b, 'G')
    A = B = C = D = 0
    for c in range(16):
        h = sum(1 for z in range(4) if b[c + 16 * z] != '.')
        hx = min((z + 1 for z in range(4) if c + 16 * z in tx), default=9)
        ho = min((z + 1 for z in range(4) if c + 16 * z in to), default=9)
        sh = h if rel else 0  # height parity shifted by the stones of the column
        if hx < ho:
            if (hx - sh) % 2 == 1:
                A += 1
            else:
                D += 1
        elif ho < hx:
            if (ho - sh) % 2 == 0:
                B += 1
            else:
                C += 1
    return A, B, C, D


rows = []
for f in [a for a in sys.argv[1:] if not a.startswith("--") and not a.isdigit()]:
    for l in open(f):
        p = l.split()
        if len(p) >= 2:
            rows.append((p[0], int(p[1])))
n = len(rows)
wins = sum(r for _, r in rows)
if n:  # analysis only when positions were given
    print(f"{n} positions, X wins {wins} ({100*wins/n:.1f}%)")

    for REL in (False, True):
        print('\n=== parity of ' + ('d (free cells below)' if REL else 'the height'))
        tab = collections.defaultdict(lambda: [0, 0])
        bystones = collections.defaultdict(lambda: [0, 0, 0, 0])  # tp, fp, fn, tn for H1
        for b, r in rows:
            A, B, C, D = signature(b, REL)
            key = (min(A, 2), min(B, 2), min(C, 2), min(D, 2))
            tab[key][0] += 1
            tab[key][1] += r
            pred = A >= 1 and B == 0
            st = 64 - b.count('.')
            bystones[st][(0 if pred else 2) + (0 if r else 1)] += 1

        print("\nX-win share by signature (A odd X, B even O, C odd O, D even X; counts capped at 2)")
        print("   A B C D      n   X wins")
        for key in sorted(tab, key=lambda k: -tab[k][0]):
            t, w = tab[key]
            if t >= 15:
                print(f"   {key[0]} {key[1]} {key[2]} {key[3]}  {t:5}   {100*w/t:5.1f}%")

        print("\nH1 (X wins <=> A >= 1 and B = 0), by stones")
        print("   stones   n    predicts win: X wins / not    predicts no win: X wins / not   accuracy")
        tot = [0, 0, 0, 0]
        for st in sorted(bystones):
            tp, fp, fn, tn = bystones[st]
            for i, v in enumerate((tp, fp, fn, tn)):
                tot[i] += v
            m = tp + fp + fn + tn
            print(f"   {st:5} {m:5}   {tp:6} / {fp:<6}                {fn:6} / {tn:<6}            {100*(tp+tn)/m:5.1f}%")
        tp, fp, fn, tn = tot
        print(f"   all   {n:5}   {tp:6} / {fp:<6}                {fn:6} / {tn:<6}            {100*(tp+tn)/n:5.1f}%")

