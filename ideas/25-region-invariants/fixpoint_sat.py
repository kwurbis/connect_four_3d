"""Exact winning region of Red (= X, first player) among the continuations of
a root position, computed symbolically by SAT as a list of excluded cubes.

Notation: cells x = col + 16 z (col = cx + 4 cy, z = 0..3); a position s has
Red to move when both colours have the same number of stones.

  E_r  = positions with Red to move that agree with the root s_r on its
         occupied cells (closed under moves: stones never disappear)
  Q+   = no Yellow line, no Red line, board not full
  P    = E_r ∩ Q+ ∩ ¬[c_1] ∩ ... ∩ ¬[c_k]    ([c] = positions containing cube c)
  bad(s, P)  :<=> no Red move m wins at once or keeps every Yellow reply in P

Loop: a SAT call finds s* ∈ P with bad(s*, P); s* is generalized to a cube
c ⊆ s* such that every s ∈ P ∩ [c] is bad (second SAT call, shrunk by the
UNSAT core), and P := P ∩ ¬[c]. W ∩ E_r ⊆ P always holds (W = positions
from which Red wins: they always have a good move into W ⊆ P), so when no
bad position is left, P = W ∩ E_r, and Red wins the root iff s_r ∈ P.

Usage: python3 fixpoint_sat.py ROOTS_FILE [max roots] [time limit per root, s]
ROOTS_FILE lines: <64 chars .RG> <expected: 1 Red wins / 0 not> [...]
"""
import sys, os, json, time, itertools as it
from pysat.solvers import Solver
from pysat.card import CardEnc, EncType


def cell(x, y, z):
    return x + 4 * y + 16 * z


LINES = []
_seen = set()
for x, y, z in it.product(range(4), repeat=3):
    for d in it.product([-1, 0, 1], repeat=3):
        if d == (0, 0, 0):
            continue
        pts = [(x + t * d[0], y + t * d[1], z + t * d[2]) for t in range(4)]
        if all(0 <= v < 4 for p in pts for v in p):
            fs = frozenset(cell(*p) for p in pts)
            if fs not in _seen:
                _seen.add(fs)
                LINES.append(tuple(sorted(fs)))
assert len(LINES) == 76
THRU = [[L for L in LINES if i in L] for i in range(64)]

T, F_ = "T", "F"  # constant literals


class Enc:
    """Clause builder with constant folding; literals are ints or T/F."""

    def __init__(self, top=0):
        self.top = top
        self.cl = []

    def new(self):
        self.top += 1
        return self.top

    @staticmethod
    def neg(l):
        return F_ if l == T else T if l == F_ else -l

    def add(self, c):
        out = []
        for l in c:
            if l == T:
                return
            if l == F_:
                continue
            out.append(l)
        self.cl.append(out)  # may be empty: unsatisfiable

    def and_(self, lits):
        """literal equivalent to the conjunction"""
        lits = [l for l in lits if l != T]
        if any(l == F_ for l in lits):
            return F_
        if not lits:
            return T
        if len(lits) == 1:
            return lits[0]
        v = self.new()
        for l in lits:
            self.add([-v, l])
        self.add([v] + [self.neg(l) for l in lits])
        return v

    def or_(self, lits):
        return self.neg(self.and_([self.neg(l) for l in lits]))


