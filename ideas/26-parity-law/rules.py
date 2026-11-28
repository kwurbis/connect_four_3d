"""Win rates by pairs of threat counts, and candidate rules (precision, coverage)."""
import sys, collections
from parity_law import signature, rows

for REL in (False, True):
    sig = [(signature(b, REL), r, 64 - b.count('.')) for b, r in rows]
    print('\n=== parity of ' + ('d' if REL else 'the height'))
    for name, f in (("(A, C) = (odd X, odd O)", lambda s: (min(s[0], 3), min(s[2], 3))), ("(B, D) = (even O, even X)", lambda s: (min(s[1], 3), min(s[3], 3)))):
        t = collections.defaultdict(lambda: [0, 0])
        for s, r, st in sig:
            k = f(s); t[k][0] += 1; t[k][1] += r
        print(f"  X-win share by {name}:")
        keys = sorted(t)
        a_vals = sorted({k[0] for k in keys}); c_vals = sorted({k[1] for k in keys})
        print("        " + "".join(f"   {c}:      " for c in c_vals))
        for a in a_vals:
            print(f"   {a}:  " + "".join(f"{100*t[(a,c)][1]/t[(a,c)][0]:5.1f}% ({t[(a,c)][0]:4})" if t[(a, c)][0] else "     -      " for c in c_vals))
    rules = {
        "A>=1 and B=0": lambda A, B, C, D: A >= 1 and B == 0,
        "A>=1 and C=0": lambda A, B, C, D: A >= 1 and C == 0,
        "A>C": lambda A, B, C, D: A > C,
        "A>=1 and B=0 and C=0": lambda A, B, C, D: A >= 1 and B == 0 and C == 0,
        "A+D > B+C": lambda A, B, C, D: A + D > B + C,
        "C=0 and A+D>=1": lambda A, B, C, D: C == 0 and A + D >= 1,
    }
    print("  rule                       precision  coverage of X wins   (all / 44-48 stones)")
    for nm, f in rules.items():
        out = []
        for lo in (0, 44):
            sel = [(f(*s), r) for s, r, st in sig if st >= lo]
            pw = [r for p, r in sel if p]
            out.append(f"{100*sum(pw)/max(1,len(pw)):5.1f}%  {100*sum(pw)/max(1,sum(r for _, r in sel)):5.1f}%")
        print(f"   {nm:26} {out[0]}     /  {out[1]}")
