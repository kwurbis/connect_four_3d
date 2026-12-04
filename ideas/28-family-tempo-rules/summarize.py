#!/usr/bin/env python3
"""Summarize out/cov_<board>.txt (coverage.rs): per board and stone range,
the share of positions whose value the existing rules settle."""
import sys, glob, os, collections

NOT_X = {"claimeven", "pairing", "pairing+ae", "pairing2", "allis-def", "es-flat"}
X_WINS = {"oddthreat", "oddthreat2", "oddthreat2+xae", "two-odd", "allis-odd"}
O_WINS = {"claimeven-O", "pairing-O"}

def rows(path):
    for line in open(path):
        if line.startswith("pos "):
            _, k, x, o, v, rules, z = line.split()
            yield int(k), v, set() if rules == "-" else set(rules.split(",")), z

def pct(a, b):
    return f"{100 * a / b:5.1f} % ({a}/{b})" if b else "-"

def main():
    d = os.path.join(os.path.dirname(os.path.abspath(__file__)), "out")
    files = sys.argv[1:] or sorted(glob.glob(os.path.join(d, "cov_*.txt")))
    for f in files:
        data = list(rows(f))
        if not data:
            continue
        name = os.path.basename(f)[4:-4]
        wrong = collections.Counter()
        for k, v, r, z in data:
            for rule in r:
                if (rule in NOT_X and v == "X") or (rule in X_WINS and v != "X") or (rule in O_WINS and v != "O"):
                    wrong[rule] += 1
        print(f"## {name}: {len(data)} positions, wrong claims: {dict(wrong) or 'none'}")
        ks = sorted({k for k, *_ in data})
        lo, hi = ks[0], ks[-1]
        bands = [(a, min(a + 3, hi)) for a in range(lo, hi + 1, 4)]
        print("| stones | values X/D/O | X to move: 'X cannot win' settled | X to move: O wins settled | O to move: X wins settled | zlaw right (X to move) | baseline: always 'X does not win' |")
        print("|---|---|---|---|---|---|---|")
        for a, b in bands:
            sel = [t for t in data if a <= t[0] <= b]
            cnt = collections.Counter(v for _, v, _, _ in sel)
            xm = [t for t in sel if t[0] % 2 == 0]
            om = [t for t in sel if t[0] % 2 == 1]
            nx = [t for t in xm if t[1] != "X"]
            s1 = sum(1 for t in nx if t[2] & NOT_X)
            ow = [t for t in xm if t[1] == "O"]
            s2 = sum(1 for t in ow if t[2] & O_WINS)
            xw = [t for t in om if t[1] == "X"]
            s3 = sum(1 for t in xw if t[2] & X_WINS)
            zr = sum(1 for t in xm if t[3] != "-" and (t[3] == "X") == (t[1] == "X"))
            zn = sum(1 for t in xm if t[3] != "-")
            base = sum(1 for t in xm if t[3] != "-" and t[1] != "X")
            print(f"| {a}–{b} | {cnt['X']}/{cnt['D']}/{cnt['O']} | {pct(s1, len(nx))} | {pct(s2, len(ow))} | {pct(s3, len(xw))} | {pct(zr, zn)} | {pct(base, zn)} |")
        print()

main()
