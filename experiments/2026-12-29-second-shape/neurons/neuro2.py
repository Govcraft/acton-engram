from neuro import *
# learned weights: fit few numbers on LoCoMo tuning, by logistic loss over the 50 best + needed
def feats(m,q,theta=.6):
    d,g,w,need,C,ci=q;n=m['n']; z=zt(np.concatenate([d,g])); I=m['own']
    S=np.clip((C-theta)/(1-theta),0,1); A=(S*(ci[:,None]/8)).max(0)
    X=m['X']; f1=X@(A*I)
    U=m['U']*I; U=U/(np.linalg.norm(U,axis=1,keepdims=True)+1e-9)
    e=U@(A*I)/(np.linalg.norm(A*I)+1e-9); e10=np.where(e>=np.sort(e)[-10:][0],e,0); H=U.T@e10; H=H/(H.max()+1e-9)*A.max()
    f2=X@(H*I)
    en=m['eng']
    def rest(v): 
        mx=v[n:].copy(); np.maximum.at(mx,en,v[:n]); return mx[en], sib(m,v[:n],'mean',v[n:])
    a=[z[:n],w,f1[:n],f2[:n]]
    zm,zs=rest(z); fm,fs=rest(f1); wm=np.zeros(len(m['gist']));np.maximum.at(wm,en,w)
    return np.stack([*a,zm,zs,fm,fs,wm[en]],1),need
NAMES=['meaning','words','neurons','neurons after spread','best in engram','mean of engram','neurons, best in engram','neurons, mean of engram','words, best in engram']
def rows(D): return [(m,[feats(m,q) for q in m['qs']]) for m in D]
def fit(R,use,l2=.02):
    X=[];Y=[];W_=[]
    for m,qs in R:
        for F,y in qs:
            F=F[:,use]; X.append(F);Y.append(y); 
    sd=np.concatenate(X).std(0)+1e-9
    th=np.zeros(len(use)); th[0]=1.; 
    # listwise softmax loss, plain gradient (Adam)
    mom=v2=np.zeros(len(use))
    for t in range(1,301):
        gr=np.zeros(len(use))
        for F,y in zip(X,Y):
            s=(F/sd)@th; p=np.exp(s-s.max());p/=p.sum(); py=p*y; py/=py.sum()+1e-12; gr+=((py-p)[:,None]*(F/sd)).sum(0)
        gr=-gr/len(X)+l2*th; mom=.9*mom+.1*gr; v2=.99*v2+.01*gr**2; th=th-.05*(mom/(1-.9**t))/(np.sqrt(v2/(1-.99**t))+1e-8)
    return th/sd,th
def score(R,th,use,budgets):
    out=[]
    for b in budgets:
        r=[]
        for m,qs in R:
            for F,y in qs: o=fill(F[:,use]@th,m['tok'],b); r.append(y[o].sum()/y.sum())
        out.append(100*np.mean(r))
    return out
if __name__=='__main__':
    wv=Words(); R={n:(rows(build(n,wv)),b) for n,b in(('locomo-tuning',(500,200)),('locomo-test',(500,200)),('plus',(500,200)),('stories-related',(60,30)),('stories-unrelated',(60,30)))}
    pl=R['plus'][0]; half=[x for i,x in enumerate(pl) if i%2==0]; R['plus-other-half']=([x for i,x in enumerate(pl) if i%2],(500,200))
    sets={'meaning':[0],'meaning+words':[0,1],'meaning+words+neurons':[0,1,2],'+spread':[0,1,2,3],'no engram, all':[0,1,2,3],'words+engram':[0,1,4,5,8],'everything':list(range(9))}
    for tr,Rt in(('LoCoMo tuning',R['locomo-tuning'][0]),('LoCoMo tuning and half of Plus',R['locomo-tuning'][0]+half)):
        print('\nweights learned on',tr); print(f'{"":26}',*(f'{n[-13:]:>15}' for n in R))
        for k,u in sets.items():
            th,raw=fit(Rt,u); print(f'{k:26}',*('  '+' '.join(f'{x:6.1f}' for x in score(r,th,u,b)) for r,b in R.values()),flush=True)
        print({n:round(x,2) for n,x in zip(NAMES,raw)})
