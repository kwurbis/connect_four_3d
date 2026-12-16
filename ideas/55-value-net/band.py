"""CNN vs logistic regression inside one stone band, held out by proof run."""
import numpy as np, sys, glob, time
sys.path.insert(0, sys.argv[1])
from train import load, planes, auc, logreg, Net
S = sys.argv[1]; lo, hi = int(sys.argv[2]), int(sys.argv[3])
chan = int(sys.argv[4]); eps = int(sys.argv[5])
files = sorted(glob.glob(S + '/d_*.txt'))
x, o, m, y, gid = load(files)
rng = np.random.default_rng(0)
runs = rng.permutation(len(files)); held = set(runs[:max(1, len(files)//5)].tolist())
sel = (m >= lo) & (m < hi)
x, o, m, y, gid = x[sel], o[sel], m[sel], y[sel], gid[sel]
te = np.isin(gid, list(held)); tr = ~te
g = planes(x, o, m)
cells = np.column_stack([g[:, 0].reshape(len(y), -1), g[:, 1].reshape(len(y), -1), m, m % 2])
print(f'stones {lo}-{hi-1}: train {tr.sum()}, test {te.sum()}, attacker wins test {y[te].mean():.1%}')
t0 = time.time(); print(f'  logistic regression: AUC {logreg(cells, y, tr, te):.4f}  ({time.time()-t0:.0f}s)', flush=True)
tri, tei = np.where(tr)[0], np.where(te)[0]
net = Net(c=chan); bs, lr, best = 128, 0.03, 0
for ep in range(eps):
    t0 = time.time(); perm = rng.permutation(len(tri))
    for i in range(0, len(tri) - bs, bs):
        j = tri[perm[i:i + bs]]
        z = net.forward(g[j]); p = 1 / (1 + np.exp(-z))
        net.backward(g[j], (p - y[j]) / len(j), lr)
    sc = np.concatenate([net.forward(g[tei[i:i + 1024]]) for i in range(0, len(tei), 1024)])
    a = auc(sc, y[te]); best = max(best, a)
    print(f'  CNN c={chan} epoch {ep}: AUC {a:.4f}  ({time.time()-t0:.0f}s)', flush=True)
print(f'  CNN best {best:.4f}')
