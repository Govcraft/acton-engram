import sys;part=sys.argv[1]
import flow as F,numpy as np,senses as S
def hops(g,k,join='sum'):
    def f(e,p):
        n=e.max()+1;l=np.maximum(np.bincount(e,minlength=n)-1,1).astype(float);now=p.copy()
        for _ in range(k):
            t=np.bincount(e,now,n);come=g*(t[e]-now)/l[e];now=p+come if join=='sum' else 1-(1-p)*(1-np.minimum(come,1))
        return now
    return f
if __name__=='__main__':
    C={k:F.load(k) for k in('questions','hints')}
    V={'none':lambda e,p:p,'best .1':F.best(.1)}
    for k in(1,2,30):
        for g in(.25,.5,.75):V[f'sum g{g} hops{k}']=hops(g,k)
    for g in(.25,.5,.75,1):V[f'either g{g} hops1']=hops(g,1,'or')
    F.table(V,C)
