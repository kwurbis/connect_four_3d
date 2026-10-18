"""Fits P(X wins) per side to move by logistic regression on feature CSVs
written by the `pn_features` example; prints test AUC and writes the raw
weights (side 0 then side 1: bias, one per feature) for `c43d dfpn --heur`."""
import numpy as np, sys

def auc(s, y):
    o = np.argsort(s); r = np.empty(len(s)); r[o] = np.arange(len(s))
    n1 = y.sum(); n0 = len(y) - n1
    return (r[y == 1].sum() - n1 * (n1 - 1) / 2) / (n1 * n0)

out, files = sys.argv[1], sys.argv[2:]
d = np.concatenate([np.genfromtxt(f, delimiter=',', names=True) for f in files])
names = [n for n in d.dtype.names if n not in ('result', 'work', 'side')]
weights = []
for side in (0, 1):
    m = d['side'] == side
    X = np.column_stack([d[n][m] for n in names]); y = d['result'][m]
    mu, sd = X.mean(0), X.std(0) + 1e-9
    Xb = np.column_stack([(X - mu) / sd, np.ones(len(y))]); b = np.zeros(Xb.shape[1])
    tr = np.arange(len(y)) % 5 != 0; te = ~tr
    for _ in range(1500):
        p = 1 / (1 + np.exp(-Xb[tr] @ b)); b -= 0.5 * Xb[tr].T @ (p - y[tr]) / tr.sum()
    print(f"side {side}: n={len(y)} base {y.mean():.3f} test AUC {auc(Xb[te] @ b, y[te]):.3f}")
    raw = b[:-1] / sd
    weights += [b[-1] - (raw * mu).sum()] + list(raw)
open(out, 'w').write(' '.join(f'{w:.6f}' for w in weights) + '\n')
