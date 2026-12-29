"""Each link passes its strength on, but a trace never passes on more than `cap` in all."""
import sys;part=sys.argv[1]
import flow as F,numpy as np
def capped(w,cap):
    def f(e,p):
        n=e.max()+1;l=np.maximum(np.bincount(e,minlength=n)-1,1).astype(float);q=np.minimum(w,cap/l)
        come=q[e]*(np.bincount(e,p,n)[e]-p);return 1-(1-p)*(1-np.minimum(come,1))
    return f
if __name__=='__main__':
    C={k:F.load(k) for k in('questions','hints')}
    F.table({'none':lambda e,p:p,**{f'w{w} cap{c}':capped(w,c) for c in(.5,.75,1) for w in(.05,.1,.15,.25,1)}},C)
