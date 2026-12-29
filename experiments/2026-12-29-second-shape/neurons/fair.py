import sys,os,pickle,numpy as np,multiprocessing as mp
from neuro2 import feats
from neuro import build,Words
from proto import fill,rrf
from learn import fit,spread
def rows(n):
    f=f'/tmp/ll/feats-{n}.pkl'
    if not os.path.exists(f):
        D=build(n,Words()); pickle.dump([(m['tok'],[(*feats(m,q),rrf(q[0],q[2])) for q in m['qs']]) for m in D],open(f,'wb'))
    return n
def score(tok,q,th,use,b):
    o=fill(q[2] if th is None else q[0][:,use]@th,tok,b); return q[1][o].sum()/q[1].sum()
V={'meaning':[0],'meaning + words':[0,1],'+ neurons, no spread':[0,1,2],'+ neurons and spread':[0,1,2,3],'words + engram, no neurons':[0,1,4,5,8],'everything, no spread':[0,1,2,4,5,6,7,8],'everything':list(range(9))}
def job(a):
    name,tr,w,te,b=a
    if name=='recipe': th=None;use=None
    else: use=V[name]; th,_=fit(tr,use,weight=w)
    return name,{k:[[[score(tok,q,th,use,x) for x in b] for q in qs] for tok,qs in g] for k,g in te.items()}
if __name__=='__main__':
    with mp.Pool(3) as p: p.map(rows,['locomo-tuning','locomo-test','plus'])
    L=lambda n:pickle.load(open(f'/tmp/ll/feats-{n}.pkl','rb'))
    lt,le,pl=L('locomo-tuning'),L('locomo-test'),L('plus')
    # LoCoMo-Plus hint i sits in LoCoMo conversation i%10; 0-2 are for tuning, 3-9 are scored.
    cut=lambda q:(q[0],q[1])
    A=[cut(q) for _,qs in lt for q in qs]; H=[cut(q) for i,(_,qs) in enumerate(pl) if i%10<3 for q in qs]
    te={'questions':le,'hints':[x for i,x in enumerate(pl) if i%10>=3]}
    print(len(A),'questions and',len(H),'hints to learn from;',sum(len(q) for _,q in le),'questions and',len(te['hints']),'hints scored, no conversation shared')
    for title,tr,w in(('questions only',A,None),('questions and hints, same weight for each kind',A+H,[1/len(A)]*len(A)+[1/len(H)]*len(H))):
        with mp.Pool(4) as p: R=dict(p.map(job,[(n,tr,w,te,(500,200)) for n in ['recipe',*V]],chunksize=1))
        def flat(n,k,j):
            g=[[] for _ in range(7)]
            for i,qs in enumerate(R[n][k]): g[i%7].extend(q[j] for q in qs)
            return g
        print('\nlearned from',title); print(f'{"":28}{"questions 500 200":>22}{"hints 500 200":>20}')
        for n in R: print(f'{n:28}',*(f'{100*np.mean(sum(flat(n,k,j),[])):9.1f}' for k in te for j in(0,1)))
        for x,y in(('everything','recipe'),('everything','meaning + words'),('words + engram, no neurons','meaning + words'),('everything','words + engram, no neurons'),('everything','everything, no spread'),('+ neurons and spread','meaning + words')):
            s=[]
            for k in te:
                for j in(0,1):
                    d=[np.subtract(a,b)*100 for a,b in zip(flat(x,k,j),flat(y,k,j))]; lo,hi=spread(d); s.append(f'{np.mean(np.concatenate(d)):+5.1f} [{lo:+.1f},{hi:+.1f}]')
            print(f'  {x} - {y}:',' | '.join(s),flush=True)
