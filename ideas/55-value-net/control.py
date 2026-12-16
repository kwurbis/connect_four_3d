"""Controls for the value model: how much of the AUC is just the stone count?"""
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
print(f'test set: {te.sum()} positions from held-out runs, attacker wins {y[te].mean():.1%}')
print(f'  stone count alone (as a score):        AUC {auc(m[te].astype(float), y[te]):.4f}')
print(f'  stone count, logistic:                AUC {logreg(np.column_stack([m, m % 2]), y, tr, te):.4f}')
print(f'  cells only, no stone count:           AUC {logreg(cells, y, tr, te):.4f}')
print(f'  cells + stone count:                  AUC {logreg(np.column_stack([cells, m, m % 2]), y, tr, te):.4f}')
print('\nwithin each stone-count bucket (the honest question: given the stones, who wins?)')
print(f"  {'stones':>8} {'test n':>7} {'win rate':>9} {'cells-only AUC':>15}")
for lo in range(12, 50, 6):
    sel = (m >= lo) & (m < lo + 6)
    t = sel & te; r = sel & tr
    if t.sum() < 200 or y[t].mean() in (0.0, 1.0):
        print(f'  {lo:>3}-{lo+5:<4} {t.sum():>7}  (too few or single-class)'); continue
    a = logreg(cells[sel], y[sel], r[sel], t[sel]) if r.sum() > 500 else float('nan')
    print(f'  {lo:>3}-{lo+5:<4} {t.sum():>7} {y[t].mean():>8.1%} {a:>15.4f}')
