import collections,math
D='ideas/51-win-distance/'
R=collections.defaultdict(dict)
for f in ['results.txt']:
    for l in open(D+f):
        r=l.split()
        if len(r)>=6 and r[3].startswith('Some'): R[r[2]][(r[0],r[1])]=float(r[4])
for lab in ['pn4','both4']:
    print(f'== {lab}: worst and best vs d0, same seed')
    rs=sorted(((R[lab][k]/R['d0'][k],k,R['d0'][k],R[lab][k]) for k in R[lab] if k in R['d0']),reverse=True)
    for r,k,a,b in rs[:4]+rs[-3:]:
        print(f'  {k[0][8:]:18} seed {k[1]}  d0 {a:9.2e} -> {b:9.2e}  {r:6.2f}x')
    tot=sum(v for _,_,_,v in rs); base=sum(a for _,_,a,_ in rs)
    worst=rs[0]
    print(f'  total {tot/base:.3f}; without the single worst run: {(tot-worst[3])/(base-worst[2]):.3f}')
