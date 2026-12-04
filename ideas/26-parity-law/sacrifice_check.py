"""Does the static game change if nobody may play directly below an own
threat (no sacrifices)? Compares both variants on the data set."""
import sys, io, contextlib, collections
from functools import lru_cache
with contextlib.redirect_stdout(io.StringIO()):
    import parity_law
    from static_game import static_x_wins
rows = parity_law.rows


def static_nosac(b):
    tx, to = parity_law.threats(b, 'R'), parity_law.threats(b, 'G')
    h0 = tuple(sum(1 for z in range(4) if b[c + 16 * z] != '.') for c in range(16))
    T = (tx, to)
    allt = tx | to

    @lru_cache(None)
    def win(h, p):
        moves = [c for c in range(16) if h[c] < 4]
        if not moves:
            return False
        safe = [c for c in moves if not (h[c] < 3 and (c + 16 * h[c] + 16) in allt)]
        if not safe:
            return p != 0  # the mover must play below a threat: loses or gives it up
        for c in safe:
            h2 = h[:c] + (h[c] + 1,) + h[c + 1:]
            if win(h2, 1 - p) == (p == 0):
                return p == 0
        return p != 0
    return win(h0, 0)


cmp = collections.Counter()
for b, r in rows:
    if 64 - b.count('.') < 40:
        continue
    cmp[(static_x_wins(b), static_nosac(b), r)] += 1
print("static (with sacrifices), without sacrifices, true result -> count")
for k, v in sorted(cmp.items()):
    print("  ", k, v)
same = sum(v for k, v in cmp.items() if k[0] == k[1])
print(f"variants agree: {same} of {sum(cmp.values())}")
