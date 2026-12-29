"""One way to learn weights and one way to give uncertainty, shared by every version."""
import numpy as np
def fit(cues, use, l2=.02, steps=300, weight=None):
    """Weights that make the needed details most likely among a cue's candidates (listwise softmax loss)."""
    use=list(use); F=np.concatenate([f[:,use] for f,_ in cues]).astype('f8'); y=np.concatenate([y for _,y in cues]).astype(float)
    at=np.r_[0,np.cumsum([len(y) for _,y in cues])[:-1]]; n=np.diff(np.r_[at,len(y)]); q=np.repeat(np.arange(len(at)),n)
    w=np.ones(len(at)) if weight is None else np.asarray(weight,float); w=w/w.sum()
    sd=F.std(0)+1e-9; F=F/sd; th=np.zeros(len(use)); th[0]=1; mo=np.zeros(len(use)); v=np.zeros(len(use))
    for t in range(1,steps+1):
        s=F@th; s-=np.maximum.reduceat(s,at)[q]; p=np.exp(s); p/=np.add.reduceat(p,at)[q]
        r=p*y; r/=(np.add.reduceat(r,at)+1e-12)[q]
        g=-((r-p)*w[q])@F+l2*th; mo=.9*mo+.1*g; v=.99*v+.01*g*g; th=th-.05*(mo/(1-.9**t))/(np.sqrt(v/(1-.99**t))+1e-8)
    return th/sd, th
def spread(groups, seed=0, draws=4000):
    """95% interval of a mean: draw groups again, then the values inside each drawn group."""
    r=np.random.default_rng(seed); groups=[np.asarray(g,float) for g in groups]; k=len(groups); out=[]
    for _ in range(draws):
        x=[groups[i] for i in r.integers(k,size=k)]; x=[g[r.integers(len(g),size=len(g))] if len(g)>1 else g for g in x]
        out.append(sum(g.sum() for g in x)/sum(len(g) for g in x))
    return np.percentile(out,[2.5,97.5])
