"""Is the hint found at all? One of its details is enough, so pulling in the others earns nothing."""
import sys;part=sys.argv[1];sys.argv=['x',part]
import flow as F,numpy as np
def score(C,f):
    R={500:{},200:{}}
    for g,A,Z,need in C:
        P=f(A[:,0],Z[0]);o=np.lexsort((np.arange(len(P)),-P,A[:,3]))
        for b in R:
            left=b;got=0
            for i in o:
                if A[i,1]<=left:
                    left-=A[i,1];got+=A[i,2] in need
                    if left<3:break
            r=R[b].setdefault(g,[0,0]);r[0]+=got>0;r[1]+=1
    return {b:np.array(list(R[b].values()),float) for b in R}
def rng(a,b):
    d=np.random.default_rng(0);g=(a-b)[:,0];w=a[:,1];s=d.integers(len(a),size=(4000,len(a)));t=100*g[s].sum(1)/w[s].sum(1);return '{:+.1f} [{:+.1f},{:+.1f}]'.format(100*g.sum()/w.sum(),*np.quantile(t,[.025,.975]))
V={'no links':lambda e,p:p,'best .1':F.best(.1),'flow .5':F.flow(.5),'flow .5, always 6':F.flow(.5,6)}
for k in('questions','hints'):
    C=F.load(k);R={v:score(C,f) for v,f in V.items()};Q={v:F.score([(g,A,Z[0],n) for g,A,Z,n in C],f) for v,f in V.items()}
    for b in(500,200):
        for v in V:print(k,b,v.ljust(20),'share found',f'{F.s(Q[v][b]):.1f}',rng(Q[v][b],Q['no links'][b]),'| found at all',f'{F.s(R[v][b]):.1f}',rng(R[v][b],R['no links'][b]),flush=True)
