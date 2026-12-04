"""The static zugzwang game: only the threats that exist now count (no new
lines). State = column heights; X to move first. A player who plays an own
threat cell wins; a move directly below an opponent threat cell loses (the
opponent wins on top); full board = draw (X does not win). Solved exactly by
memoized search; compared with the true result of the position.

Usage: python3 static_game.py FILE...
"""
import sys, collections
from functools import lru_cache
from parity_law import threats, rows


def static_x_wins(b):
    tx, to = threats(b, 'R'), threats(b, 'G')
    h0 = tuple(sum(1 for z in range(4) if b[c + 16 * z] != '.') for c in range(16))
    T = (tx, to)

    @lru_cache(None)
    def win(h, p):  # p = 0: X to move; returns True if X wins
        moves = [c for c in range(16) if h[c] < 4]
        if not moves:
            return False
        opp = 1 - p
        results = []
        for c in moves:
            x = c + 16 * h[c]
            if x in T[p]:
                return p == 0  # the mover completes a line
        for c in moves:
            x = c + 16 * h[c]
            if x + 16 in T[opp] and h[c] < 3:
                continue  # loses: the opponent wins on top
            h2 = h[:c] + (h[c] + 1,) + h[c + 1:]
            r = win(h2, opp)
            if r == (p == 0):
                return r
            results.append(r)
        if not results:
            return p != 0  # every move loses
        return p != 0
    return win(h0, 0)


if __name__ == '__main__':
    stats = collections.defaultdict(lambda: [0, 0, 0, 0])
    for b, r in rows:
        st = 64 - b.count('.')
        if st < 40:
            continue
        s = static_x_wins(b)
        stats[st][(0 if s else 2) + (0 if r else 1)] += 1
    print("static zugzwang game vs. true result")
    print("   stones    n   static says X wins: true X wins / not   static says no: true X wins / not   accuracy")
    for st in sorted(stats):
        tp, fp, fn, tn = stats[st]
        m = tp + fp + fn + tn
        print(f"   {st:5} {m:5}        {tp:5} / {fp:<5}                          {fn:5} / {tn:<5}            {100*(tp+tn)/m:5.1f}%")
