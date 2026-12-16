import math,collections,statistics
gm=lambda xs: math.exp(sum(map(math.log,xs))/len(xs))
R=collections.defaultdict(dict)
for f in ['results.txt']:
    for l in open('ideas/51-win-distance/'+f):
        r=l.split()
        if len(r)>=6 and r[3].startswith('Some'): R[(r[2],r[1])][r[0]]=float(r[4])
ref=collections.defaultdict(dict)
for l in open('ideas/45-limited-discrepancy/results.txt'):
    r=l.split()
    if len(r)>=6 and r[2]=='lds2-dds3' and r[4].startswith('Some'): ref[r[1]][r[0]]=float(r[5])
pos=sorted(R[('d0','0')])
for s in '012':
    bad=[p for p in pos if abs(R[('d0',s)][p]-ref[s][p])>1]
    print(f'seed {s}: local runs reproduce the container reference on {24-len(bad)}/24 positions', bad[:2])
base={p:sum(R[('d0',s)][p] for s in '012')/3 for p in pos}
big=sorted(pos,key=lambda p:-base[p])[:8]
def sc(ms,P=pos):
    v={p:min(m[p] for m in ms) for p in P}
    return gm([v[p]/base[p] for p in P]), sum(v.values())/sum(base[p] for p in P)
g=lambda k:R[k]
rows=[('1 core: seed 0',[g(('d0','0'))]),
 ('1 core: dist 4, seed 0',[g(('d4','0'))]),
 ('2 cores: seeds 0,1',[g(('d0','0')),g(('d0','1'))]),
 ('2 cores: seed 0 + dist 4',[g(('d0','0')),g(('d4','0'))]),
 ('3 cores: seeds 0,1,2',[g(('d0',s)) for s in '012']),
 ('3 cores: seeds 0,1 + dist 4',[g(('d0','0')),g(('d0','1')),g(('d4','0'))]),
 ('3 cores: seed 0 + dist 4 s0,s1',[g(('d0','0')),g(('d4','0')),g(('d4','1'))]),
 ('4 cores: seeds 0-2 + dist 4',[g(('d0',s)) for s in '012']+[g(('d4','0'))]),
 ('4 cores: seeds 0,1 + dist 4 s0,s1',[g(('d0','0')),g(('d0','1')),g(('d4','0')),g(('d4','1'))])]
print(f"\n{'portfolio':36} {'all 24 geo':>10} {'total':>7} | {'8 big geo':>9} {'total':>7}")
for n,m in rows:
    a=sc(m); b=sc(m,big); print(f'{n:36} {a[0]:10.3f} {a[1]:7.3f} | {b[0]:9.3f} {b[1]:7.3f}')
print('\ncorrelation of log(nodes / seed-0 nodes), 24 positions:')
def cor(a,b):
    x=[math.log(a[p]/R[('d0','0')][p]) for p in pos]; y=[math.log(b[p]/R[('d0','0')][p]) for p in pos]
    mx,my=statistics.mean(x),statistics.mean(y)
    return sum((u-mx)*(v-my) for u,v in zip(x,y))/math.sqrt(sum((u-mx)**2 for u in x)*sum((v-my)**2 for v in y))
print(f"  dist 4 (seed 0) vs seed 1        {cor(g(('d4','0')),g(('d0','1'))):+.2f}")
print(f"  dist 4 (seed 0) vs seed 2        {cor(g(('d4','0')),g(('d0','2'))):+.2f}")
print(f"  seed 1 vs seed 2                 {cor(g(('d0','1')),g(('d0','2'))):+.2f}")
print(f"  dist 4 seed 0 vs dist 4 seed 1   {cor(g(('d4','0')),g(('d4','1'))):+.2f}")
print(f"  dist 8 vs dist 4 (both seed 0)   {cor(g(('d8','0')),g(('d4','0'))):+.2f}")
print(f"  dist 16 vs dist 4 (both seed 0)  {cor(g(('d16','0')),g(('d4','0'))):+.2f}")
print('\nsingle-run quality (geo/total vs mean seed 0-2 run):')
for k in [('d0','0'),('d0','1'),('d0','2'),('d4','0'),('d4','1'),('d4','2'),('d2','0'),('d8','0'),('d16','0')]:
    if k in R and len(R[k])==24: print(f'  {k[0]} seed {k[1]}: %.3f %.3f'%sc([R[k]]))
