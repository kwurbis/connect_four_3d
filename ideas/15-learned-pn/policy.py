"""Learned X policy: conditional logit over the candidate moves at each
X-to-move proof node (data from the `policy_data` example or
`c43d dfpn --proof-size --proof-out`). Prints top-1 accuracy and the
average rank of the proof move for the model and for single features, and
writes the weights (`policy_w.txt`)."""
import numpy as np, sys, itertools

def lines():
    out = set()
    for d in itertools.product((-1, 0, 1), repeat=3):
        if d == (0, 0, 0):
            continue
        for s in itertools.product(range(4), repeat=3):
            cells = [tuple(s[k] + i * d[k] for k in range(3)) for i in range(4)]
            if all(0 <= c[k] < 4 for c in cells for k in range(3)):
                out.add(frozenset(c[0] + 4 * c[1] + 16 * c[2] for c in cells))
    return [sorted(l) for l in out]
L = lines(); assert len(L) == 76
CL = [[l for l in L if c in l] for c in range(64)]
NAMES = ['z', 'odd_row', 'x1', 'x2', 'o1', 'o2', 'o3',
         'new_thr_good', 'new_thr_bad', 'new_thr_playable', 'gives_o_block_above', 'opp_cand_after', 'score']

def bits(v):
    return [i for i in range(64) if v >> i & 1]

def threats(own, occ):
    t = set()
    for l in L:
        s = [c for c in l if own >> c & 1]
        e = [c for c in l if not occ >> c & 1]
        if len(s) == 3 and len(e) == 1:
            t.add(e[0])
    return t

def playable(occ):
    return [c for c in range(16) for z in range(4) if not occ >> (c + 16 * z) & 1 and (z == 0 or occ >> (c + 16 * z - 16) & 1)][:0] or \
        [next(c + 16 * z for z in range(4) if not occ >> (c + 16 * z) & 1) for c in range(16) if any(not occ >> (c + 16 * z) & 1 for z in range(4))]

def feats(x, o, m, last):
    occ = x | o
    f = {}
    f['on_top_of_last'] = float(last != 255 and m == last + 16)
    f['same_col_last'] = float(last != 255 and m % 16 == last % 16)
    z = m // 16
    f['z'] = z; f['odd_row'] = float(z % 2 == 0)
    cnt = {k: 0 for k in ('x1', 'x2', 'o1', 'o2', 'o3')}
    score = 0
    for l in CL[m]:
        xs = sum(x >> c & 1 for c in l); os_ = sum(o >> c & 1 for c in l)
        if os_ == 0:
            if xs == 1: cnt['x1'] += 1
            if xs == 2: cnt['x2'] += 1
            score += [1, 10, 100, 1000][min(xs, 3)]
        if xs == 0:
            if 1 <= os_ <= 3: cnt['o%d' % os_] += 1
    f.update(cnt); f['score'] = np.log1p(score)
    x2 = x | 1 << m; occ2 = occ | 1 << m
    old = threats(x, occ); new = threats(x2, occ2) - old
    pl = set(playable(occ2))
    f['new_thr_good'] = sum(1 for t in new if (t // 16) % 2 == 0)
    f['new_thr_bad'] = sum(1 for t in new if (t // 16) % 2 == 1)
    f['new_thr_playable'] = sum(1 for t in new if t in pl)
    # X threat directly above m: O can now block it
    f['gives_o_block_above'] = float(m + 16 < 64 and (m + 16) in old)
    ot = threats(o, occ2)
    f['opp_cand_after'] = sum(1 for c in pl if (c + 16) not in ot)
    return [f[n] for n in NAMES]

def candidates(x, o):
    occ = x | o
    pl = playable(occ)
    ot = threats(o, occ)
    forced = [c for c in pl if c in ot]
    if forced:
        return forced
    return [c for c in pl if (c + 16) not in ot]

def load(files):
    groups = []
    for fn in files:
        for line in open(fn):
            xs, os_, c, l = line.split()
            x, o, c, l = int(xs, 16), int(os_, 16), int(c), int(l)
            cand = candidates(x, o)
            if c not in cand or len(cand) < 2:
                continue
            F = np.array([feats(x, o, m, l) for m in cand])
            groups.append((F, cand.index(c)))
    return groups

def fit(groups, iters=400, lr=0.5):
    allF = np.concatenate([g[0] for g in groups]); mu, sd = allF.mean(0), allF.std(0) + 1e-9
    w = np.zeros(allF.shape[1])
    for _ in range(iters):
        grad = np.zeros_like(w)
        for F, y in groups:
            Z = (F - mu) / sd; s = Z @ w; p = np.exp(s - s.max()); p /= p.sum()
            grad += Z[y] - p @ Z
        w += lr * grad / len(groups)
    return w / sd, mu

def evaluate(groups, score):
    top1, ranks = 0, []
    for F, y in groups:
        s = score(F)
        r = int((s > s[y]).sum())
        top1 += r == 0; ranks.append(r)
    return top1 / len(groups), np.mean(ranks)

if __name__ == '__main__':
    out, files = sys.argv[1], sys.argv[2:]
    g = load(files)
    rng = np.random.default_rng(0); idx = rng.permutation(len(g)); cut = len(g) * 4 // 5
    tr = [g[i] for i in idx[:cut]]; te = [g[i] for i in idx[cut:]]
    print(f"{len(g)} proof OR nodes ({len(tr)} train, {len(te)} test), avg candidates {np.mean([len(F) for F, _ in g]):.1f}")
    for i, n in enumerate(NAMES):
        a, r = evaluate(te, lambda F, i=i: F[:, i] + 1e-6 * np.arange(len(F))[::-1])
        print(f"  feature {n:20s} top1 {a:.3f} mean rank {r:.2f}")
    w, mu = fit(tr)
    a, r = evaluate(te, lambda F: F @ w)
    print(f"  MODEL                        top1 {a:.3f} mean rank {r:.2f}")
    for n, v in zip(NAMES, w):
        print(f"    {n:20s} {v:+.3f}")
    open(out, 'w').write(' '.join(f'{v:.6f}' for v in w) + '\n')
