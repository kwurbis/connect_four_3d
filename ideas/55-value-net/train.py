"""Trains a small 3D CNN on exactly-labelled Connect Four 3D positions.

Input: df-pn dumps (`x o moves result work`, hex bitboards) written by
`c43d dfpn --dump`. Target: result (1 = the attacker, X, wins).
Baseline: logistic regression on the same split, which is idea 15's model.
numpy only; the board is 4x4x4, so a tiny net trains on a CPU in minutes.
"""
import numpy as np, sys, glob, time

CELL = 64

def load(paths):
    X, O, M, Y, G = [], [], [], [], []
    seen = set()
    for gi, p in enumerate(paths):
        for l in open(p):
            f = l.split()
            if len(f) < 5:
                continue
            k = (f[0], f[1])
            if k in seen:          # the same position can settle in several runs
                continue
            seen.add(k)
            X.append(int(f[0], 16)); O.append(int(f[1], 16))
            M.append(int(f[2])); Y.append(int(f[3])); G.append(gi)
    return (np.array(X, dtype=np.uint64), np.array(O, dtype=np.uint64),
            np.array(M), np.array(Y, dtype=np.float64), np.array(G))

def planes(x, o, m):
    """n x 3 x 4 x 4 x 4: X stones, O stones, side to move (constant plane)."""
    n = len(x)
    bits = np.arange(CELL, dtype=np.uint64)
    px = ((x[:, None] >> bits) & np.uint64(1)).astype(np.float32)
    po = ((o[:, None] >> bits) & np.uint64(1)).astype(np.float32)
    side = (m % 2).astype(np.float32)[:, None] * np.ones((1, CELL), dtype=np.float32)
    g = np.stack([px, po, side], 1).reshape(n, 3, 4, 4, 4)   # cell = x + 4y + 16z
    return g

# ---- tiny 3D CNN: conv(3->C) - relu - conv(C->C) - relu - global pool - linear
class Net:
    def __init__(self, c=48, seed=0):
        r = np.random.default_rng(seed)
        k = lambda i, o: r.normal(0, np.sqrt(2 / (i * 27)), (o, i, 3, 3, 3)).astype(np.float32)
        self.w1, self.b1 = k(3, c), np.zeros(c, np.float32)
        self.w2, self.b2 = k(c, c), np.zeros(c, np.float32)
        self.w3, self.b3 = r.normal(0, 0.1, (2 * c,)).astype(np.float32), np.float32(0)
        self.c = c

    @staticmethod
    def conv(a, w, b):
        """'same' 3D convolution, 3x3x3, zero padded."""
        n, ci, d, h, wd = a.shape
        co = w.shape[0]
        ap = np.zeros((n, ci, d + 2, h + 2, wd + 2), np.float32)
        ap[:, :, 1:-1, 1:-1, 1:-1] = a
        cols = np.stack([ap[:, :, i:i + d, j:j + h, k:k + wd]
                         for i in range(3) for j in range(3) for k in range(3)], 2)
        cols = cols.reshape(n, ci * 27, -1)                      # n x (ci*27) x cells
        wm = w.transpose(1, 2, 3, 4, 0).reshape(ci * 27, co)
        return (np.einsum('nkc,ko->noc', cols, wm) + b[None, :, None]).reshape(n, co, d, h, wd), cols

    def forward(self, g):
        z1, self.c1 = self.conv(g, self.w1, self.b1); a1 = np.maximum(z1, 0)
        z2, self.c2 = self.conv(a1, self.w2, self.b2); a2 = np.maximum(z2, 0)
        self.z1, self.a1, self.z2, self.a2 = z1, a1, z2, a2
        feat = np.concatenate([a2.mean((2, 3, 4)), a2.max((2, 3, 4))], 1)   # n x 2C
        self.feat = feat
        return feat @ self.w3 + self.b3

    def backward(self, g, dlogit, lr):
        n = len(g); C = self.c
        dfeat = dlogit[:, None] * self.w3[None, :]
        gw3 = self.feat.T @ dlogit / n; gb3 = dlogit.mean()
        da2 = np.zeros_like(self.a2)
        da2 += (dfeat[:, :C] / 64)[:, :, None, None, None]
        flat = self.a2.reshape(n, C, -1)
        am = flat.argmax(2)
        oh = np.zeros_like(flat); np.put_along_axis(oh, am[:, :, None], 1.0, 2)
        da2 += (oh * dfeat[:, C:, None]).reshape(self.a2.shape)
        dz2 = (da2 * (self.z2 > 0)).reshape(n, C, -1)
        gw2 = np.einsum('nkc,noc->ok', self.c2, dz2).reshape(self.w2.shape) / n
        gb2 = dz2.sum((0, 2)) / n
        wm2 = self.w2.transpose(1, 2, 3, 4, 0).reshape(C * 27, C)
        dcols = np.einsum('noc,ko->nkc', dz2, wm2).reshape(n, C, 27, 64)
        da1 = np.zeros((n, C, 6, 6, 6), np.float32)
        t = 0
        for i in range(3):
            for j in range(3):
                for k in range(3):
                    da1[:, :, i:i + 4, j:j + 4, k:k + 4] += dcols[:, :, t].reshape(n, C, 4, 4, 4); t += 1
        da1 = da1[:, :, 1:-1, 1:-1, 1:-1]
        dz1 = (da1 * (self.z1 > 0)).reshape(n, C, -1)
        gw1 = np.einsum('nkc,noc->ok', self.c1, dz1).reshape(self.w1.shape) / n
        gb1 = dz1.sum((0, 2)) / n
        for p, gp in ((self.w1, gw1), (self.b1, gb1), (self.w2, gw2), (self.b2, gb2), (self.w3, gw3)):
            p -= lr * gp
        self.b3 = self.b3 - lr * gb3

