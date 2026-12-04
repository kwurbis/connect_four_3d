"""Random token games (token_model.exact) against the zugzwang law.
Case A: at most one gate per column, no win gates: the theorem.
Case B: nested gates (two per column): where the lowest-gate formula ends."""
import random, sys, io, contextlib
with contextlib.redirect_stdout(io.StringIO()):
    import parity_law
from token_model import exact


def law(N, cols, p=0):
    a = b = 0
    tot = N + sum(n for n, ch in cols)
    for n, ch in cols:
        if ch:
            o, kind, k = ch[0]
            if (kind == 'same' and k % 2) or (kind == 'other' and k % 2 == 0):
                if o == 'X':
                    a += 1
                else:
                    b += 1
    return a + tot % 2 > b


def rand_cols(rng, depth):
    cols = []
    for _ in range(rng.randint(0, 6)):
        ch = []
        for _ in range(rng.randint(1, depth)):
            ch.append((rng.choice('XO'), rng.choice(['same', 'other']), rng.randint(0, 3)))
        cols.append((rng.randint(0, 3), tuple(ch)))
    return tuple(sorted(cols))


rng = random.Random(1)
for depth, label in ((1, "A: one gate per column"), (2, "B: up to two gates per column")):
    ok = n = 0
    ex = None
    for _ in range(20000):
        N = rng.randint(0, 5)
        cols = rand_cols(rng, depth)
        m = exact(N, cols)
        l = law(N, cols)
        n += 1
        ok += m == l
        if m != l and ex is None:
            ex = (N, cols, m)
    print(f"{label}: law = exact in {ok} of {n} random games")
    if ex:
        print("   counterexample: N =", ex[0], "columns", ex[1], "exact X wins:", ex[2])