class Root:
    def __init__(self, s, wild=(), counts=True):
        self.s = s
        self.Fc = [i for i in range(64) if s[i] == '.']  # free cells
        self.fset = set(self.Fc)
        # wild cells: occupied stones of the root whose colour is left open
        self.wild = sorted(wild)
        self.wset = set(self.wild)
        self.counts = counts
        e = self.e = Enc()
        self.o = {x: e.new() for x in self.Fc}
        self.r = {x: e.new() for x in self.Fc + self.wild}
        self.cols = sorted({x % 16 for x in self.Fc})
        self.colcells = {c: [x for x in self.Fc if x % 16 == c] for c in self.cols}

    # --- literals of the position s --------------------------------------
    def R(self, x):  # Red stone on x
        if x in self.wset:
            return self.r[x]
        if x not in self.fset:
            return T if self.s[x] == 'R' else F_
        return self._R[x]

    def Y(self, x):
        if x in self.wset:
            return -self.r[x]
        if x not in self.fset:
            return T if self.s[x] == 'G' else F_
        return self._Y[x]

    def occ(self, x):
        if x not in self.fset:
            return T
        return self.o[x]

    def build_base(self):
        e = self.e
        self._R = {x: e.and_([self.o[x], self.r[x]]) for x in self.Fc}
        self._Y = {x: e.and_([self.o[x], -self.r[x]]) for x in self.Fc}
        for x in self.Fc:
            e.add([self.o[x], -self.r[x]])  # empty cells have no colour bit
            if x >= 16:
                e.add([-self.o[x], self.occ(x - 16)])  # gravity
        # Red to move: as many Red as Yellow stones among the free cells
        # (dropped with wild cells: Pre and W do not depend on the stone count)
        if self.counts:
            lits = [self._R[x] for x in self.Fc] + [-self._Y[x] for x in self.Fc]
            card = CardEnc.equals(lits=lits, bound=len(self.Fc), top_id=e.top, encoding=EncType.seqcounter)
            e.top = max(e.top, card.nv)
            for c in card.clauses:
                e.add(c)
        # landing cell of each column
        self.land = {}
        for x in self.Fc:
            below = T if x < 16 else self.occ(x - 16)
            self.land[x] = e.and_([-self.o[x], below])
        # threats (both directions defined)
        self.TR, self.TY = {}, {}
        for x in self.Fc:
            for col, Tm in (('R', self.TR), ('G', self.TY)):
                f = self.R if col == 'R' else self.Y
                terms = [e.and_([f(y) for y in L if y != x]) for L in THRU[x]]
                Tm[x] = e.or_(terms)
        # Q+: no line of either colour, not full
        for L in LINES:
            e.add([e.neg(self.Y(y)) for y in L])
            e.add([e.neg(self.R(y)) for y in L])
        tops = [c + 48 for c in self.cols]
        e.add([-self.o[t] for t in tops])
        # moves
        self.legal = {c: -self.o[c + 48] for c in self.cols}
        self.win = {c: e.or_([e.and_([self.land[x], self.TR[x]]) for x in self.colcells[c]]) for c in self.cols}
        self.copies = {}
        for c in self.cols:
            for d in self.cols:
                self.copies[(c, d)] = self.build_copy(c, d)
        self.base_clauses = list(e.cl)

    def build_copy(self, c, d):
        """position after Red's move in column c and Yellow's in d"""
        e = self.e
        if d != c:
            ylan = {x: self.land[x] for x in self.colcells[d]}
            legal2 = -self.o[d + 48]
        else:
            ylan = {x: (self.land[x - 16] if x - 16 in self.fset else F_) for x in self.colcells[c]}
            legal2 = e.or_([self.land[x] for x in self.colcells[c] if x < 48])
        rlan = {x: self.land[x] for x in self.colcells[c]}
        yline = e.or_([e.and_([ylan[x], self.TY[x]]) for x in ylan])
        conds = []
        for col in self.cols:
            top = col + 48
            if col != c and col != d:
                conds.append(self.o[top])
            elif col == c and c != d:
                conds.append(self.land[top])
            elif col == d and c != d:
                conds.append(self.land[top])
            else:
                conds.append(self.land[top - 16] if top - 16 in self.fset else F_)
        full = e.and_(conds)
        # cell states after both moves (only columns c, d change)
        post = {}
        for x in self.Fc:
            rl = rlan.get(x, F_)
            yl = ylan.get(x, F_)
            if rl == F_ and yl == F_:
                post[x] = (self._R[x], self._Y[x], -self.o[x])
            else:
                red = e.or_([self._R[x], rl])
                yel = e.or_([self._Y[x], yl])
                emp = e.and_([-self.o[x], e.neg(rl), e.neg(yl)])
                post[x] = (red, yel, emp)
        return dict(legal2=legal2, yline=yline, full=full, post=post)

    # --- cubes --------------------------------------------------------------
    def cube_lits_s(self, cube):
        return [self.R(x) if v == 'R' else self.Y(x) if v == 'G' else -self.o[x] for x, v in cube.items()]

    def cube_lits_post(self, cp, cube):
        out = []
        for x, v in cube.items():
            if x in self.wset:
                out.append(self.R(x) if v == 'R' else self.Y(x))
            else:
                out.append(cp['post'][x][0] if v == 'R' else cp['post'][x][1] if v == 'G' else cp['post'][x][2])
        return out


