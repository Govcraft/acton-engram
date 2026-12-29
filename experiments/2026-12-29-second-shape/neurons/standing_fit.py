import sys,numpy as np
sys.path.insert(0,'/home/user/engram/experiments/2026-12-28-associations')
import associations as a, pathlib; models=a.models
W=pathlib.Path('/tmp/assoc')
def stand(x,most=50,usual=.588,spread=.024):
    x=np.asarray(x,float);k=min(most,len(x));t=np.sort(x)[-k:];lack=1-k/most
    m=t.mean();s=t.std();m=(1-lack)*m+lack*usual;s=max((1-lack)*s+lack*spread,spread*.1)
    return (x-m)/s
def fit(name):
    ls=(W/f'{name}.events').read_text().splitlines();L=int(ls[0].split()[1]);V=np.memmap(W/f'{name}.vectors','<f4','r').reshape(-1,L)
    A=[];N=[];ph={};cue=None;want=set();pend={}
    def close():
        if cue is not None and ph:
            p=list(ph);A.append(stand(V[[ph[q] for q in p]]@V[cue]));N.append(np.array([q in want for q in p]))
        ph.update(pend)
    for l in [*ls[1:],'U 0']:
        k,*r=l.split()
        if k in 'UMSQ':
            close();cue,want,pend=int(r[-1]) if k in 'MQ' else None,set(),{};asked=k=='Q'
            if k=='U':ph={}
        elif k in 'NF':
            if not asked:pend[int(r[0])]=int(r[2])
            if k=='N':want.add(int(r[0]))
    return models.fit(np.concatenate(A),np.concatenate(N))
U,S=map(float,sys.argv[2:4]);stand.__defaults__=(50,U,S);print(sys.argv[1],fit(sys.argv[1]))
