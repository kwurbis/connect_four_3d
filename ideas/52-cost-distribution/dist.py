import collections,math,statistics
D='ideas/51-win-distance/'
R=collections.defaultdict(dict)
for f in ['results.txt']:
    for l in open(D+f):
        r=l.split()
        if len(r)>=6 and r[3].startswith('Some'): R[r[2]][(r[0],r[1])]=float(r[4])
d0=R['d0']
pos=sorted({k[0] for k in d0})
print('cost distribution of the baseline (24 positions x 3 seeds = 72 runs)')
v=sorted(d0.values(),reverse=True)
tot=sum(v)
print(f'  median {statistics.median(v):.2e}  mean {tot/len(v):.2e}  max {v[0]:.2e}  max/median {v[0]/statistics.median(v):.0f}x')
for k in (1,3,7):
    print(f'  largest {k:2} of 72 runs = {100*sum(v[:k])/tot:4.1f} % of all nodes')
print(f'  mean / median = {tot/len(v)/statistics.median(v):.1f}  (a geometric-mean gain of 10 % moves the total by far less)')
print('\nspread of one position across seeds 0-2 (same setting, only the noise differs)')
rs=sorted(max(d0[(p,s)] for s in '012')/min(d0[(p,s)] for s in '012') for p in pos)
print(f'  max/min per position: median {statistics.median(rs):.1f}x, worst {rs[-1]:.0f}x, best {rs[0]:.2f}x')
print('\nhow much of the total does the worst single run decide, per setting?')
for lab in ['d4','pn4','both4','pi1']:
    ks=[k for k in R[lab] if k in d0]
    if len(ks)<24: continue
    rr=sorted(((R[lab][k]/d0[k],k) for k in ks),reverse=True)
    t=sum(R[lab][k] for k in ks); b=sum(d0[k] for k in ks)
    w=rr[0][1]
    print(f'  {lab:6} n={len(ks):2}  total {t/b:.2f}  worst run {rr[0][0]:.1f}x on {rr[0][1][0][8:]} seed {rr[0][1][1]}  -> total without it {(t-R[lab][w])/(b-d0[w]):.2f}')
