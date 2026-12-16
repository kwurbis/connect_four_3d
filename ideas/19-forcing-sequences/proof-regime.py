import collections,math
S='ideas/19-forcing-sequences/proof-regime.txt'
gm=lambda xs: math.exp(sum(map(math.log,xs))/len(xs))
R=collections.defaultdict(dict)
for l in open(S):
    r=l.split()
    if len(r)>=6 and r[3].startswith('Some'): R[r[2]][r[0]]=float(r[4])
base=R['or4sib']; pos=sorted(base)
print('proof regime, 24 positions, seed 0, LDS dds3, relative to the job setting --vcf-or 4 --vcf-sib')
for lab in ['novcf','or4sib','or8sib','or12sib']:
    K=[p for p in pos if p in R[lab]]
    print(f'  {lab:9} n={len(K):2}  geo {gm([R[lab][p]/base[p] for p in K]):.3f}  total {sum(R[lab][p] for p in K)/sum(base[p] for p in K):.3f}  better {sum(R[lab][p]<base[p] for p in K)}/{len(K)}')
print('\nlargest positions (nodes at the job setting):')
for p in sorted(pos,key=lambda p:-base[p])[:8]:
    print(f'  {p[8:]:20} or4 {base[p]:9.2e}  ' + '  '.join(f'{l} {R[l][p]/base[p]:5.2f}' for l in ['novcf','or8sib','or12sib'] if p in R[l]))
