"""The zugzwang law plus a short lookahead: how many X wins come from a
few new threats? eval(b, mover, d): forced moves (wins, blocks) are played
out for free; with d plies left the mover tries every safe move; at d = 0
the law decides. Compared with the true results.

Usage: python3 lookahead.py POSITIONS... [--max-depth D] [--sample K]
"""
import sys, io, contextlib, collections, random
with contextlib.redirect_stdout(io.StringIO()):
    import parity_law
from token_model import model

THRU = [[L for L in parity_law.LINES if i in L] for i in range(64)]


def threats(b, col):
    return parity_law.threats(b, col)


def law(b, p):
    """mover p (0 = X, 1 = O) wins by the zugzwang law (quiet position)"""
    N, cols = model(b)
    me, op = ('X', 'O') if p == 0 else ('O', 'X')
    wm = [n for n, ch in cols if ch and ch[0][0] == me and ch[0][1] == 'win']
    wo = [n for n, ch in cols if ch and ch[0][0] == op and ch[0][1] == 'win']
    if wm and (not wo or min(wm) <= min(wo)):
        return True
    if wo:
        return False
    tot = N + sum(n for n, ch in cols)
    s = {'X': 0, 'O': 0}
    for n, ch in cols:
        if ch:
            o, kind, k = ch[0]
            if (kind == 'same' and k % 2) or (kind == 'other' and k % 2 == 0):
                s[o] += 1
    return s[me] + tot % 2 > s[op]


def playable(b):
    out = []
    for c in range(16):
        for z in range(4):
            if b[c + 16 * z] == '.':
                out.append(c + 16 * z)
                break
    return out


def ev(b, p, d):
    """mover p wins?"""
    me, op = ('R', 'G') if p == 0 else ('G', 'R')
    pl = playable(b)
    if not pl:
        return p == 1  # full board: X does not win
    tm, to = threats(b, me), threats(b, op)
    if any(x in tm for x in pl):
        return True
    forced = [x for x in pl if x in to]
    if len(forced) >= 2 or (forced and forced[0] + 16 in to):
        return False
    if forced:
        x = forced[0]
        b2 = b[:x] + me + b[x + 1:]
        return not ev(b2, 1 - p, d)
    if d == 0:
        return law(b, p)
    safe = [x for x in pl if x + 16 not in to]
    for x in safe:
        b2 = b[:x] + me + b[x + 1:]
        if not ev(b2, 1 - p, d - 1):
            return True
    return False


if __name__ == '__main__':
    args = [a for a in sys.argv[1:] if not a.startswith('--')]
    maxd = int(sys.argv[sys.argv.index('--max-depth') + 1]) if '--max-depth' in sys.argv else 2
    sample = int(sys.argv[sys.argv.index('--sample') + 1]) if '--sample' in sys.argv else 0
    rows = [(b, r) for b, r in parity_law.rows if 64 - b.count('.') >= 32]
    if sample:
        rows = random.Random(1).sample(rows, sample)
    print("depth (plies of free choice), by stones: correct 'X wins' / all 'X wins' said; share of true X wins explained")
    for d in range(0, maxd + 1):
        st = collections.defaultdict(lambda: [0, 0, 0])
        for b, r in rows:
            s = 64 - b.count('.')
            v = ev(b, 0, d)
            st[s][0] += v and r
            st[s][1] += v
            st[s][2] += r
        line = "  ".join(f"{s}: {st[s][0]}/{st[s][1]} ({100*st[s][0]/max(1,st[s][1]):.0f}% right), {100*st[s][0]/max(1,st[s][2]):.0f}% of wins" for s in sorted(st))
        print(f" d={d}: {line}", flush=True)
