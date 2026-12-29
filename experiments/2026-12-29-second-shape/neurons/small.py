"""One cut-off for memories of any size: how to judge a match when there are fewer than 50 rivals.
Tuning conversations only. A memory of size n is the n details around the needed ones, in order."""
import numpy as np,multiprocessing as mp
from proto import load
D=load('locomo-tuning');K=50
def cases(n,seed=0):
    r=np.random.default_rng(seed);out=[]
    for m in D:
        N=len(m['row'])
        for q in m['qs']:
            d,need=q[0],q[3];at=np.flatnonzero(need)
            if n is None or n>=N: s=slice(0,N)
            else:
                lo=max(0,at[0]-n+1);hi=min(at[0],N-n);a=int(r.integers(lo,hi+1)) if hi>=lo else lo;s=slice(a,a+n)
            out.append((d[s],need[s],need.sum()))
            # and the same size with nothing needed in it, if there is room
    return out
def top(d,k=K): t=np.sort(d)[-k:];return t
def raw(d,p): return d
def rivals(d,p): t=top(d);return (d-t.mean())/(t.std()+1e-6)
def padded(d,p):
    # rivals that aren't there are taken from the usual mean and spread of the 50 best
    mu,sd=p[:2];t=top(d);k=len(t);w=k/K;m=w*t.mean()+(1-w)*mu;v=w*(t.var()+(t.mean()-m)**2)+(1-w)*(sd**2+(mu-m)**2);return (d-m)/np.sqrt(v+1e-12)
def usual(d,p): return (d-p[0])/p[1]
def blended(d,p):
    # the mean and the spread each lean on the usual ones by the share of rivals that are missing
    t=top(d);w=len(t)/K;return (d-(w*t.mean()+(1-w)*p[0]))/(w*t.std()+(1-w)*p[1]+1e-6)
def shifted(d,p):
    # how much this cue resembles everything, seen in the whole memory, moves the usual mean
    t=top(d);w=len(t)/K;n=len(d);move=(d.mean()-p[2])*n/(n+5);return (d-(w*t.mean()+(1-w)*(p[0]+move)))/(w*t.std()+(1-w)*p[1]+1e-6)
def run(n):
    full=[top(c[0]) for c in cases(None)];p=(np.mean([t.mean() for t in full]),np.mean([t.std() for t in full]),np.mean([c[0].mean() for c in cases(None)]));res={}
    for name,f in(('similarity itself',raw),('the 50 most similar',rivals),('usual values only',usual),('padded with usual values',padded),('leaning on usual values',blended),('usual values moved by the cue',shifted)):
        S=[(f(d,p),y) for d,y,_ in cases(None)];wr=np.sort(np.concatenate([s[~y] for s,y in S]))[::-1];cut=wr[2*len(S)]
        C=cases(n);H=[(f(d,p)>cut,y) for d,y,_ in C];nohit=[(f(d[~y],p)>cut) for d,y,_ in C if (~y).sum()>0]
        res[name]=(100*np.mean([h[y].mean() for h,y in H]),np.mean([(h&~y).sum() for h,y in H]),np.mean([h.sum() for h in nohit]))
    return n,res,p
if __name__=='__main__':
    with mp.Pool(4) as pool: R=pool.map(run,[5,10,20,50,100,200,None],chunksize=1)
    print('usual mean and spread of the 50 best, and mean of all:',[round(float(x),3) for x in R[0][2]]);print('each cell: needed details found %, wrong wakes per cue, wrong wakes when nothing needed is there')
    print(f'{"details in memory":30}',*(f'{str(n or "all"):>18}' for n,_,_ in R))
    for k in R[0][1]: print(f'{k:30}',*(f'{r[k][0]:7.1f} {r[k][1]:4.1f} {r[k][2]:5.1f}' for _,r,_ in R))
