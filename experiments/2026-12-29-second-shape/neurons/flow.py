"""Waking that flows inside an engram: each trace shares what woke it among its links, and what arrives adds up."""
import sys;part=sys.argv[1];share=float(sys.argv[2]) if len(sys.argv)>2 else .15
import numpy as np,senses as S
raw=[1/(1+0)]
def flow(g,links=None,power=1.):
    def f(e,p):
        n=e.max()+1;c=np.bincount(e,minlength=n);l=np.maximum((c-1),1).astype(float) if links is None else np.full(n,float(links))
        l=l**power*(1 if links is None else 1)
        M=np.bincount(e,p,n);q=g/l;t=M/(1+q-q*c) # total after everything has flowed
        return (p+q[e]*t[e])/(1+q[e])
    return f
def best(l):
    def f(e,p):
        b=np.zeros(e.max()+1);np.maximum.at(b,e,p);return np.maximum(p,l*b[e])
    return f
def score(C,f):
    R={500:{},200:{}}
    for g,A,Z,need in C:
        P=f(A[:,0],Z);o=np.lexsort((np.arange(len(P)),-P,A[:,3]))
        for b in R:
            left=b;got=0
            for i in o:
                if A[i,1]<=left:
                    left-=A[i,1];got+=A[i,2] in need
                    if left<3:break
            r=R[b].setdefault(g,[0,0]);r[0]+=got/len(need);r[1]+=1
    return {b:np.array(list(R[b].values())) for b in R}
s=lambda x:100*x[:,0].sum()/x[:,1].sum()
def load(kind):
    return [(g,A,(S.sig(Z[0]),),need) for g,A,Z,need in S.cues(kind,(share,))]
def table(V,C):
    for v,f in V.items():
        r=[s(y[b]) for k in C for y in [score([(g,A,Z[0],n) for g,A,Z,n in C[k]],f)] for b in(500,200)];print(v.ljust(24),*(f'{q:.1f}' for q in r),f'mean {np.mean(r):.1f}',flush=True)
if __name__=='__main__':
    C={k:load(k) for k in('questions','hints')}
    sizes=[np.bincount(np.bincount(A[:,0]))for g,A,Z,n in C['hints'][:1]];print('engram sizes',sizes)
    V={'best .1':best(.1)}
    for g in(.25,.5,.75):V[f'flow {g}']=flow(g)
    for g in(.25,.5,.75):V[f'flow {g}, always 6 links']=flow(g,6)
    table(V,C)
