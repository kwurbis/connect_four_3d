"""Idea 31, part H: learning loop (CEGAR) for X's answer table.

1. CP-SAT proposes a table (mixed H/V column types, as in part E), with
   the fewest open lines it can find in the time limit.
2. table_play plays it against a free O (X wins at once if it can, else
   blocks, else follows the table; free moves: every choice is tried).
3. If O wins, table_play prints the *core*: the table entries (cell O
   played, its partner or "none") that O's winning strategy uses. Every
   table that agrees on all of them loses in the same way, so this
   combination is forbidden, and the loop goes back to 1.

Ends when a table survives (no O win within DEPTH O moves) or when no
table is left (then no table of this kind holds against O).

Run: python3 cegar.py <first stone column hex> [DEPTH] [max iterations]
"""
import itertools, os, subprocess, sys, time
from ortools.sat.python import cp_model
from mixed_pairing import LINES, COL, S_SELF, SHIFT, KOF

BIN = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../target/release/examples/table_play")

class Model:
    def __init__(self, s):
        self.s = s
        m = self.m = cp_model.CpModel()
        cols = [c for c in range(16) if c != s]
        opt = self.opt = {}
        for c in cols:
            for o in COL:
                opt[c, o, "n"] = m.NewBoolVar("")
            for j in (1, 2, 3):
                for o in SHIFT[j][1]:
                    opt[c, o, j] = m.NewBoolVar("")
        sopt = self.sopt = {o: m.NewBoolVar("") for o in S_SELF}
        for j in (1, 2, 3):
            sopt[SHIFT[j][0]] = m.NewBoolVar("")
        m.AddExactlyOne(sopt.values())
        for c in cols:
            m.AddExactlyOne([v for (cc, o, t), v in opt.items() if cc == c])
        for j in (1, 2, 3):
            m.Add(sum(v for (c, o, t), v in opt.items() if t == j) == sopt[SHIFT[j][0]])
        K = {(c, k): sum(v for (cc, o, t), v in opt.items() if cc == c and t == "n" and KOF(o) == k) for c in cols for k in range(5)}
        P = self.P = {}
        for c, d in itertools.combinations(cols, 2):
            P[c, d] = m.NewBoolVar("")
            for k in range(5):
                m.Add(K[c, k] == K[d, k]).OnlyEnforceIf(P[c, d])
        for c in cols:
            m.Add(sum(P[min(c, d), max(c, d)] for d in cols if d != c) == sum(K[c, k] for k in range(1, 5)))
        closed = []
        for l in LINES:
            ev = [self.owner(i & 15, i >> 4, "X") for i in l]
            for a, b in itertools.combinations(l, 2):
                ca, za, cb, zb = a & 15, a >> 4, b & 15, b >> 4
                if za == zb and ca != s and cb != s:
                    e = m.NewBoolVar("")
                    m.AddImplication(e, P[min(ca, cb), max(ca, cb)])
                    m.Add(e <= self.owner(ca, za, "H"))
                    ev.append(e)
                for (u, zu), (w, zw) in (((ca, za), (cb, zb)), ((cb, zb), (ca, za))):
                    if u == s and w != s and zu == zw + 1:
                        e = m.NewBoolVar("")
                        m.Add(e <= self.owner(u, zu, "S"))
                        m.Add(e <= self.owner(w, zw, "S"))
                        ev.append(e)
            cl = m.NewBoolVar("")
            m.Add(cl <= sum(ev))
            closed.append(cl)
        m.Maximize(sum(closed))
        self.nogoods = 0

    def owner(self, c, z, ch):
        if c == self.s:
            return sum(v for o, v in self.sopt.items() if o[z] == ch)
        return sum(v for (cc, o, t), v in self.opt.items() if cc == c and o[z] == ch)

    def entry(self, a, p):
        """bool var: the table gives cell a the partner p (255: none)"""
        m, s = self.m, self.s
        c, z = a & 15, a >> 4
        b = m.NewBoolVar("")
        if p == 255:
            m.Add(b == self.owner(c, z, "L"))
        elif p == a + 16:
            m.Add(b == self.owner(c, z, "O"))
        elif p == a - 16:
            m.Add(b == self.owner(c, z, "X"))
        elif p >> 4 == z:
            d = p & 15
            h, q = self.owner(c, z, "H"), self.P[min(c, d), max(c, d)]
            m.Add(b <= h)
            m.Add(b <= q)
            m.Add(b >= h + q - 1)
        elif c == s:  # shifted pair (s, z) - (t, z-1)
            m.Add(b == self.owner(p & 15, z - 1, "S"))
        else:  # (t, z) - (s, z+1)
            m.Add(b == self.owner(c, z, "S"))
        return b

    def forbid(self, core):
        self.m.Add(sum(self.entry(a, p) for a, p in core) <= len(core) - 1)
        self.nogoods += 1

    def solve(self, secs):
        sv = cp_model.CpSolver()
        sv.parameters.max_time_in_seconds = secs
        sv.parameters.num_workers = 4
        st = sv.Solve(self.m)
        if st == cp_model.INFEASIBLE:
            return None, True
        if st not in (cp_model.OPTIMAL, cp_model.FEASIBLE):
            return None, False
        plan = {}
        for c in range(16):
            if c == self.s:
                plan[c] = next(o for o, v in self.sopt.items() if sv.Value(v))
            else:
                plan[c] = next(o for (cc, o, t), v in self.opt.items() if cc == c and sv.Value(v))
        pairs = [(c, d) for (c, d), v in self.P.items() if sv.Value(v)]
        return (76 - round(sv.ObjectiveValue()), plan, pairs), True

def main():
    s = int(sys.argv[1], 16)
    depth = sys.argv[2] if len(sys.argv) > 2 else "12"
    iters = int(sys.argv[3]) if len(sys.argv) > 3 else 100000
    M = Model(s)
    t0 = time.time()
    sizes = []
    for it in range(iters):
        r, done = M.solve(60)
        if r is None:
            print(f"[{it}] {'INFEASIBLE: no table of this kind holds against O' if done else 'solver gave no table in 60 s'} ({M.nogoods} nogoods, {time.time() - t0:.0f} s)")
            return
        openl, plan, pairs = r
        po = ",".join(plan[c] for c in range(16))
        pp = ",".join(f"{c:x}{d:x}" for c, d in pairs)
        out = subprocess.run([BIN, po, pp, f"{s:x}"], env=dict(os.environ, TACTICS="1", CORE="1", DEPTH=depth), capture_output=True, text=True).stdout
        if "O can win against the table: true" not in out:
            print(f"[{it}] SURVIVES {DEPTH_MSG(depth)}: open {openl} | {po} | {pp}\n{out}")
            sys.stdout.flush()
            return
        core = [tuple(map(int, e.split(":"))) for e in next(l for l in out.splitlines() if l.startswith("core:"))[5:].split()]
        sizes.append(len(core))
        M.forbid(core)
        win = next(l for l in out.splitlines() if l.startswith("O moves"))
        if it % 25 == 0 or it < 10:
            print(f"[{it}] open {openl}, {win}, core size {len(core)} (avg {sum(sizes) / len(sizes):.1f}), {time.time() - t0:.0f} s | {po} | {pp}")
            sys.stdout.flush()

DEPTH_MSG = lambda d: f"(no O win within {d} O moves)"

if __name__ == "__main__":
    main()
