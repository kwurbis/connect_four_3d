import collections,math,statistics
S='/tmp/claude-1000/-home-simon-dev-connect-four-3d/524aa560-c19b-4d38-a9f9-a9216bade15f/scratchpad/'
gm=lambda xs: math.exp(sum(map(math.log,xs))/len(xs))
R=collections.defaultdict(dict)
for l in open('ideas/52-cost-distribution/ddepth-sweep.txt'):
    r=l.split()
    if len(r)>=6 and r[3].startswith('Some'): R[r[2]][r[0]]=float(r[4])
corr={}
for l in open('ideas/53-proof-shape/shape.txt'):
    r=l.split(); corr[r[0]]=(r[1],int(r[2]) if r[2].isdigit() else -1)
pos=sorted(R['dd3'])
labs=['dd2','dd3','dd4','dd5','dd6']
base=R['dd3']
print('ddepth sweep, 24 positions, seed 0, relative to ddepth 3')
for lab in labs:
    print(f'  {lab}: geo {gm([R[lab][p]/base[p] for p in pos]):.3f}  total {sum(R[lab].values())/sum(base.values()):.3f}  best on {sum(all(R[lab][p]<=R[o][p] for o in labs) for p in pos)}/24')
print('\nprediction: each position is fastest at ddepth = its corridor length')
hit=0; rows=[]
for p in pos:
    c=corr[p][0]; v={int(l[2:]):R[l][p] for l in labs}
    best=min(v,key=lambda k:(v[k],k))
    ok = (c.isdigit() and abs(best-int(c))<=0)
    hit+=ok
    rows.append((p,c,corr[p][1],best,ok,v))
for p,c,w,best,ok,v in sorted(rows,key=lambda r:-max(r[5].values())):
    print(f"  {p[8:]:20} corridor {c:2} width {w:2}  fastest ddepth {best}  {'MATCH' if ok else ''}  " + " ".join(f'{k}:{x/min(v.values()):.1f}' for k,x in sorted(v.items())))
print(f'\nexact matches: {hit}/24 (chance ~1/5 = 4.8)')
# does picking ddepth = corridor length beat a fixed ddepth 3?
ad={p:R['dd'+corr[p][0]][p] if corr[p][0].isdigit() and 2<=int(corr[p][0])<=6 else R['dd3'][p] for p in pos}
print(f'adaptive (ddepth = corridor length): geo {gm([ad[p]/base[p] for p in pos]):.3f} total {sum(ad.values())/sum(base.values()):.3f}')
orac={p:min(R[l][p] for l in labs) for p in pos}
print(f'oracle (best ddepth per position):   geo {gm([orac[p]/base[p] for p in pos]):.3f} total {sum(orac.values())/sum(base.values()):.3f}')
