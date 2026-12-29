"""Can one system serve both kinds of need by letting two ways of waking share the tokens?"""
import pickle,numpy as np,multiprocessing as mp
from learn import fit,spread
from proto import fill
L=lambda n:pickle.load(open(f'/tmp/ll/feats-{n}.pkl','rb'))
if __name__=="__main__": lt,le,pl=L('locomo-tuning'),L('locomo-test'),L('plus')
if __name__=="__main__": A=[q[:2] for _,qs in lt for q in qs];H=[q[:2] for i,(_,qs) in enumerate(pl) if i%10<3 for q in qs]
if __name__=="__main__": te={'questions':le,'hints':[x for i,x in enumerate(pl) if i%10>=3]}
def cue(F): z=np.sort(F[:,0]);w=np.sort(F[:,1]);return np.array([1,z[-1],z[-1]-z[-5],w[-1],w[-1]-w[-5]])
def soft(s): p=np.exp(s-s.max());return p/p.sum()
def gate(X,y,w):
    sd=X.std(0);sd[0]=1;X=X/sd;t=np.zeros(5)
    for _ in range(3000): p=1/(1+np.exp(-X@t));t-=.5*((p-y)*w@X+1e-3*t)
    return t/sd
def job(a):
    name,use=a; w=[1/len(A)]*len(A)+[1/len(H)]*len(H); tq,_=fit(A,use);th,_=fit(H,use);tb,_=fit(A+H,use,weight=w)
    X=np.array([cue(F) for F,_ in A+H]);y=np.r_[np.ones(len(A)),np.zeros(len(H))];g=gate(X,y,np.array(w)/2)
    M={'one set of weights':lambda F:F@tb,'two ways, half each':lambda F:.5*soft(F@tq)+.5*soft(F@th),'two ways, cue decides':lambda F:(lambda p:p*soft(F@tq)+(1-p)*soft(F@th))(1/(1+np.exp(-cue(np.c_[F,np.zeros((len(F),2))] if F.shape[1]<2 else F)@g)))}
    R={}
    for m,f in M.items():
        for k,D in te.items():
            c=[[[],[]] for _ in range(7)]
            for i,(tok,qs) in enumerate(D):
                for q in qs:
                    v=f(q[0][:,use])
                    for j,b in enumerate((500,200)): o=fill(v,tok,b);c[i%7][j].append(100*q[1][o].sum()/q[1].sum())
            R[name,m,k]=c
    acc=[np.mean([(cue(q[0])@g>0)==(k=='questions') for _,qs in D for q in qs]) for k,D in te.items()]
    return R,(name,acc)
if __name__=='__main__':
    V={'meaning + words':[0,1],'+ engram':[0,1,4,5,8],'everything':list(range(9))}
    with mp.Pool(3) as p: O=p.map(job,V.items(),chunksize=1)
    R={k:v for r,_ in O for k,v in r.items()}
    print(f'{"":42}{"questions":>14}{"hints":>14}{"mean of four":>14}')
    for n in V:
        for m in('one set of weights','two ways, half each','two ways, cue decides'):
            x=[np.mean(sum((g[j] for g in R[n,m,k]),[])) for k in te for j in(0,1)];print(f'{n+": "+m:42}',' '.join(f'{v:6.1f}' for v in x),f'{np.mean(x):9.1f}')
    print('gate right on scored questions, hints:',[(n,[round(float(v),2) for v in a]) for _,(n,a) in O])
    for x,y in((('everything','two ways, half each'),('meaning + words','one set of weights')),(('everything','two ways, cue decides'),('meaning + words','two ways, cue decides')),(('everything','two ways, half each'),('meaning + words','two ways, half each')),(('+ engram','two ways, half each'),('meaning + words','two ways, half each'))):
        s=[]
        for k in te:
            for j in(0,1):
                d=[np.subtract(a[j],b[j]) for a,b in zip(R[(*x,k)],R[(*y,k)])];lo,hi=spread(d);s.append(f'{np.mean(np.concatenate(d)):+.1f} [{lo:+.1f},{hi:+.1f}]')
        print(x,'-',y,':',' | '.join(s))
