"""Splits what fading cost on later chats, by whether a history was long enough to forget anything.

usage: fading.py <wildchat-later.events> <the CSV from raw/ of the words0.5 versions>

Written after the score was seen.
"""
import collections,csv,sys,numpy as np
row=collections.defaultdict(dict)
for r in csv.DictReader(open(sys.argv[2])):
    if r['budget']=='120' and int(r['needed'])>=5:row[r['version']][int(r['case'])]=int(r['found'])/int(r['needed'])
end=[]
for l in open(sys.argv[1]):
    if l[0]=='U':end.append(0.)
    elif l[0] in 'MS':end[-1]=float(l.split()[1])
cases=sorted(row['crate']);gone=np.array([end[c]>=80000*np.log(20) for c in cases]) # a strength of 1 reaches the floor of 0.05
crate,without,rival=(100*np.array([row[v][c] for c in cases]) for v in('crate','crate-without-fading','similarity-plus-keywords'))
for name,some in('nothing can be gone',~gone),('details can be gone',gone):
    print(f'{name}, {some.sum()} people')
    for what,d in('the crate minus itself without fading',crate-without),('the crate minus similarity plus keywords',crate-rival),('without fading minus similarity plus keywords',without-rival):
        d=d[some];m=d[np.random.default_rng(0).integers(len(d),size=(10000,len(d)))].mean(1);print(f'  {what:46} {d.mean():+.1f} [{np.quantile(m,.025):+.1f}, {np.quantile(m,.975):+.1f}]')
