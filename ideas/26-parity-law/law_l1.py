"""Law L1 for the static zugzwang game, tested against its exact solution.

Per column: lowest threat cell t (height z_t, 0-based), owner P (X, O, or
both = dual). Neutral cells: the empty cells below t - 16 (all empty cells
if the column has no threat). The cell t - 16 is a gate of P: deadly for
the opponent; P may open it (sacrifice: P plays it, the opponent must block
t, P is to move again), which frees k neutral cells above t (up to below
the next threat cell of the column, or the top).
N = neutral cells; a / b = gates of X / O with k odd.
L1: X (to move) wins iff (N odd and a >= b) or (N even and a > b).
"""
import sys, io, contextlib, collections
with contextlib.redirect_stdout(io.StringIO()):
    import parity_law
    from static_game import static_x_wins


def features(b):
    tx, to = parity_law.threats(b, 'R'), parity_law.threats(b, 'G')
    N = a = bb = 0
    kinds = collections.Counter()
    for c in range(16):
        h = sum(1 for z in range(4) if b[c + 16 * z] != '.')
        th = sorted(z for z in range(h, 4) if c + 16 * z in tx or c + 16 * z in to)
        if not th:
            N += 4 - h
            continue
        zt = th[0]
        N += max(0, zt - 1 - h)
        owner = ('X' if c + 16 * zt in tx else '') + ('O' if c + 16 * zt in to else '')
        nxt = th[1] if len(th) > 1 else None
        k = (3 - zt) if nxt is None else (nxt - zt - 2)
        if zt - 1 < h:
            kinds['threat cell playable'] += 1
        if owner == 'XO':
            kinds['dual gate'] += 1
            continue
        if k < 0:
            kinds['stacked threats'] += 1
        if k >= 0 and k % 2 == 1:
            if owner == 'X':
                a += 1
            else:
                bb += 1
    return N, a, bb, kinds


if __name__ == '__main__':
    rows = parity_law.rows
    agree = n = 0
    by = collections.Counter()
    for b, r in rows:
        if 64 - b.count('.') < 40:
            continue
        N, a, bb, kinds = features(b)
        pred = (N % 2 == 1 and a >= bb) or (N % 2 == 0 and a > bb)
        s = static_x_wins(b)
        n += 1
        agree += pred == s
        special = bool(kinds)
        by[(special, pred == s)] += 1
    print(f"L1 vs. exact static game: {agree} of {n} agree ({100*agree/n:.1f}%)")
    for sp in (False, True):
        t = by[(sp, True)] + by[(sp, False)]
        print(f"  {'with stacked/dual/playable special cases' if sp else 'without special cases':45} {by[(sp, True)]} of {t}")
