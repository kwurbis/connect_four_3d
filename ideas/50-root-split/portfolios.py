import collections,glob,math,itertools
D='/tmp/claude-0/s/873600092178/scratchpad/'
gm=lambda xs: math.exp(sum(map(math.log,xs))/len(xs))
order={l.split()[0]:l.split()[1] for l in open(D+'rf/rootorder.txt')}
pos=list(order)
R=collections.defaultdict(dict)
for f in sorted(glob.glob(D+'rf/res*.txt')):
    if f.endswith('res13.txt'): continue
    for l in open(f):
        r=l.split()
        if len(r)<6: continue
        lab=r[2] if r[3]=='x' else r[2]+'/'+r[3]
        if r[4].startswith('Some'): R[(lab,r[1])][r[0]]=float(r[5])
S=collections.defaultdict(dict)
for l in open(D+'split/res.txt'):
    r=l.split(); S[r[0]][r[1]]=float(r[5]) if r[4]=='Some(true)' else float('inf')
base={p:sum(R[('lds2-dds3',s)][p] for s in '012')/3 for p in pos}
def mv(i): return {p:S[p][order[p][i]] for p in pos}
def run(lab,s='0'): return R[(lab,s)]
def score(members):
    v={p:min(m[p] for m in members) for p in pos}
    v={p:(x if x<float('inf') else 2*run('lds2-dds3')[p]) for p,x in v.items()}
    return gm([v[p]/base[p] for p in pos]), sum(v.values())/sum(base.values())
labs=sorted({k[0] for k in R if k[1]=='0' and all(p in R[k] for p in pos)})
print('single settings, seed 0 (geo/total vs mean LDS run):')
single={l:score([run(l)]) for l in labs}
for l in sorted(labs,key=lambda l:single[l][0]): print(f'  {l:14} {single[l][0]:.2f} {single[l][1]:.2f}')
good=[l for l in labs if single[l][0]<=0.80 and l!='lds2-dds3']
print('good partners (seed 0, geo<=0.80):',good)
s0=run('lds2-dds3')
for k in (1,2):
    res=[(score([s0]+[run(l) for l in c]),c) for c in itertools.combinations(good,k)]
    g=[r[0][0] for r in res]; t=[r[0][1] for r in res]
    best=min(res)
    print(f'dds3 s0 + {k} other seed-0 settings ({k+1} cores): mean geo {sum(g)/len(g):.2f} total {sum(t)/len(t):.2f}; best {best[0][0]:.2f}/{best[0][1]:.2f} {best[1]}')
    res=[(score([s0,mv(1)]+[run(l) for l in c]),c) for c in itertools.combinations(good,k)]
    g=[r[0][0] for r in res]; t=[r[0][1] for r in res]; best=min(res)
    print(f'dds3 s0 + move 2 + {k} other ({k+2} cores): mean geo {sum(g)/len(g):.2f} total {sum(t)/len(t):.2f}; best {best[0][0]:.2f}/{best[0][1]:.2f} {best[1]}')
print('reference: s0+move2 %.2f/%.2f, s0+moves2,3 %.2f/%.2f, s0+moves2-4 %.2f/%.2f'%(score([s0,mv(1)])+score([s0,mv(1),mv(2)])+score([s0,mv(1),mv(2),mv(3)])))
print()
big=sorted(pos,key=lambda p:-base[p])[:8]
print('8 largest positions:', ' '.join(p[8:] for p in big))
def score8(members):
    v={p:min(m[p] for m in members) for p in big}
    v={p:(x if x<float('inf') else 2*run('lds2-dds3')[p]) for p,x in v.items()}
    return gm([v[p]/base[p] for p in big]), sum(v.values())/sum(base[p] for p in big)
seeds=lambda ss:[run('lds2-dds3',s) for s in ss]
rows=[('1 run s0',[s0]),('race seeds 0,1',seeds('01')),('race seeds 0-2',seeds('012')),('race seeds 0-3',seeds('0123')),
 ('s0 + move 2',[s0,mv(1)]),('s0 + moves 2,3',[s0,mv(1),mv(2)]),('split moves 1-4',[mv(i) for i in range(4)]),('s0 + moves 2-4',[s0,mv(1),mv(2),mv(3)])]
for n,m in rows: print(f'  {n:18} {len(m)} cores  geo {score8(m)[0]:.2f} total {score8(m)[1]:.2f}')
for k in (1,2):
    res=[score8([s0]+[run(l) for l in c]) for c in itertools.combinations(good,k)]
    print(f'  s0 + {k} other settings (mean over choices) {k+1} cores  geo {sum(r[0] for r in res)/len(res):.2f} total {sum(r[1] for r in res)/len(res):.2f}')
    res=[score8([s0,mv(1)]+[run(l) for l in c]) for c in itertools.combinations(good,k)]
    print(f'  s0 + move 2 + {k} other (mean over choices) {k+2} cores  geo {sum(r[0] for r in res)/len(res):.2f} total {sum(r[1] for r in res)/len(res):.2f}')
