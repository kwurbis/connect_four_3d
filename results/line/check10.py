"""Checks the claim "the 10-stone position 0fc3484b79 is an X win" from the
independent verification log (results/line/verify_log.txt: plain exact keys,
basic rules only, nothing seeded from the main log; runs named v_* in
/home/user/ckpt/jobs.txt).

The proof structure: X plays column a (legal: the column is empty), then O
has one reply per non-full column; every reply must be verified either
directly (X to move, X wins) or through one verified X move after it."""
import sys

LINE = "0fc3484b79"
X_MOVE = "a"


def heights(moves):
    h = {}
    for c in moves:
        h[c] = h.get(c, 0) + 1
    return h


verified = {}
for line in open("results/line/verify_log.txt"):
    f = line.split()
    if len(f) >= 3 and f[1] == "0":
        verified[f[0]] = f[2] == "true"

pos = LINE + X_MOVE
assert heights(LINE).get(X_MOVE, 0) < 4, "X's move must be legal"
h = heights(pos)
ok = True
for c in "0123456789abcdef":
    if h.get(c, 0) >= 4:
        continue  # column full: not a legal reply
    r = pos + c
    hr = heights(r)
    via = [r] if verified.get(r) else [r + m for m in "0123456789abcdef" if hr.get(m, 0) < 4 and verified.get(r + m)]
    print(f"O reply {c}: {'verified via ' + via[0] if via else 'NOT verified'}")
    ok &= bool(via)
print(f"\n{LINE} (10 stones, X to move): {'VERIFIED X win' if ok else 'not (yet) verified'}")
sys.exit(0 if ok else 1)
