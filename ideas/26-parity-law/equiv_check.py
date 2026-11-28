"""Independent check of the equivalence static game <-> token game on random
threat configurations (not only positions from play).

Abstract static state: heights h_c of k columns, threat cells TX, TO
(cells (c, z) with z >= h_c), quiet: no threat on a playable cell (c, h_c).
Static game (fresh implementation): the mover p picks a column with h_c < 4;
on an own threat cell p wins; if the cell above is an opponent threat cell,
the opponent wins next (the move loses); otherwise h_c += 1. A player whose
own threat cell is playable wins; one without a non-losing move loses.
Token game: token_model.exact on the abstraction tau (built here again).
"""
import random, sys
from functools import lru_cache
sys.setrecursionlimit(10000)


def static_win(h0, TX, TO):
    T = (TX, TO)

    @lru_cache(None)
    def win(h, p):  # mover p wins?
        q = 1 - p
        cols = [c for c in range(len(h)) if h[c] < 4]
        for c in cols:
            if (c, h[c]) in T[p]:
                return True
        good = False
        for c in cols:
            z = h[c]
            if (c, z) in T[q]:
                pass  # blocking is an ordinary move
            if z < 3 and (c, z + 1) in T[q]:
                continue  # q wins next: a losing move
            h2 = h[:c] + (h[c] + 1,) + h[c + 1:]
            if not win(h2, q):
                return True
        return False
    return win(tuple(h0), 0)


def tau(h0, TX, TO):
    T = {'X': TX, 'O': TO}
    cols = []
    for c, h in enumerate(h0):
        th = [z for z in range(h, 4) if (c, z) in TX or (c, z) in TO]
        if not th:
            cols.append((4 - h, ()))
            continue
        n0 = th[0] - 1 - h
        chain = []
        z0 = th[0]
        while z0 is not None:
            gate = None
            for P in [P for P in 'XO' if (c, z0) in T[P]]:
                Q = 'O' if P == 'X' else 'X'
                mover, z, res = Q, z0, None
                while z < 4:
                    if (c, z) in T[mover]:
                        res = 'win' if mover == P else 'lose'
                        break
                    other = 'O' if mover == 'X' else 'X'
                    if (c, z) in T[other]:
                        mover, z = other, z + 1
                        continue
                    break
                if res == 'lose':
                    continue
                if res == 'win':
                    gate = (P, 'win', 0, None)
                    break
                nxt = next((t for t in th if t > z), None)
                k = (4 - z) if nxt is None else max(0, nxt - 1 - z)
                gate = (P, 'same' if mover == P else 'other', k, nxt)
                break
            if gate is None:
                break
            chain.append(gate[:3])
            if gate[1] == 'win':
                break
            z0 = gate[3]
        cols.append((n0, tuple(chain)))
    return tuple(sorted(cols))


@lru_cache(None)
def token(cols, p=0):
    me = 'X' if p == 0 else 'O'
    for i, (n, ch) in enumerate(cols):
        if n == 0 and ch and ch[0][0] == me:
            o, kind, k = ch[0]
            if kind == 'win':
                return True
            rest = tuple(sorted(cols[:i] + ((k, ch[1:]),) + cols[i + 1:]))
            if kind == 'same' and token(rest, p):
                return True
            if kind == 'other' and not token(rest, 1 - p):
                return True
    for i, (n, ch) in enumerate(cols):
        if n > 0:
            rest = tuple(sorted(cols[:i] + ((n - 1, ch),) + cols[i + 1:]))
            if not token(rest, 1 - p):
                return True
    return False


rng = random.Random(7)
ok = n = 0
bad = None
for it_ in range(30000):
    k = rng.randint(1, 5)
    h0 = [rng.randint(0, 3) for _ in range(k)]
    TX, TO = set(), set()
    for c in range(k):
        for z in range(h0[c] + 1, 4):  # quiet: nothing on the playable cell
            r = rng.random()
            if r < 0.25:
                TX.add((c, z))
            elif r < 0.5:
                TO.add((c, z))
            elif r < 0.55:
                TX.add((c, z)); TO.add((c, z))
    s = static_win(h0, frozenset(TX), frozenset(TO))
    t = token(tau(h0, TX, TO))
    n += 1
    ok += s == t
    if s != t and bad is None:
        bad = (h0, sorted(TX), sorted(TO), s, t)
print(f"static game = token game on {ok} of {n} random configurations")
if bad:
    print("counterexample:", bad)
