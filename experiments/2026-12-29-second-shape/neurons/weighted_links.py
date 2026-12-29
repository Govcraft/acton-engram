"""Links with weights: does a link that is worth more between related details beat equal links?

usage: weighted_links.py <events and vectors, without the ending> <usual> <spread> [parts of names to keep]

Follows the crate's rule for one wake: what a detail passes on is shared among
its links by their weights, and reasons to wake add up. Only the weights change.
"""
import sys,collections,numpy as np
name,U,S=sys.argv[1],float(sys.argv[2]),float(sys.argv[3])
sig=lambda z:1/(1+np.exp(-1.106*(z-4.184)))
def stand(x,most=50):
    k=min(most,len(x));t=np.sort(x)[-k:];lack=1-k/most
    return (x-((1-lack)*t.mean()+lack*U))/max((1-lack)*t.std()+lack*S,S*.1)
def memories():
    ls=open(name+'.events').read().splitlines();d=int(ls[0].split()[1]);V=np.memmap(name+'.vectors','<f4','r').reshape(-1,d)
    F,Q,e=[],[],-1
    for l in [*ls[1:],'U']:
        k,*r=l.split()
        if k=='U':
            if F and Q:
                A=np.array(F);X=np.asarray(V[A[:,4]]);yield A,X,[(stand(X@V[q]),n) for q,n in Q if n]
            F,Q,e=[],[],-1
        elif k=='G':e+=1;F.append((e,int(r[0]),-1,1,int(r[1])))
        elif k=='F':F.append((e,int(r[1]),int(r[0]),0,int(r[2])))
        elif k=='Q':Q.append((int(r[-1]),set()))
        elif k=='N' and Q:Q[-1][1].add(int(r[0]))
def related(A,X):
    """How each pair in an engram stands among all pairs in the memory."""
    C=X@X.T;np.fill_diagonal(C,np.nan);m,s=np.nanmean(C),np.nanstd(C);return np.nan_to_num((C-m)/s,nan=-9.)
def waking(z,L,most):
    p=sig(z)
    if L is None:return p
    if isinstance(L,tuple):   # a neuron: what arrives is added before the threshold, so a neighbour far from the cue stays asleep
        g,L=L;kept=np.minimum(1,most/np.maximum(L.sum(1),1e-9));return 1/(1+np.exp(-(1.106*(z-4.184)+g*(p[:,None]*L*kept[:,None]).sum(0))))
    kept=np.minimum(1,most/np.maximum(L.sum(1),1e-9))
    return 1-(1-p)*np.exp(np.log1p(-np.minimum(p[:,None]*L*kept[:,None],1-1e-12)).sum(0))
def filled(P,A,b,need):
    o=np.lexsort((np.arange(len(P)),-P,A[:,3]));left=b;got=set()
    for i in o:
        if P[i]<.001:break
        if A[i,1]<=left:
            left-=A[i,1]
            if A[i,2] in need:got.add(A[i,2])
            if left<1:break
    return len(got)/len(need)
STEP=lambda z:1/(1+np.exp(-z))
V={'no links':None,'equal .25':lambda R,z:np.full(R.shape,.25),'equal .1':lambda R,z:np.full(R.shape,.1)}
for k in(.25,.5):
    for c in(0,1,2):V[f'related {k} over {c}']=lambda R,z,k=k,c=c:k*STEP(2*(R-c))
    V[f'related {k} straight']=lambda R,z,k=k:k*np.clip(R/3,0,1)
    for c in(0,1,2):V[f'both near the cue {k} over {c}']=lambda R,z,k=k,c=c:k*STEP(2*(z-c))[None,:]*np.ones(R.shape)
apart=lambda R:np.abs(np.subtract.outer(np.arange(len(R)),np.arange(len(R))))   # messages between two details
for k,h in((.25,1),(.25,2),(.5,1)):V[f'close in time {k} half after {h}']=lambda R,z,k=k,h=h:k*.5**((apart(R)-1)/h)
for c in(-1,-.5,0):V[f'both near the cue .25 over {c}, sharp']=lambda R,z,c=c:.25*STEP(6*(z-c))[None,:]*np.ones(R.shape)
for g in(2,4,8,16,32,64,128):V[f'neuron {g}']=lambda R,z,g=g:(g,np.full(R.shape,.25))
if len(sys.argv)>4:V={v:f for v,f in V.items() if v in('no links','equal .25') or any(x in v for x in sys.argv[4].split(','))}
def joined(f,R,z,same):
    if f is None:return None
    L=f(R,z);return (L[0],L[1]*same) if isinstance(L,tuple) else L*same
if __name__=='__main__':
    T={v:{500:[],200:[]} for v in V};group=[]
    for g,(A,X,qs) in enumerate(memories()):
        R=related(A,X);same=A[:,0][:,None]==A[:,0][None,:];np.fill_diagonal(same,False)
        for z,need in qs:
            group.append(g)
            for v,f in V.items():
                P=waking(z,joined(f,R,z,same),.5)
                for b in(500,200):T[v][b].append(filled(P,A,b,need))
    group=np.array(group);n=group.max()+1;draw=np.random.default_rng(0).integers(n,size=(2000,n));count=np.bincount(group,minlength=n)
    print(name.split('/')[-1],len(group),'cues,',n,'memories')
    for v in V:
        o=[]
        for b in(500,200):
            x=np.array(T[v][b]);d=np.bincount(group,x-np.array(T['no links'][b]),n);lo,hi=np.quantile(100*d[draw].sum(1)/count[draw].sum(1),[.025,.975])
            o.append(f'{100*x.mean():5.1f} ({100*d.sum()/len(x):+.1f} [{lo:+.1f},{hi:+.1f}])')
        print(f'  {v:28}','  '.join(o),flush=True)
