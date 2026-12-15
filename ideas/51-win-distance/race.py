import math,collections
gm=lambda xs: math.exp(sum(map(math.log,xs))/len(xs))
# reference seeds from the repo (same binary, verified identical node counts)
ref=collections.defaultdict(dict)
for l in open('ideas/45-limited-discrepancy/results.txt'):
    r=l.split()
    if len(r)>=6 and r[2]=='lds2-dds3' and r[4].startswith('Some'): ref[r[1]][r[0]]=float(r[5])
new=collections.defaultdict(dict)
S='/tmp/claude-1000/-home-simon-dev-connect-four-3d/524aa560-c19b-4d38-a9f9-a9216bade15f/scratchpad/i51/res.txt'
for l in open(S):
    r=l.split()
    if len(r)>=6 and r[3].startswith('Some'): new[r[2]][r[0]]=float(r[4])
pos=[p for p in new['d0'] if all(p in ref[s] for s in '012')]
assert all(abs(new['d0'][p]-ref['0'][p])<1 for p in pos), 'd0 must reproduce seed 0'
base={p:sum(ref[s][p] for s in '012')/3 for p in pos}
s0=ref['0']
def sc(ms,P=pos):
    v={p:min(m[p] for m in ms) for p in P}
    return gm([v[p]/base[p] for p in P]), sum(v.values())/sum(base[p] for p in P)
big=sorted(pos,key=lambda p:-base[p])[:8]
rows=[('1 run: seed 0',[s0]),('1 run: dist-order 4',[new['d4']]),
      ('2 cores: seeds 0,1',[s0,ref['1']]),('2 cores: seed 0 + d2',[s0,new['d2']]),('2 cores: seed 0 + d4',[s0,new['d4']]),
      ('3 cores: seeds 0,1,2',[s0,ref['1'],ref['2']]),('3 cores: seed 0 + d2 + d4',[s0,new['d2'],new['d4']]),
      ('3 cores: seeds 0,1 + d4',[s0,ref['1'],new['d4']])]
print(f"{'portfolio':28} {'all 24: geo':>12} {'total':>7} | {'8 largest: geo':>15} {'total':>7}")
for n,m in rows:
    a=sc(m); b=sc(m,big)
    print(f'{n:28} {a[0]:12.3f} {a[1]:7.3f} | {b[0]:15.3f} {b[1]:7.3f}')
print()
# correlation of the log-ratios: does d4 win where seed 1 wins?
import statistics
lr=lambda m:[math.log(m[p]/s0[p]) for p in pos]
x,y=lr(new['d4']),lr(ref['1'])
mx,my=statistics.mean(x),statistics.mean(y)
cov=sum((a-mx)*(b-my) for a,b in zip(x,y))
den=math.sqrt(sum((a-mx)**2 for a in x)*sum((b-my)**2 for b in y))
print(f'correlation of log(ratio vs seed 0): dist-order 4 vs seed 1 = {cov/den:+.2f}')
x2=lr(new['d2'])
mx2=statistics.mean(x2); cov2=sum((a-mx2)*(b-mx)*1 for a,b in zip(x2,x))
den2=math.sqrt(sum((a-mx2)**2 for a in x2)*sum((b-mx)**2 for b in x))
print(f'correlation: dist-order 2 vs dist-order 4 = {cov2/den2:+.2f}')
