import re,glob,collections
import os
D=os.path.dirname(os.path.abspath(__file__))+'/'
def traces():
    T=collections.defaultdict(dict)
    for f in glob.glob(D+'*-[0-9].txt'):
        pos,seed=f.split('/')[-1][:-4].rsplit('-',1)
        txt=open(f).read()
        m=re.search(r'total (\d+)',txt)
        if not m or 'Some(true)' not in txt: continue
        pts=[];n=None
        for line in txt.split('\n'):
            a=re.search(r'root pn (\d+) dn (\d+), \d+ calls, (\d+) probe nodes',line)
            if a: n=int(a.group(3)); pn=int(a.group(1)); continue
            b=re.search(r'replies won/lost/all (.*)',line)
            if b and n is not None:
                ws=[tuple(map(int,x.split(':')[1].split('/'))) for x in b.group(1).split()]
                best=max(w/max(al,1) for w,l,al in ws)
                tot=sum(w for w,l,al in ws)
                lost=sum(1 for w,l,al in ws if l>0)
                pts.append((n,pn,best,tot,lost))
        T[pos][seed]=(int(m.group(1)),pts)
    return T
if __name__=='__main__':
    for pos,ss in sorted(traces().items()):
        print(pos)
        for s,(fin,pts) in sorted(ss.items()):
            smp=[pts[i] for i in range(0,len(pts),max(1,len(pts)//8))]
            print(f"  seed {s} final {fin:.2e}: "+' '.join(f"{n/1e6:.0f}M:{b:.2f}/{t}/{l}" for n,p,b,t,l in smp))
