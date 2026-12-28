import numpy as np,sys
A=np.load(sys.argv[1]); TH=float(sys.argv[2]); u,i,n,m,N,gs,ag,al,af,sec,sim,used,_=A.T; used=used>0
print('reuse by similarity'); 
for a,b in((-1,.0001),(.0001,.02),(.02,.05),(.05,.1),(.1,.2),(.2,.4),(.4,1.1)):
    k=(sim>=a)&(sim<b); print(f'{a:.2f}-{b:.2f} n={k.sum()} used={100*used[k].mean():.2f}% share of uses={100*used[k].sum()/used.sum():.0f}%')
K=sim>=TH
def mh(ex,ref,strata):
    # Mantel-Haenszel risk ratio, per user parts for a bootstrap
    s=ex|ref; key=np.unique(np.stack([x[s] for x in strata]),axis=1,return_inverse=True)[1].ravel()
    e=ex[s];y=used[s];U=u[s].astype(int); T=np.bincount(key); a=np.bincount(key,e&y);n1=np.bincount(key,e);c=np.bincount(key,~e&y);n0=T-n1
    num=a*n0/T;den=c*n1/T; us=np.zeros(len(T),int); us[key]=U
    nu=np.bincount(us,num,minlength=int(u.max())+1);de=np.bincount(us,den,minlength=int(u.max())+1)
    rng=np.random.default_rng(1);b=[]
    act=np.flatnonzero(nu+de>0)
    for _ in range(500):
        z=rng.choice(act,len(act)); b.append(nu[z].sum()/max(de[z].sum(),1e-9))
    return f'RR {nu.sum()/de.sum():.3f} [{np.percentile(b,2.5):.3f},{np.percentile(b,97.5):.3f}] uses {int((e&y).sum())}/{int((~e&y).sum())} users {len(act)}'
print('raw hazard by misses since last use (matched only)')
for lo,hi in((0,0),(1,1),(2,2),(3,4),(5,8),(9,16),(17,999)):
    k=K&(m>=lo)&(m<=hi); print(lo,hi,k.sum(),f'{100*used[k].mean():.2f}%')
print('same user, session, uses n:')
for lo,hi in((1,1),(2,3),(4,8),(9,999)): print(' misses',lo,hi,'vs 0',mh(K&(m>=lo)&(m<=hi),K&(m==0),(u,i,np.minimum(n,5))))
print('misses vs age, same user, session, n, and same session-gap since last use:')
g=np.digitize(gs,[2,3,5,9,17,33])
for lo,hi in((1,1),(2,3),(4,999)): print(' misses',lo,hi,'vs 0',mh(K&(m>=lo)&(m<=hi),K&(m==0),(u,i,np.minimum(n,5),gs)))
print('age vs misses: same user, session, n, m; older gap vs newest (gap>4 vs <=2)')
print(mh(K&(gs>4),K&(gs<=2),(u,i,np.minimum(n,5),m)))
print('order: same n and N (>=2 matched chances, n>=2): m high vs low'); k=K&(n>=2)&(N>=2); print(mh(k&(m>=2),k&(m<=1),(u,i,n,N)))
print('uses: same session, m: n>=2 vs 1',mh(K&(n>=2),K&(n==1),(u,i,m)), 'n>=4 vs 2-3',mh(K&(n>=4),K&(n>=2)&(n<=3),(u,i,m)))
