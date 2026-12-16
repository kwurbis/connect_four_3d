import collections,math,statistics
S='/tmp/claude-1000/-home-simon-dev-connect-four-3d/524aa560-c19b-4d38-a9f9-a9216bade15f/scratchpad/'
gm=lambda xs: math.exp(sum(map(math.log,xs))/len(xs))
R=collections.defaultdict(dict)
for l in open('ideas/52-cost-distribution/ddepth-sweep.txt'):
    r=l.split()
    if len(r)>=6 and r[3].startswith('Some'): R[r[2]][r[0]]=float(r[4])
# seeds and the distance member from idea 51
I=collections.defaultdict(dict)
for l in open('ideas/51-win-distance/results.txt'):
    r=l.split()
    if len(r)>=6 and r[3].startswith('Some'): I[(r[2],r[1])][r[0]]=float(r[4])
pos=sorted(R['dd3'])
base={p:sum(I[('d0',s)][p] for s in '012')/3 for p in pos}
s0=I[('d0','0')]
assert all(abs(s0[p]-R['dd3'][p])<1 for p in pos), 'dd3 must equal the dist-order-0 seed-0 run'
def sc(ms):
    v={p:min(m[p] for m in ms) for p in pos}
    return gm([v[p]/base[p] for p in pos]), sum(v.values())/sum(base[p] for p in pos)
def cor(a,b):
    x=[math.log(a[p]/s0[p]) for p in pos]; y=[math.log(b[p]/s0[p]) for p in pos]
    mx,my=statistics.mean(x),statistics.mean(y)
    d=math.sqrt(sum((u-mx)**2 for u in x)*sum((v-my)**2 for v in y))
    return sum((u-mx)*(v-my) for u,v in zip(x,y))/d if d else float('nan')
print('portfolios (nodes to the first proof, vs the mean seed-0..2 run)')
rows=[('1 core: ddepth 3 (= seed 0)',[s0]),
 ('2 cores: + seed 1',[s0,I[('d0','1')]]),
 ('2 cores: + dist-order 4',[s0,I[('d4','0')]]),
 ('2 cores: + ddepth 5',[s0,R['dd5']]),
 ('2 cores: + ddepth 4',[s0,R['dd4']]),
 ('3 cores: + seeds 1,2',[s0,I[('d0','1')],I[('d0','2')]]),
 ('3 cores: + ddepth 4,5',[s0,R['dd4'],R['dd5']]),
 ('3 cores: + ddepth 5 + dist 4',[s0,R['dd5'],I[('d4','0')]]),
 ('4 cores: + ddepth 4,5 + dist 4',[s0,R['dd4'],R['dd5'],I[('d4','0')]]),
 ('5 cores: all ddepth 2-6',[R['dd'+str(d)] for d in range(2,7)])]
for n,m in rows: print(f'  {n:34} geo {sc(m)[0]:.3f} total {sc(m)[1]:.3f}')
print('\ncorrelation with the first member (log nodes vs seed 0):')
for n,m in [('seed 1',I[('d0','1')]),('seed 2',I[('d0','2')]),('dist-order 4',I[('d4','0')]),('ddepth 4',R['dd4']),('ddepth 5',R['dd5']),('ddepth 2',R['dd2'])]:
    print(f'  {n:14} {cor(m,s0 if n!="seed 1" else s0):+.2f}' if False else f'  {n:14} {cor(m,I[("d0","1")]):+.2f} vs seed 1')
