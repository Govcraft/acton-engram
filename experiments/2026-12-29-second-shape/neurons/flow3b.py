import sys;part=sys.argv[1]
import flow as F,numpy as np
from flow3 import capped
def both(C,f):
    R={500:[0,0,0],200:[0,0,0]}
    for g,A,Z,need in C:
        P=f(A[:,0],Z[0]);o=np.lexsort((np.arange(len(P)),-P,A[:,3]))
        for b in R:
            left=b;got=0
            for i in o:
                if A[i,1]<=left:
                    left-=A[i,1];got+=A[i,2] in need
                    if left<3:break
            r=R[b];r[0]+=got/len(need);r[1]+=got>0;r[2]+=1
    return [100*r[1]/r[2] for r in R.values()]
C={k:F.load(k) for k in('questions','hints')}
print('found at all')
for v,f in {'none':lambda e,p:p,'best .1':F.best(.1),**{f'w{w} cap{c}':capped(w,c) for w,c in((.05,.5),(.1,.5),(.15,.5),(.25,.5),(1,.75))}}.items():
    r=both(C['questions'],f)+both(C['hints'],f);print(v.ljust(14),*(f'{q:.1f}' for q in r),f'mean {np.mean(r):.1f}',flush=True)
