"""Values of all column types of the static zugzwang game, and a check:
the sum of the column values must give the same outcome as the exactly
solved static game on the data set.

Usage: python3 column_values.py POSITIONS...
"""
import sys, itertools as it, collections
from cgt import column, add, ZERO, x_wins_first, name

# all column types: h stones, threats of X and O on free cells above the playable one
print("Column values (h = stones in the column; X/O = threat heights 1..4; - = none)")
seen = collections.defaultdict(list)
for h in range(4):
    free = list(range(h, 4))
    above = free[1:]  # quiet: no threat on the playable cell
    for kx in range(len(above) + 1):
        for tx in it.combinations(above, kx):
            for ko in range(len(above) + 1):
                for to in it.combinations(above, ko):
                    if set(tx) & set(to) and False:
                        pass
                    v = column(h, frozenset(tx), frozenset(to))
                    seen[name(v)].append((h, tx, to))
for v, cases in sorted(seen.items(), key=lambda kv: -len(kv[1])):
    ex = '; '.join(f"h={h} X{''.join(str(z+1) for z in tx) or '-'} O{''.join(str(z+1) for z in to) or '-'}" for h, tx, to in cases[:6])
    print(f"  {v:28} {len(cases):3} types   e.g. {ex}")

if len(sys.argv) > 1:
    sys.argv = [sys.argv[0]] + sys.argv[1:]
    import io, contextlib
    with contextlib.redirect_stdout(io.StringIO()):
        import parity_law
        from static_game import static_x_wins
    rows = parity_law.rows
    agree = n = 0
    for b, r in rows:
        if 64 - b.count('.') < 40:
            continue
        tx = parity_law.threats(b, 'R')
        to = parity_law.threats(b, 'G')
        g = ZERO
        for c in range(16):
            h = sum(1 for z in range(4) if b[c + 16 * z] != '.')
            g = add(g, column(h, frozenset(z for z in range(4) if c + 16 * z in tx), frozenset(z for z in range(4) if c + 16 * z in to)))
        n += 1
        agree += x_wins_first(g) == static_x_wins(b)
    print(f"\nsum of column values vs. exact static game: {agree} of {n} agree")
