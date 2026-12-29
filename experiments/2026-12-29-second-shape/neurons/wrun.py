import pickle,numpy as np,multiprocessing as mp,sys
from wild import V,zstat
from proto import fill,rrf
from learn import fit,spread
P=pickle.load(open('/tmp/ll/wprep.pkl','rb')); P.sort(key=lambda p:hash(p[1])%1000003); 
NF=['meaning','words','neurons','spread: learned together','spread: used together','past uses','best in engram','average of engram']
class Grow:
    def __init__(s,*t): s.a=[np.zeros(256,x) for x in t]; s.n=0
    def add(s,*x):
        k=len(x[0])
        while s.n+k>len(s.a[0]): s.a=[np.r_[a,np.zeros_like(a)] for a in s.a]
        for a,v in zip(s.a,x): a[s.n:s.n+k]=v
        s.n+=k
    def __getitem__(s,i): return s.a[i][:s.n]
def patterns(ev,wt,size,A,I,nv):
    """How alike each stored pattern is to what's awake, then what the ten most alike wake in turn."""
    i,e=ev[0],ev[1]; own=I[i]; r=np.bincount(e,A[i]*own*own,size)/(np.sqrt(np.bincount(e,own*own,size))+1e-9)/(np.linalg.norm(A*I)+1e-9)*wt
    if size>10: r=np.where(r>=np.partition(r,size-10)[-10],r,0)
    h=np.bincount(i,r[e],nv); return h*I
def play(job):
    pi,th,b,hm,hu,want=job; steps,nv,K,Aw=P[pi]
    X=Grow(int,float,int);U=Grow(int,int);R=Grow(int,int);df=np.zeros(nv)
    cap=sum(len(s[2])+len(s[3]) for s in steps)+1; ne=sum(1 for s in steps if s[4])+1
    row=np.zeros(cap,int);tok=np.zeros(cap,int);place=np.zeros(cap,int);eng=np.zeros(cap,int);uses=np.zeros(cap);G=np.zeros(ne,int);ET=np.zeros(ne);RT=[]
    n=e=0;act=0.;out=[];found=need=0
    for k,cue,N,F,g in steps:
        miss=N;act+=1
        if cue is not None:
            need+=len(N);cw=K[cue][0]
            if n:
                d=V[row[:n]]@V[cue];gg=V[G[:e]]@V[cue];m,s=zstat(np.concatenate([d,gg]));z=(d-m)/s;zg=(gg-m)/s;en=eng[:n]
                I=np.log(1+(n-df+.5)/(df+.5));at=lambda a:np.bincount(X[2],X[1]*a[X[0]],n)
                q=np.zeros(nv);q[cw]=I[cw];bm=at(q)
                if th is None: v=rrf(d,bm)
                else:
                    mx=zg.copy();np.maximum.at(mx,en,z);mean=(np.bincount(en,z,e)+zg)/(np.bincount(en,minlength=e)+1)
                    f1=f2=f3=np.zeros(n)
                    if want or th[2] or th[3] or th[4]:
                        A=np.zeros(nv);i,a=Aw[cue];A[i]=a;f1=at(A*I)
                        if want or th[3]: f2=at(patterns(U,np.exp2(-(act-ET[:e])/hm) if hm else 1.,e,A,I,nv))
                        if RT and (want or th[4]): f3=at(patterns(R,np.exp2(-(act-np.array(RT))/hu) if hu else 1.,len(RT),A,I,nv))
                    Fm=np.stack([z,bm,f1,f2,f3,np.log1p(uses[:n]),mx[en],mean[en]],1);v=Fm@th
                o=np.array(fill(v,tok[:n],b),int);pl=[x[0] for x in N]
                if want and pl:
                    y=np.isin(place[:n],pl)
                    if y.any():
                        t=np.unique(np.r_[np.argsort(-z)[:60],np.argsort(-bm)[:30],np.argsort(-f1)[:20],np.argsort(-f2)[:30],np.argsort(-f3)[:30],np.argsort(-uses[:n])[:20],np.flatnonzero(y)]);out.append((Fm[t],y[t]))
                hi=o[np.isin(place[o],pl)] if pl else o[:0];uses[hi]+=1;hit=set(place[hi]);found+=len(hit);miss=[x for x in N if x[0] not in hit]
                if len(hi) and len(cw):
                    w=np.unique(np.r_[cw,*(K[row[i]][0] for i in hi)]);R.add(w,np.full(len(w),len(RT)));RT.append(act)
        new=list(miss)+F
        if g and new:
            G[e]=g[1];ET[e]=act;w=np.unique(np.r_[K[g[1]][0],*(K[x[2]][0] for x in new)]).astype(int);U.add(w,np.full(len(w),e))
            for p,t,r in new:
                row[n]=r;tok[n]=t;place[n]=p;eng[n]=e;i,f=K[r];X.add(i,f,np.full(len(i),n));df[i]+=1;n+=1
            e+=1
    return found,need,out
def full(use,th): w=np.zeros(8);w[use]=th;return w
def fitjob(a): C,use=a; th,raw=fit(C,use); return full(use,th),raw
def run(pool,ids,th,b,hm=0,hu=0):
    r=pool.map(play,[(i,th,b,hm,hu,False) for i in ids],chunksize=4); return np.array([100*x[0]/x[1] if x[1]>=5 else np.nan for x in r])
if __name__=='__main__':
    o=np.random.default_rng(1).permutation(len(P)); A,B=o[::2],o[1::2]; hand=np.array([1,.2,.1,.05,.05,1,.5,.5])
    S={'meaning + words':([0,1],0,0),'+ past uses':([0,1,5],0,0),'+ links in engram':([0,1,6,7],0,0),'+ links in engram, past uses':([0,1,5,6,7],0,0),'neurons, fixed links':([0,1,2,3],0,0),'neurons, fixed links, engram, uses':([0,1,2,3,5,6,7],0,0)}
    for hu in(0,50,200): S[f'all, use links, half-life {hu or "none"}']=(list(range(8)),0,hu)
    S['all, every link fades, half-life 200']=(list(range(8)),200,200)
    with mp.Pool(4) as pool:
        C={}
        for f in {(x[1],x[2]) for x in S.values()}: C[f]=[c for r in pool.map(play,[(i,hand,120,*f,True) for i in A],chunksize=4) for c in r[2]]
        print(len(A),'people to learn from,',len(B),'scored;',len(C[0,0]),'cues',flush=True)
        T=dict(zip(S,pool.map(fitjob,[(C[x[1],x[2]],x[0]) for x in S.values()],chunksize=1)))
        Z={'recipe':[run(pool,B,None,b) for b in(120,50)]}
        for n,(use,hm,hu) in S.items(): Z[n]=[run(pool,B,T[n][0],b,hm,hu) for b in(120,50)]
    print(f'{"":42}   120    50   against meaning + words, 95% range over people')
    for n,z in Z.items():
        s=''
        for j in(0,1):
            d=(z[j]-Z['meaning + words'][j]);d=d[~np.isnan(d)];lo,hi=spread([[x] for x in d],draws=2000);s+=f'  {d.mean():+5.1f} [{lo:+.1f},{hi:+.1f}]'
        print(f'{n:42}',*(f'{np.nanmean(x):5.1f}' for x in z),s)
    for n in S: print(n,{NF[i]:round(float(w),2) for i,w in zip(S[n][0],T[n][1])})
    pickle.dump((Z,T),open('/tmp/ll/wrun.pkl','wb'))
