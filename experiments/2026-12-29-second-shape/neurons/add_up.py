"""How waking spreads inside an engram: the best route, chances that add up, or drive that adds up like in a neuron."""
import sys;part=sys.argv[1]
import numpy as np,senses as S
s=lambda x:100*x[:,0].sum()/x[:,1].sum();sig=S.sig
def groups(e,z):
    n=e.max()+1;b=np.full(n,-9.);np.maximum.at(b,e,z);t=np.bincount(e,z,n);c=np.bincount(e,minlength=n);return b,t,c
def best(l):return lambda e,z:np.maximum(sig(z),l*groups(e,sig(z))[0][e])
def either(l):
    def f(e,z):
        p=sig(z);q=np.bincount(e,np.log1p(-l*p),e.max()+1)[e]-np.log1p(-l*p);return 1-(1-p)*np.exp(q)
    return f
def drive(a,m=0.):
    def f(e,z):
        b,t,c=groups(e,z);o=(t[e]-z)/np.maximum(c[e]-1,1);return sig(z+a*np.maximum(b[e]-z,0)+m*o)
    return f
def score(C,f):
    R={500:{},200:{}}
    for g,A,Z,need in C:
        P=f(A[:,0],Z[0]);o=np.lexsort((np.arange(len(P)),-P,A[:,3]))
        for b in R:
            left=b;got=0
            for i in o:
                if P[i]<.001:continue
                if A[i,1]<=left:
                    left-=A[i,1];got+=A[i,2] in need
                    if left<3:break
            r=R[b].setdefault(g,[0,0]);r[0]+=got/len(need);r[1]+=1
    return {b:np.array(list(R[b].values())) for b in R}
if __name__=='__main__':
    V={'best .1':best(.1)}
    for l in(.05,.1,.2):V[f'either {l}']=either(l)
    for a in(.1,.2,.3,.4):V[f'drive {a}']=drive(a)
    for a,m in((0,.1),(0,.2),(0,.4),(.1,.1),(.1,.2),(.2,.2)):V[f'drive {a} mean {m}']=drive(a,m)
    C={k:S.cues(k,(.15,)) for k in('questions','hints')}
    for v,f in V.items():
        x=[score(C[k],f) for k in C];r=[s(y[b]) for y in x for b in(500,200)];print(v.ljust(20),*(f'{q:.1f}' for q in r),f'mean {np.mean(r):.1f}',flush=True)
