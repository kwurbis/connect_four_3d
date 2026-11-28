"""Abstract token model of the static zugzwang game.

A position becomes: N neutral cells (any player may take one; only the
parity of N matters) and per column a chain of gates from the lowest threat
upwards. A gate is (owner, kind, k):
  owner: 'X' or 'O' (a cell threatened by both closes the column: chain ends)
  kind:  'open'  - the owner sacrifices, the opponent blocks, the owner is
                   to move again; k neutral cells above become free
         'win'   - an own threat directly above: opening wins at once
         'cross' - an opponent threat directly above: owner sacrifices,
                   opponent blocks, owner must block the cell above; the
                   opponent is to move; k cells above become free
Only the lowest gate of a column can be opened.
X to move; the player to move without a neutral cell and without an own
gate to open loses (an empty board part above opponent threats only; a full
board means X does not win).
Compared with the exact static game (static_game.py).
"""
import sys, io, contextlib, collections
from functools import lru_cache
with contextlib.redirect_stdout(io.StringIO()):
    import parity_law
    from static_game import static_x_wins


def model(b):
    """N neutral cells and, per column, the chain of gates. A gate is
    (owner, effect, k): effect 'win' (opening wins at once), 'same' (owner
    is to move again after the forced replies) or 'other' (the opponent is
    to move); k neutral cells become free."""
    tx, to = parity_law.threats(b, 'R'), parity_law.threats(b, 'G')
    T = {'X': tx, 'O': to}
    N = 0
    chains = []
    for c in range(16):
        h = sum(1 for z in range(4) if b[c + 16 * z] != '.')
        th = [z for z in range(h, 4) if c + 16 * z in tx or c + 16 * z in to]
        if not th:
            N += 4 - h
            continue
        n0 = max(0, th[0] - 1 - h)
        chain = []
        z0 = th[0]  # current lowest threat; the gate cell is z0 - 1
        while z0 is not None:
            owners = [P for P in 'XO' if c + 16 * z0 in T[P]]
            gate = None
            for P in owners:
                # simulate: P plays z0 - 1, then forced replies
                Q = 'O' if P == 'X' else 'X'
                mover, z = Q, z0
                result = None
                while z < 4:
                    cell = c + 16 * z
                    if cell in T[mover]:
                        result = 'win' if mover == P else 'lose'
                        break
                    other = 'O' if mover == 'X' else 'X'
                    if cell in T[other]:
                        mover, z = other, z + 1  # mover blocks
                        continue
                    break
                if result == 'lose':
                    continue
                if result == 'win':
                    gate = (P, 'win', 0, None)
                    break
                # stopped at empty cell z (not a threat), mover to move
                nxt = next((t for t in th if t > z), None)
                k = (4 - z) if nxt is None else max(0, nxt - 1 - z)
                gate = (P, 'same' if mover == P else 'other', k, nxt)
                break
            if gate is None:
                break  # nobody can open: the column is dead above
            chain.append(gate[:3])
            if gate[1] == 'win':
                break
            z0 = gate[3]
        chains.append((n0, tuple(chain)))
    return N, tuple(sorted(chains))


@lru_cache(None)
def solve(npar, n, chains, p):
    """X wins? npar = parity of neutral cells, n = whether any remain (n>0)"""
    me = 'X' if p == 0 else 'O'
    # open own gates
    for i, ch in enumerate(chains):
        if not ch or ch[0][0] != me:
            continue
        o, kind, k = ch[0]
        rest = chains[:i] + ((ch[1:],) if len(ch) > 1 else ()) + chains[i + 1:]
        rest = tuple(sorted(rest))
        if kind == 'win':
            return p == 0
        if kind == 'open':
            nn = n + k
            r = solve(nn % 2, min(nn, 2), rest, p)
        else:  # cross: opponent to move
            nn = n + k
            r = solve(nn % 2, min(nn, 2), rest, 1 - p)
        if r == (p == 0):
            return r
    if n > 0:
        nn = n - 1
        # n only tracked as 0 / 1 / "2 = several": parity decides beyond that
        if n == 2:
            r = solve(1 - npar, 2 if True else 1, chains, 1 - p) if False else None
        r = solve((npar + 1) % 2, nn if n < 2 else 2, chains, 1 - p)
        return r
    return p != 0


def x_wins(b):
    N, chains = model(b)
    return solve(N % 2, N, chains, 0) if N < 2 else exact(N, chains)


@lru_cache(None)
def exact(N, cols, p=0):
    """N: neutral cells in threat-free columns; cols: (n, chain) per column
    with n neutral cells below its lowest gate. X wins?"""
    me = 'X' if p == 0 else 'O'
    for i, (n, ch) in enumerate(cols):
        if n == 0 and ch and ch[0][0] == me:
            o, kind, k = ch[0]
            if kind == 'win':
                return p == 0
            rest = tuple(sorted(cols[:i] + ((k, ch[1:]),) + cols[i + 1:]))
            r = exact(N, rest, p if kind == 'same' else 1 - p)
            if r == (p == 0):
                return r
    if N > 0:
        if exact(N - 1, cols, 1 - p) == (p == 0):
            return p == 0
    for i, (n, ch) in enumerate(cols):
        if n > 0:
            rest = tuple(sorted(cols[:i] + ((n - 1, ch),) + cols[i + 1:]))
            if exact(N, rest, 1 - p) == (p == 0):
                return p == 0
    return p != 0


if __name__ == '__main__':
    agree = n = 0
    bad = []
    for b, r in parity_law.rows:
        if 64 - b.count('.') < 40:
            continue
        N, chains = model(b)
        m = exact(N, chains)
        s = static_x_wins(b)
        n += 1
        if m == s:
            agree += 1
        else:
            bad.append((b, N, chains, s))
    print(f"token model vs. exact static game: {agree} of {n} agree ({100*agree/n:.1f}%)")
    for b, N, chains, s in bad[:5]:
        print("  static", s, "N", N, chains)
