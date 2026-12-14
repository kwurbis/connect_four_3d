import math,collections,sys
rows=[l.split() for l in open(sys.argv[1]) if l.strip()]
R=collections.defaultdict(list)
for r in rows:
    pos,kb,sd=r[0],int(r[1]),r[3]
    if len(r)>=7 and r[4].startswith('Some'):
        n=float(r[5]); cens=False
    else:
        # timeout: at least 400 s worth of nodes (~5e6/s)
        n=float(r[-1])*5e6; cens=True
    R[(pos,kb)].append((n,cens))
sizes=sorted({k for _,k in R}); poss=sorted({p for p,_ in R})
gm=lambda xs: math.exp(sum(math.log(x) for x in xs)/len(xs))
base={p:gm([n for n,_ in R[(p,sizes[-1])]]) for p in poss}
print("size    entries   geo-mean ratio to 256 MB   (per position, seeds averaged)   censored")
for kb in sizes:
    ent=kb*1024/32+kb*1024/16
    rs=[gm([n for n,_ in R[(p,kb)]])/base[p] for p in poss if R[(p,kb)]]
    c=sum(cc for p in poss for _,cc in R[(p,kb)])
    print(f"{kb:7}KB {ent:9.0f}  {gm(rs):6.2f}x   "+" ".join(f"{x:5.1f}" for x in rs)+f"   {c}")
print("\nby pressure (nodes of the 256 MB run per table entry):")
B=collections.defaultdict(list)
for p in poss:
    for kb in sizes:
        if not R[(p,kb)]: continue
        ent=kb*1024/32+kb*1024/16
        pr=base[p]/ent
        b=round(math.log10(pr)*2)/2
        B[b].append(gm([n for n,_ in R[(p,kb)]])/base[p])
for b in sorted(B):
    print(f"  ~10^{b:4.1f} nodes/entry: {len(B[b]):3} cases, cost {gm(B[b]):6.2f}x (min {min(B[b]):.2f}, max {max(B[b]):.1f})")
