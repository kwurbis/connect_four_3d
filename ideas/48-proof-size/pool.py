"""Pool the per-depth ratios of examples/proofsize.rs over several runs.

Lines "#D d count r..." hold geometric means of (policy proof tree / smallest
proof tree) over every winning X position of a run with win depth d; lines
"#G d count r..." the same for DAG sizes (distinct positions) of a sample.
Means are pooled with the counts as weights.
Usage: python3 pool.py raw-v1.txt raw-v2.txt raw-v3.txt
(raw-v1 was made by an earlier version with only order, vcf and rand.)
"""
import collections
import math
import sys

TREE = ['order', 'vcf', 'rand', 'narrow', 'fast', 'zlaw']
DAG = ['order', 'vcf', 'narrow', 'fast']


def pool(files, tag, names_for):
    acc = collections.defaultdict(lambda: collections.defaultdict(lambda: [0.0, 0.0]))
    for f in files:
        names = names_for(f)
        for line in open(f):
            if not line.startswith(tag + ' '):
                continue
            r = line.split()
            d, n = int(r[1]), float(r[2])
            for name, v in zip(names, r[3:]):
                a = acc[d][name]
                a[0] += n
                a[1] += n * math.log(float(v))
    return acc


def show(acc, names, title):
    print(title)
    print('d   positions ' + ' '.join(f'{x:>7}' for x in names))
    for d in sorted(acc):
        row = acc[d]
        n = int(max(row[x][0] for x in names))
        print(f'{d:<3} {n:>9} ' + ' '.join(
            f'{math.exp(row[x][1] / row[x][0]):7.2f}' if row[x][0] else '      -' for x in names))


files = sys.argv[1:]
roots = sum(1 for f in files for line in open(f) if not line.startswith('#'))
print('roots', roots)
show(pool(files, '#D', lambda f: TREE[:3] if 'v1' in f else TREE), TREE,
     'proof tree / smallest proof tree, every winning X position')
show(pool(files, '#G', lambda f: DAG), DAG,
     'distinct positions / those of the smallest-tree strategy, sample')