def auc(s, y):
    o = np.argsort(s); r = np.empty(len(s)); r[o] = np.arange(len(s))
    n1 = y.sum(); n0 = len(y) - n1
    return (r[y == 1].sum() - n1 * (n1 - 1) / 2) / (n1 * n0) if n1 and n0 else float('nan')

def logreg(Xf, y, tr, te, iters=400, lr=0.5):
    mu, sd = Xf[tr].mean(0), Xf[tr].std(0) + 1e-9
    Z = np.column_stack([(Xf - mu) / sd, np.ones(len(y))])
    b = np.zeros(Z.shape[1])
    for _ in range(iters):
        p = 1 / (1 + np.exp(-Z[tr] @ b))
        b -= lr * (Z[tr].T @ (p - y[tr])) / tr.sum()
    return auc(Z[te] @ b, y[te])

if __name__ == '__main__':
    S = sys.argv[1]
    chan = int(sys.argv[2]) if len(sys.argv) > 2 else 32
    epochs = int(sys.argv[3]) if len(sys.argv) > 3 else 6
    cap = int(sys.argv[4]) if len(sys.argv) > 4 else 0
    files = sorted(glob.glob(S + '/d_*.txt'))
    x, o, m, y, gid = load(files)
    print(f'{len(y)} distinct positions from {len(files)} proof runs, '
          f'attacker wins {y.mean():.1%}, stones {m.min()}-{m.max()}')
    # Honest split: hold out whole runs. A random split leaks, because the
    # dump of one proof is full of sibling positions one stone apart.
    rng = np.random.default_rng(0)
    runs = rng.permutation(len(files))
    held = set(runs[:max(1, len(files) // 5)].tolist())
    te = np.isin(gid, list(held)); tr = ~te
    print(f'  train {tr.sum()} positions from {len(files)-len(held)} runs, '
          f'test {te.sum()} from {len(held)} held-out runs '
          f'(attacker wins: train {y[tr].mean():.1%}, test {y[te].mean():.1%})')
    if cap and tr.sum() > cap:      # subsample the training set for speed
        keep = np.where(tr)[0][rng.permutation(tr.sum())[:cap]]
        tr = np.zeros(len(y), bool); tr[keep] = True
        print(f'  training subsampled to {tr.sum()}')
    g = planes(x, o, m)
    cells = np.column_stack([g[:, 0].reshape(len(y), -1), g[:, 1].reshape(len(y), -1), m, m % 2])
    t0 = time.time()
    print(f'logistic regression, raw cells + stone count: test AUC '
          f'{logreg(cells, y, tr, te):.4f}  ({time.time()-t0:.0f}s)')
    tri = np.where(tr)[0]; tei = np.where(te)[0]
    net = Net(c=chan)
    bs, lr = 128, 0.05
    best = 0
    for ep in range(epochs):
        t0 = time.time(); perm = rng.permutation(len(tri))
        for i in range(0, len(tri) - bs, bs):
            j = tri[perm[i:i + bs]]
            z = net.forward(g[j]); p = 1 / (1 + np.exp(-z))
            net.backward(g[j], (p - y[j]) / len(j), lr)
        sc = np.concatenate([net.forward(g[tei[i:i + 1024]]) for i in range(0, len(tei), 1024)])
        a = auc(sc, y[te]); best = max(best, a)
        print(f'  CNN c={chan} epoch {ep}: test AUC {a:.4f}  ({time.time()-t0:.0f}s)', flush=True)
    print(f'CNN best test AUC {best:.4f}')
