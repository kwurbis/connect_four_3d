"""Closed-form candidates for the token model (token_model.py).

L2: 1. win gates (own threats stacked): X wins if X has one reachable no
       later than O's (X needs n_X + 1 moves, O n_O + 1; X moves first:
       X wins iff n_X <= n_O); O wins if only O has one.
    2. else flip gates (owner to move again with k odd, or opponent to move
       with k even) decide with the parity of all neutral cells N:
       X wins iff (N odd and a >= b) or (N even and a > b).
Variants count flip gates of the lowest gate per column only (V1) or of
every gate in the chain (V2).
"""
import sys, io, contextlib, collections
with contextlib.redirect_stdout(io.StringIO()):
    import parity_law
from token_model import model, exact


def l2(N, cols, allgates):
    win_x = [n for n, ch in cols if ch and ch[0][0] == 'X' and ch[0][1] == 'win']
    win_o = [n for n, ch in cols if ch and ch[0][0] == 'O' and ch[0][1] == 'win']
    if win_x and (not win_o or min(win_x) <= min(win_o)):
        return True
    if win_o:
        return False
    total = N + sum(n for n, ch in cols) + (sum(g[2] for n, ch in cols for g in ch) if allgates else 0)
    a = b = 0
    for n, ch in cols:
        for g in (ch if allgates else ch[:1]):
            o, kind, k = g
            flip = (kind == 'same' and k % 2 == 1) or (kind == 'other' and k % 2 == 0)
            if flip:
                if o == 'X':
                    a += 1
                else:
                    b += 1
    return (total % 2 == 1 and a >= b) or (total % 2 == 0 and a > b)


if __name__ == '__main__':
    res = collections.Counter()
    nested = collections.Counter()
    for b_, r in parity_law.rows:
        if 64 - b_.count('.') < 40:
            continue
        N, cols = model(b_)
        m = exact(N, cols)
        deep = any(len(ch) > 1 for n, ch in cols)
        for v in (False, True):
            ok = l2(N, cols, v) == m
            res[(v, ok)] += 1
            nested[(v, deep, ok)] += 1
    for v in (False, True):
        t = res[(v, True)] + res[(v, False)]
        print(f"L2 {'V2 (all gates)' if v else 'V1 (lowest gates)'}: {res[(v, True)]} of {t} agree with the token model ({100*res[(v, True)]/t:.1f}%)")
        for deep in (False, True):
            tt = nested[(v, deep, True)] + nested[(v, deep, False)]
            print(f"   {'with nested gates' if deep else 'one gate per column at most'}: {nested[(v, deep, True)]} of {tt}")
