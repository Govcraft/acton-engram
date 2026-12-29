import sys;sys.argv=['x','joint-test']
import senses as S,numpy as np
def rng(a,b):
    d=np.random.default_rng(0);t=[]
    for _ in range(4000):
        s=d.integers(len(a),size=len(a));t.append((a[s,0]-b[s,0]).sum()/a[s,1].sum()*100)
    return '{:+.1f} [{:+.1f},{:+.1f}]'.format((a[:,0]-b[:,0]).sum()/a[:,1].sum()*100,*np.quantile(t,[.025,.975]))
for k in('questions','hints'):
    C=S.cues(k,(0,.15));V={'mixed .15':(lambda P,Z:P[1],.1),'max.7':(lambda P,Z:np.maximum(P[0],.7*P[1]),.1),'max':(lambda P,Z:np.maximum(*P),.1),'max.7 no links':(lambda P,Z:np.maximum(P[0],.7*P[1]),0)}
    R={v:S.score(C,*j) for v,j in V.items()}
    for b in(500,200):
        for v in V:x=R[v][b];print(k,b,v.ljust(15),f'{100*x[:,0].sum()/x[:,1].sum():.1f}','against mixed',rng(x,R['mixed .15'][b]),'links',rng(R['max.7'][b],R['max.7 no links'][b]) if v=='max.7' else '',flush=True)