def run_root(s, time_limit=600, solver_name='cadical195', wild=(), counts=True):
    rt = Root(s, wild, counts)
    rt.build_base()
    e = rt.e
    # ---- bad solver: s ∈ P and every legal Red move fails
    bad = Solver(name=solver_name, bootstrap_with=rt.base_clauses)
    tails = {}
    badc = []
    for c in rt.cols:
        badc.append([-rt.win[c]] if isinstance(rt.win[c], int) else ([] if rt.win[c] == T else None))
        bs = []
        for d in rt.cols:
            cp = rt.copies[(c, d)]
            b = e.new()
            bs.append(b)
            badc.append([-b, cp['legal2']])
            t = e.new()
            tails[(c, d)] = t
            badc.append([-b, cp['yline'], cp['full'], t])
        badc.append([-rt.legal[c]] + bs)
    for cl in badc:
        if cl is None:
            continue
        e.cl = []
        e.add(cl)
        for c2 in e.cl:
            bad.add_clause(c2)
    # ---- good solver: s ∈ P and some Red move is good
    good = Solver(name=solver_name, bootstrap_with=rt.base_clauses)
    acts = {}
    gl = []
    gcls = []
    for c in rt.cols:
        g, a = e.new(), e.new()
        acts[c] = a
        gl.append(g)
        gcls.append([-g, rt.legal[c]])
        gcls.append([-g, rt.win[c], a])
        for d in rt.cols:
            cp = rt.copies[(c, d)]
            gcls.append([-a, e.neg(cp['legal2']), e.neg(cp['yline'])])
            gcls.append([-a, e.neg(cp['legal2']), e.neg(cp['full'])])
    gcls.append(gl)
    for cl in gcls:
        e.cl = []
        e.add(cl)
        for c2 in e.cl:
            good.add_clause(c2)

    root_cube = {x: rt.s[x] for x in rt.Fc}  # all free: the root's cube is empty
    cubes = []
    t0 = time.time()
    sizes = []
    while True:
        if time.time() - t0 > time_limit:
            return dict(result=None, cubes=len(cubes), sizes=sizes, time=time.time() - t0, free=len(rt.Fc), cube_list=cubes)
        if not bad.solve(assumptions=[-t for t in tails.values()]):
            # closed: P = W ∩ E_r; the root (free cells all empty) is in P unless a cube contains it
            inroot = any(all(v == '.' for x, v in cu.items() if x in rt.fset) for cu in cubes)
            return dict(result=not inroot, cubes=len(cubes), sizes=sizes, time=time.time() - t0, free=len(rt.Fc), cube_list=cubes)
        m = set(l for l in bad.get_model() if l > 0)
        cube = {}
        for x in rt.Fc:
            cube[x] = ('R' if rt.r[x] in m else 'G') if rt.o[x] in m else '.'
        for x in rt.wild:
            cube[x] = 'R' if rt.r[x] in m else 'G'
        # generalize: every s ∈ P ∩ [cube] must be bad (good solver UNSAT)
        def lits(cu):
            out = []
            for x, v in cu.items():
                if x in rt.wset:
                    out.append(rt.r[x] if v == 'R' else -rt.r[x])
                else:
                    out += [rt.o[x], rt.r[x]] if v == 'R' else [rt.o[x], -rt.r[x]] if v == 'G' else [-rt.o[x]]
            return out
        assert not good.solve(assumptions=lits(cube)), "bad position has a good move"
        core = set(good.get_core() or [])
        cube = {x: v for x, v in cube.items() if any(l in core for l in lits({x: v}))}
        for x in sorted(cube, key=lambda x: -x):
            if x not in cube:
                continue
            trial = {y: v for y, v in cube.items() if y != x}
            if not good.solve(assumptions=lits(trial)):
                core = set(good.get_core() or [])
                cube = {y: v for y, v in trial.items() if any(l in core for l in lits({y: v}))}
        cubes.append(cube)
        sizes.append(len(cube))
        # the root itself (some colouring of the wild cells): all free cells empty
        if all(v == '.' for x, v in cube.items() if x in rt.fset):
            return dict(result=False, cubes=len(cubes), sizes=sizes, time=time.time() - t0, free=len(rt.Fc), cube_list=cubes)
        # add ¬[cube] to P (on s, and in every copy)
        k = len(cubes)
        newcl_bad, newcl_good = [], []
        sl = rt.cube_lits_s(cube)
        newcl_bad.append([e.neg(l) for l in sl])
        newcl_good.append([e.neg(l) for l in sl])
        for (c, d), cp in rt.copies.items():
            pl = rt.cube_lits_post(cp, cube)
            # bad: tail_cd -> in_cube ∨ tail'
            inc = e.new()
            t2 = e.new()
            for l in pl:
                newcl_bad.append([-inc, l])
            newcl_bad.append([-tails[(c, d)], inc, t2])
            tails[(c, d)] = t2
            # good: a_c -> (¬legal2 ∨ ¬cube(post))
            newcl_good.append([-acts[c], e.neg(cp['legal2'])] + [e.neg(l) for l in pl])
        for cl in newcl_bad:
            e.cl = []
            e.add(cl)
            for c2 in e.cl:
                bad.add_clause(c2)
        for cl in newcl_good:
            e.cl = []
            e.add(cl)
            for c2 in e.cl:
                good.add_clause(c2)


