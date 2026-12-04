"""Combinatorial game theory for the static zugzwang game.

Without new lines the static game (static_game.py) is a disjunctive sum of
column games. Left = X, Right = O. In a column with h stones and threat
heights TX, TO (0-based cells z of the column):
  * a player may place a stone on cell z = h;
  * on an own threat cell: immediate win (move to +BIG for Left, -BIG for
    Right);
  * directly below an opponent threat cell: excluded (the opponent wins on
    top: never better than having no move);
  * otherwise: move to the column with h + 1.
A player without a move loses (normal play). A full board means X to move
without moves, i.e. X does not win, as in the real game.
X (Left) moving first wins iff G is not <= 0 for the sum G.

Games are kept in canonical form (dominated options removed, reversible
options bypassed), stored as integer ids.
"""
import sys
from functools import lru_cache

sys.setrecursionlimit(100000)

GAMES = []          # id -> (left ids, right ids)
INDEX = {}          # (left, right) -> id


def _raw(L, R):
    key = (tuple(sorted(set(L))), tuple(sorted(set(R))))
    if key not in INDEX:
        INDEX[key] = len(GAMES)
        GAMES.append(key)
    return INDEX[key]


@lru_cache(None)
def le(g, h):
    """g <= h"""
    gl, _ = GAMES[g]
    _, hr = GAMES[h]
    return not any(le(h, x) for x in gl) and not any(le(x, g) for x in hr)


def eq(g, h):
    return le(g, h) and le(h, g)


@lru_cache(None)
def canon(g):
    L, R = GAMES[g]
    L = [canon(x) for x in L]
    R = [canon(x) for x in R]
    while True:
        # dominated options
        L2 = []
        for x in L:
            if not any(y != x and le(x, y) and not (eq(x, y) and L.index(y) > L.index(x)) for y in L):
                L2.append(x)
        R2 = []
        for x in R:
            if not any(y != x and le(y, x) and not (eq(x, y) and R.index(y) > R.index(x)) for y in R):
                R2.append(x)
        L, R = sorted(set(L2)), sorted(set(R2))
        G = _raw(L, R)
        # reversible options
        changed = False
        nL = []
        for x in L:
            rev = [y for y in GAMES[x][1] if le(y, G)]
            if rev:
                nL += list(GAMES[rev[0]][0])
                changed = True
            else:
                nL.append(x)
        nR = []
        for x in R:
            rev = [y for y in GAMES[x][0] if le(G, y)]
            if rev:
                nR += list(GAMES[rev[0]][1])
                changed = True
            else:
                nR.append(x)
        if not changed:
            return G
        L, R = sorted(set(canon(x) for x in nL)), sorted(set(canon(x) for x in nR))


def game(L, R):
    return canon(_raw(L, R))


ZERO = game([], [])


@lru_cache(None)
def add(g, h):
    gl, gr = GAMES[g]
    hl, hr = GAMES[h]
    L = [add(x, h) for x in gl] + [add(g, x) for x in hl]
    R = [add(x, h) for x in gr] + [add(g, x) for x in hr]
    return game(L, R)


@lru_cache(None)
def neg(g):
    gl, gr = GAMES[g]
    return game([neg(x) for x in gr], [neg(x) for x in gl])


@lru_cache(None)
def integer(n):
    if n == 0:
        return ZERO
    if n > 0:
        return game([integer(n - 1)], [])
    return game([], [integer(n + 1)])


BIG = integer(40)
MBIG = neg(BIG)


@lru_cache(None)
def column(h, tx, to):
    """value of a column with h stones and threat cells tx, to (frozensets of z)"""
    if h >= 4:
        return ZERO
    z = h
    L, R = [], []
    # Left = X
    if z in tx:
        L.append(BIG)
    elif (z + 1) not in to:
        L.append(column(h + 1, tx, to))
    if z in to:
        R.append(MBIG)
    elif (z + 1) not in tx:
        R.append(column(h + 1, tx, to))
    return game(L, R)


# ---- recognising simple values ----------------------------------------------
def simplest_between(lo, hi):
    """simplest dyadic number x with lo < x < hi (None: unbounded)"""
    import math
    from fractions import Fraction as Fr
    if lo is None and hi is None:
        return Fr(0)
    if lo is None:
        return Fr(0) if hi > 0 else Fr(math.ceil(hi) - 1)
    if hi is None:
        return Fr(0) if lo < 0 else Fr(math.floor(lo) + 1)
    if lo < 0 < hi:
        return Fr(0)
    if lo >= 0 and math.floor(lo) + 1 < hi:
        return Fr(math.floor(lo) + 1)
    if hi <= 0 and math.ceil(hi) - 1 > lo:
        return Fr(math.ceil(hi) - 1)
    d = 1
    while True:
        d *= 2
        k = math.floor(lo * d) + 1
        if Fr(k, d) < hi:
            return Fr(k, d)


@lru_cache(None)
def number(g):
    """the dyadic number equal to g, or None"""
    L, R = GAMES[g]
    ln = [number(x) for x in L]
    rn = [number(x) for x in R]
    if any(v is None for v in ln + rn):
        return None
    lo = max(ln) if ln else None
    hi = min(rn) if rn else None
    if lo is not None and hi is not None and lo >= hi:
        return None
    return simplest_between(lo, hi)


def name(g, depth=0):
    n = number(g)
    if n is not None:
        if n == 40:
            return "WIN"
        if n == -40:
            return "LOSS"
        return str(n)
    L, R = GAMES[g]
    # star: {0|0}
    if L == (ZERO,) and R == (ZERO,):
        return "*"
    if depth > 3:
        return "{...}"
    return "{" + ",".join(name(x, depth + 1) for x in L) + " | " + ",".join(name(x, depth + 1) for x in R) + "}"


def x_wins_first(g):
    """Left (X) moving first wins"""
    return not le(g, ZERO)
