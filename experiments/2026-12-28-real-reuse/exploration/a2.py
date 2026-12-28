import pickle,numpy as np,math,sys
from multiprocessing import Pool
NU,df=pickle.load(open('df.pkl','rb')); S=pickle.load(open('sess.pkl','rb'))
RARE=int(sys.argv[1]) if len(sys.argv)>1 else 50; TH=float(sys.argv[2]) if len(sys.argv)>2 else .1
def idf(w): return math.log((NU+1)/(df.get(w,0)+1))
def panel(a):
    ui,ses=a; ses=[s for s in ses if s[2]]
    if len(ses)<5: return None
    M=[];sid=[]
    for i,s in enumerate(ses):
        for m in s[2]: M.append(set(m)); sid.append(i)
    sid=np.array(sid); V={}; 
    for m in M:
        for w in m: V.setdefault(w,len(V))
    X=np.zeros((len(M),len(V)),np.float32)
    for r,m in enumerate(M):
        for w in m: X[r,V[w]]=idf(w)
    q=(X**2).sum(1); D=X@X.T
    rows=[]
    for w,j in V.items():
        if df.get(w,0)>RARE: continue
        r=np.flatnonzero(X[:,j]); us=np.unique(sid[r]); f=us[0]
        if f==len(ses)-1: continue
        v=idf(w)**2; has=X[:,j]>0
        ctx=r[sid[r]==f]; n=1;m=0;N=0;last=f;hit=0
        for i in range(f+1,len(ses)):
            k=np.flatnonzero(sid==i)
            d=D[np.ix_(k,ctx)]-v*has[k][:,None]
            nn=np.sqrt(np.maximum(q[k]-v*has[k],1e-9))[:,None]*np.sqrt(np.maximum(q[ctx]-v,1e-9))[None]
            sim=float((d/nn).max()); used=bool(has[k].any())
            rows.append((ui,i,n,m,N,i-last,i-f,ses[i][1]-ses[last][1],ses[i][1]-ses[f][1],ses[i][0]-ses[last][0],sim,used,j))
            if sim>=TH: N+=1
            if used: n+=1;m=0;last=i;ctx=k[has[k]]
            elif sim>=TH: m+=1
    return np.array(rows,dtype=np.float32) if rows else None
if __name__=='__main__':
    with Pool(4) as P: R=[x for x in P.imap(panel,enumerate(S.values()),8) if x is not None]
    A=np.concatenate(R); np.save(f'panel_{RARE}_{TH}.npy',A); print('users',len(R),'rows',A.shape,'used',A[:,11].mean())
