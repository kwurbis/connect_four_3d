import sys,math,collections
gm=lambda xs: math.exp(sum(map(math.log,xs))/len(xs))
R=collections.defaultdict(dict); T=collections.defaultdict(dict)
for f in sys.argv[1:]:
    for l in open(f):
        r=l.split()
        if len(r)>=6 and r[3].startswith('Some'):
            R[r[2]][(r[0],r[1])]=float(r[4]); T[r[2]][(r[0],r[1])]=float(r[5])
base='d0'
for lab in sorted(R):
    K=[k for k in R[lab] if k in R[base]]
    if lab==base or not K: continue
    g=gm([R[lab][k]/R[base][k] for k in K]); t=sum(R[lab][k] for k in K)/sum(R[base][k] for k in K)
    wins=sum(R[lab][k]<R[base][k] for k in K)
    big=sorted(K,key=lambda k:-R[base][k])[:8]
    gb=gm([R[lab][k]/R[base][k] for k in big]); tb=sum(R[lab][k] for k in big)/sum(R[base][k] for k in big)
    ms=sum(T[lab][k] for k in big)/max(1,sum(T[base][k] for k in big))
    print(f'{lab:10} n={len(K):3}  nodes geo {g:.3f} total {t:.3f} better {wins}/{len(K)} | 8 largest: geo {gb:.3f} total {tb:.3f} wall {ms:.3f}')
print('d0 totals: %.3e nodes, %.0f s'%(sum(R[base].values()), sum(T[base].values())/1000))
print()
K=sorted(R['d0'],key=lambda k:-R['d0'][k])
for k in K[:12]:
    print(f"{k[0]:22} d0 {R['d0'][k]:10.3e}  " + "  ".join(f"{lab} {R[lab][k]/R['d0'][k]:5.2f}" for lab in sorted(R) if lab!='d0' and k in R[lab]))
