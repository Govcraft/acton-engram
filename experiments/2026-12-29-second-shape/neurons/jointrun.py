import json,pickle,numpy as np,multiprocessing as mp,os
from fair import rows
from learn import fit,spread
from proto import fill
from gate import cue,soft,gate
def split(n):
    D=pickle.load(open(f'/tmp/ll/feats-{n}.pkl','rb'));K=json.load(open(f'/tmp/ll/{n}.kinds')); assert all(len(qs)==sum(k) for (_,qs),k in zip(D,K)),[(len(q),k) for (_,q),k in zip(D,K)]
    return [(tok,qs[:k[0]]) for (tok,qs),k in zip(D,K)],[(tok,qs[k[0]:]) for (tok,qs),k in zip(D,K)]
V={'recipe':None,'meaning':[0],'meaning + words':[0,1],'+ neurons and spread':[0,1,2,3],'+ engram':[0,1,4,5,8],'everything':list(range(9))}
M=('one set of weights','two ways, half each','two ways, cue decides')
def job(a):
    name,use=a;(Q,H),(tq_,th_)=split('joint-tuning'),split('joint-test');A=[q[:2] for _,qs in Q for q in qs];B=[q[:2] for _,qs in H for q in qs];te={'questions':tq_,'hints':th_};R={};info=None
    if use is None: f={M[0]:lambda q:q[2]}
    else:
        w=[1/len(A)]*len(A)+[1/len(B)]*len(B);tq,rq=fit(A,use);th,rh=fit(B,use);tb,_=fit(A+B,use,weight=w);g=gate(np.array([cue(F) for F,_ in A+B]),np.r_[np.ones(len(A)),np.zeros(len(B))],np.array(w)/2);info=(rq.round(2).tolist(),rh.round(2).tolist())
        def mix(q,p):F=q[0][:,use];return p*soft(F@tq)+(1-p)*soft(F@th)
        f={M[0]:lambda q:q[0][:,use]@tb,M[1]:lambda q:mix(q,.5),M[2]:lambda q:mix(q,1/(1+np.exp(-cue(q[0])@g)))}
    for m,v in f.items():
        for k,D in te.items(): R[name,m,k]=[[[100*q[1][o].sum()/q[1].sum() for q in qs for o in [fill(v(q),tok,b)]] for tok,qs in D] for b in(500,200)]
    return R,(name,info)
if __name__=='__main__':
    with mp.Pool(4) as p:
        p.map(rows,['joint-tuning','joint-test'],chunksize=1);O=p.map(job,V.items(),chunksize=1)
    R={k:v for r,_ in O for k,v in r.items()};mean=lambda k,j:np.mean(sum(R[k][j],[]))
    print(f'{"":42}{"questions":>14}{"hints":>14}')
    for n in V:
        for m in M:
            if (n,m,'hints') in R: print(f'{n+": "+m:42}',' '.join(f'{mean((n,m,k),j):6.1f}' for k in('questions','hints') for j in(0,1)))
    for _,i in O: print(i)
    e='everything';w='meaning + words'
    for x,y in(((e,M[0]),(w,M[0])),((e,M[1]),(w,M[1])),((e,M[2]),(w,M[2])),((e,M[2]),('recipe',M[0])),((e,M[2]),('+ engram',M[2]))):
        s=[]
        for k in('questions','hints'):
            for j in(0,1):
                d=[np.subtract(a,b) for a,b in zip(R[(*x,k)][j],R[(*y,k)][j])];lo,hi=spread(d,draws=1500);s.append(f'{np.mean(np.concatenate(d)):+.1f} [{lo:+.1f},{hi:+.1f}]')
        print(x,'-',y,':',' | '.join(s))
