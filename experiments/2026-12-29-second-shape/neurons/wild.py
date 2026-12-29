import sys,math,collections,numpy as np,multiprocessing as mp
from proto import fill,rrf
B='/tmp/assoc/wildchat-tuning'
def people(limit=None):
    ls=open(B+'.events').read().splitlines()[1:]; P=[]
    for l in ls:
        k,*r=l.split()
        if k=='U': P.append([])
        elif k in'MS': P[-1].append([k,int(r[-1]) if k=='M' else None,[],[],None])
        elif k=='G': P[-1][-1][4]=(int(r[0]),int(r[1]))
        elif k in'NF': P[-1][-1][2 if k=='N' else 3].append(tuple(map(int,r)))
    return P
def zstat(s): t=np.partition(s,len(s)-50)[-50:] if len(s)>50 else s; return t.mean(),t.std()+1e-6
def play(job):
    steps,cfg,b=job
    kw,a,mean,use,how,thr,wu,gw=[cfg[k] for k in('kw','max','mean','use','how','thr','wu','gist')]
    n=0;cap=sum(len(s[2])+len(s[3]) for s in steps)+1; D=np.zeros((cap,256),'f4'); G=np.zeros((len(steps)+1,256),'f4')
    tok=np.zeros(cap,int);place=np.zeros(cap,int);eng=np.zeros(cap,int);uses=np.zeros(cap);L=np.zeros(cap); last=np.zeros(cap); e=0
    post=collections.defaultdict(dict); found=need=wr=0; wk=0; t=0
    for k,cue,N,F,g in steps:
        t+=1; miss=N; 
        if cue is not None:
            wk+=1; need+=len(N)
            if n:
                d=D[:n]@V[cue]; gg=G[:e]@V[cue]
                w=np.zeros(n); avg=L[:n].mean()
                for s in set(T[cue]):
                    p=post.get(s)
                    if p:
                        ix=np.fromiter(p.keys(),int);f=np.fromiter(p.values(),float); w[ix]+=math.log(1+(n-len(p)+.5)/(len(p)+.5))*f*2.2/(f+1.2*(.25+.75*L[ix]/avg))
                if how=='recipe': v=rrf(d,w)
                else:
                    m,s=zstat(np.concatenate([d,gg])) if a or mean else zstat(d); v=(d-m)/s+kw*w
                    v=v+use*np.log1p(uses[:n])
                    zg=(gg-m)/s*gw+(1-gw)*-1
                    if a or mean:
                        mx=zg.copy(); np.maximum.at(mx,eng[:n],v); su=np.bincount(eng[:n],v,e)+zg; c=np.bincount(eng[:n],minlength=e)+1
                        v=v+a*mx[eng[:n]]+mean*(su/c)[eng[:n]]
                    if thr: v=v-thr*np.log(tok[:n])
                o=np.array(fill(v,tok[:n],b),int)
                np_={x[0] for x in N}; hit=set()
                for i in o:
                    if place[i] in np_: hit.add(place[i]); uses[i]+=1
                    else: wr+=1
                found+=len(hit); miss=[x for x in N if x[0] not in hit]
        new=list(miss)+F
        if g and new:
            G[e]=V[g[1]]
            for p,tk,row in new:
                D[n]=V[row];tok[n]=tk;place[n]=p;eng[n]=e;L[n]=len(T[row])
                for s,f in collections.Counter(T[row]).items(): post[s][n]=f
                n+=1
            e+=1
    return found,need,wr,wk
V=np.fromfile(B+'.vectors','<f4').reshape(-1,256); T=[l.split() for l in open(B+'.terms').read().split('\n')[:-1]]
base=dict(kw=0,max=0,mean=0,use=0,how='',thr=0,wu=0,gist=1)
if __name__=='__main__':
    P=people(); P.sort(key=len,reverse=True); pool=mp.Pool(4)
    C=eval(sys.argv[1]) 
    for name,c in C.items():
        o=[]
        for b in(120,50):
            r=[x for x in pool.imap_unordered(play,[(p,{**base,**c},b) for p in P],chunksize=1)]
            q=[x for x in r if x[1]>=5]; o.append(f'{100*np.mean([x[0]/x[1] for x in q]):6.1f} ({sum(x[2] for x in r)/sum(x[3] for x in r):.1f})')
        print(f'{name:30}',*o,flush=True)
