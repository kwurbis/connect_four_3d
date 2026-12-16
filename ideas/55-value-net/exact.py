"""AUC at a FIXED stone count: parity and count are then constant, so this is
purely 'given these stones, does the attacker win?'"""
import numpy as np, sys, glob
sys.path.insert(0, sys.argv[1])
from train import load, planes, auc, logreg
S = sys.argv[1]
files = sorted(glob.glob(S + '/d_*.txt'))
x, o, m, y, gid = load(files)
rng = np.random.default_rng(0)
runs = rng.permutation(len(files)); held = set(runs[:max(1, len(files)//5)].tolist())
te = np.isin(gid, list(held)); tr = ~te
g = planes(x, o, m)
cells = np.column_stack([g[:, 0].reshape(len(y), -1), g[:, 1].reshape(len(y), -1)])
print(f"{'stones':>7} {'train':>7} {'test':>6} {'win rate':>9} {'AUC':>7}")
rows = []
for s in range(12, 56):
    sel = m == s
    t = sel & te; r = sel & tr
    if t.sum() < 300 or r.sum() < 1000 or y[t].mean() in (0.0, 1.0):
        continue
    a = logreg(cells[sel], y[sel], r[sel], t[sel])
    rows.append((s, r.sum(), t.sum(), y[t].mean(), a))
    print(f'{s:>7} {r.sum():>7} {t.sum():>6} {y[t].mean():>8.1%} {a:>7.4f}')
if rows:
    w = sum(x[2] for x in rows)
    print(f"\nweighted mean AUC at fixed stone count: {sum(x[2]*x[4] for x in rows)/w:.4f} over {w} test positions")
