"""Associations that a model wrote when each engram formed, against the same rivals. Usage: written.py associations.jsonl [--shuffled]"""
import sys,json,pickle,collections,numpy as np,multiprocessing as mp,os
from pathlib import Path
from proto import load,fill,zt
from learn import fit,spread
from gate import soft
H=Path(__file__).resolve().parent.parent;sys.path.insert(0,str(H))
W=Path('/tmp/assoc')
def read(path):
    import associate
    got={r['key']:r for r in map(json.loads,open(path))};by=collections.defaultdict(list);miss=0
    for ms in associate.engrams(W):
        r=got.get(associate.key(ms))
        if not r: miss+=1;continue
        for a in r['associations']:
            t=a['matters_when'].strip()
            if 1<=a['message']<=len(ms) and t and (t,a['weight']) not in by[ms[a['message']-1]]: by[ms[a['message']-1]].append((t,a['weight']))
    if '--shuffled' in sys.argv: # same counts and weights on the same messages, but the words belong to another message
        t=[t for v in by.values() for t,_ in v];np.random.default_rng(0).shuffle(t);t=iter(t);by={k:[(next(t),w) for _,w in v] for k,v in by.items()}
    return by,miss
def embed(texts):
    import associations as first
    h=first.Harrier(W);return h.embed(texts)
def prep(name,by,vec):
    T=json.load(open(f'/tmp/ll/texts/{name}.json'));K=json.load(open(f'/tmp/ll/{name}.kinds'));F=pickle.load(open(f'/tmp/ll/feats-{name}.pkl','rb'));D=load(name)
    V=np.memmap(f'/tmp/assoc/{name}.vectors','<f4','r').reshape(-1,1024);cues=[];cur=None
    for l in open(f'/tmp/assoc/{name}.events').read().splitlines()[1:]:
        k,*r=l.split()
        if k=='Q':cur=int(r[-1])
        elif k=='N' and cur is not None:cues.append(cur);cur=None
    it=iter(cues);out=[]
    for m,(tok,qs),k in zip(D,F,K):
        n=len(m['row']);own=[];ow=[];S=[]
        for i,r in enumerate(m['row']):
            for t,w in by.get(T[r],[]): own.append(i);ow.append(w);S.append(vec[t])
        own=np.array(own);ow=np.array(ow,float);S=np.array(S);en=m['eng'];new=[]
        for q in qs:
            z=zt(S@V[next(it)]);a=np.full(n,z.min());np.maximum.at(a,own,z);b=np.zeros(n);np.maximum.at(b,own,np.log1p(np.exp(z))*ow/5)
            ea=np.full(en.max()+1,-99.);np.maximum.at(ea,en,a);eb=np.zeros(en.max()+1);np.maximum.at(eb,en,b);imp=np.zeros(n);np.maximum.at(imp,own,ow)
            new.append((np.c_[q[0],a,b,ea[en],eb[en],imp],q[1],q[2]))
        out.append((tok,new[:k[0]],new[k[0]:]))
    return out
VS={'similarity + keywords':[0,1],'+ written, counted alike':[0,1,9],'+ written, times weight':[0,1,10],'+ written, both ways':[0,1,9,10,13],'engram, nothing written':[0,1,4,5,8],'engram + written, weighted':[0,1,4,5,8,10,12],'engram + neurons, nothing written':list(range(9)),'engram + neurons + written':[*range(9),10,12]}
def job(a):
    n,use=a;A=[q[:2] for _,q_,_ in TR for q in q_];B=[q[:2] for _,_,h in TR for q in h];w=[1/len(A)]*len(A)+[1/len(B)]*len(B)
    tq,rq=fit(A,use);th,rh=fit(B,use);tb,_=fit(A+B,use,weight=w)
    f={'one set':lambda F:F@tb,'two ways':lambda F:.5*soft(F@tq)+.5*soft(F@th)};R={}
    for m,v in f.items():
        for j,k in((1,'questions'),(2,'hints')): R[n,m,k]=[[[100*q[1][o].sum()/q[1].sum() for q in M[j] for o in [fill(v(q[0][:,use]),M[0],b)]] for M in TE] for b in(500,200)]
    return R,(n,rq.round(2).tolist(),rh.round(2).tolist())
if __name__=='__main__':
    by,miss=read(sys.argv[1]);ts=sorted({t for v in by.values() for t,_ in v});print(sum(map(len,by.values())),'associations on',len(by),'messages;',miss,'engrams missing;',len(ts),'different')
    E=embed(ts);vec=dict(zip(ts,E));TR,TE=(prep(n,by,vec) for n in('joint-tuning','joint-test'))
    with mp.Pool(4) as p:O=p.map(job,VS.items(),chunksize=1)
    R={k:v for r,_ in O for k,v in r.items()}
    print(f'{"":46}{"questions":>14}{"hints":>14}')
    for n in VS:
        for m in('one set','two ways'):print(f'{n+": "+m:46}',' '.join(f'{np.mean(sum(R[n,m,k][j],[])):6.1f}' for k in('questions','hints') for j in(0,1)))
    P=[('+ written, counted alike','similarity + keywords'),('+ written, times weight','+ written, counted alike'),('engram + written, weighted','+ written, both ways'),('engram + written, weighted','engram, nothing written'),('engram + neurons + written','engram + written, weighted'),('engram + neurons + written','similarity + keywords')]
    for m in('one set','two ways'):
        for x,y in P:
            s=[]
            for k in('questions','hints'):
                for j in(0,1):
                    d=[np.subtract(a,b) for a,b in zip(R[x,m,k][j],R[y,m,k][j])];lo,hi=spread(d,draws=1000);s.append(f'{np.mean(np.concatenate(d)):+.1f} [{lo:+.1f},{hi:+.1f}]')
            print(m,'|',x,'-',y,':',' | '.join(s))
    for _,i in O:print(i)