def generalize(s, time_limit=20):
    """Which root stones carry the win? A set G of root stones is irrelevant
    if Red wins the root for every colouring of G. Step 1 tests each stone
    alone; step 2 adds the singly irrelevant ones greedily (top stones
    first). A run over the time limit counts as relevant.
    Returns (relevant stones, singly irrelevant count, base run)."""
    stones = [x for x in range(64) if s[x] != '.']
    base = run_root(s, time_limit, counts=False)
    if base['result'] is not True:
        return None, 0, base
    single = [x for x in stones if run_root(s, time_limit, wild=[x], counts=False)['result'] is True]
    print(f"  base {base['cubes']} cubes {base['time']:.1f}s; singly irrelevant {len(single)} of {len(stones)}", flush=True)
    wild = []
    for x in sorted(single, key=lambda x: (-(x // 16), x)):
        r = run_root(s, time_limit, wild=wild + [x], counts=False)
        if r['result'] is True:
            wild.append(x)
        print(f"  wild {len(wild):2} (+{x:2}: {r['result']}, {r['cubes']} cubes, {r['time']:.1f}s)", flush=True)
    return [x for x in stones if x not in wild], len(single), base


def show(s, keep):
    rows = []
    for y in range(3, -1, -1):
        row = []
        for z in range(4):
            row.append(''.join((s[x + 4 * y + 16 * z] if (x + 4 * y + 16 * z) in keep else ('·' if s[x + 4 * y + 16 * z] == '.' else '?')) for x in range(4)))
        rows.append('   '.join(row))
    return '\n'.join(rows)


if __name__ == '__main__' and len(sys.argv) > 1 and sys.argv[1] == 'generalize':
    path = sys.argv[2]
    maxn = int(sys.argv[3]) if len(sys.argv) > 3 else 5
    rows = [l.split() for l in open(path) if l.strip() and l.split()[1] == '1'][:maxn]
    for s, *_ in rows:
        t0 = time.time()
        keep, single, base = generalize(s)
        st = s.count('R') + s.count('G')
        if keep is None:
            print(f"\n{st} stones: not proven ({base['result']})")
            continue
        print(f"\n{st} stones: relevant {len(keep)} of {st}; singly irrelevant {single} (cubes {base['cubes']}), {time.time() - t0:.0f}s")
        print("levels z=1..4 left to right; rows y=4..1; R/G relevant stone, ? irrelevant stone, · empty")
        print(show(s, set(keep)), flush=True)
    sys.exit(0)

if __name__ == '__main__':
    path = sys.argv[1]
    maxn = int(sys.argv[2]) if len(sys.argv) > 2 else 10
    tl = float(sys.argv[3]) if len(sys.argv) > 3 else 600
    rows = [l.split() for l in open(path) if l.strip()][:maxn]
    # DUMP=file: one JSON line per root with its cubes
    dump = open(os.environ['DUMP'], 'a') if os.environ.get('DUMP') else None
    ok = 0
    for s, exp, *_ in rows:
        r = run_root(s, tl)
        st = s.count('R') + s.count('G')
        sz = r['sizes']
        agree = r['result'] is not None and int(r['result']) == int(exp)
        ok += agree
        if dump is not None:
            dump.write(json.dumps(dict(root=s, result=r['result'], cubes=[{str(x): v for x, v in cu.items()} for cu in r['cube_list']])) + '\n')
            dump.flush()
        print(f"{st} stones, {r['free']} free: Red wins {r['result']} (solver: {exp}) cubes {r['cubes']} "
              f"size mean {sum(sz)/max(1,len(sz)):.1f} min {min(sz) if sz else '-'} max {max(sz) if sz else '-'} "
              f"{r['time']:.1f}s", flush=True)
    print(f"agree with the solver: {ok} of {len(rows)}")
