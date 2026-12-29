import json,re,pickle,sys
from proto import *
typed=pickle.load(open('/tmp/ll/texts/typed.pkl','rb')); N=max(typed.values())*1.15
W=re.compile(r"[a-z0-9][a-z0-9'’-]*")
def gen(w): return math.log(N/(typed.get(w,0)+1))
class Words:
    def __init__(s,which='potion'):
        s.v={}
        from huggingface_hub import snapshot_download; from model2vec import StaticModel
        s.m=StaticModel.from_pretrained(snapshot_download('minishlab/potion-base-8M',revision='bf8b056651a2c21b8d2565580b8569da283cab23'))
    def __call__(s,ws):
        new=[w for w in ws if w not in s.v]
        if new:
            E=s.m.encode(new); E=E/(np.linalg.norm(E,axis=1,keepdims=True)+1e-9)
            s.v.update(zip(new,E))
        return np.array([s.v[w] for w in ws])
def words(t): return [w.strip("'’-") for w in W.findall(t.lower()) if len(w)>1]
def build(name,wv,least=2.0):
    texts=json.load(open(f'/tmp/ll/texts/{name}.json')); D=load(name)
    tw=[[w for w in words(t) if gen(w)>=least] for t in texts]
    if name[:4] in('loco','plus'): pass
    raw=open(f'/tmp/assoc/{name}.events').read().splitlines()
    # cue rows in order, only those with needs
    cues=[];cur=None
    for l in raw[1:]:
        k,*r=l.split()
        if k=='Q': cur=int(r[-1]);
        elif k=='N' and cur is not None: cues.append(cur);cur=None
    it=iter(cues)
    for m in D:
        rows=list(m['row'])+list(m['gist']); n=len(m['row'])
        df=collections.Counter(w for r in m['row'] for w in set(tw[r])); voc=sorted({w for r in rows for w in tw[r]}); ix={w:i for i,w in enumerate(voc)}
        E=wv(voc); own=np.array([math.log(1+(n-df[w]+.5)/(df[w]+.5)) for w in voc]); imp=np.array([gen(w) for w in voc]); 
        X=np.zeros((len(rows),len(voc)),'f4'); avg=np.mean([len(tw[r]) for r in rows])
        for i,r in enumerate(rows):
            for w,f in collections.Counter(tw[r]).items(): X[i,ix[w]]=f*2.2/(f+1.2*(.25+.75*len(tw[r])/avg))
        m.update(voc=voc,E=E,own=own,imp=imp,X=X,n=n)
        eng=np.r_[m['eng'],np.arange(len(m['gist']))]
        U=np.zeros((len(m['gist']),len(voc)),'f4'); np.maximum.at(U,eng,(X>0).astype('f4')); m['U']=U
        qs=[]
        for q in m['qs']:
            c=list(dict.fromkeys(tw[next(it)])); C=wv(c)@E.T if c else np.zeros((1,len(voc)))
            ci=np.array([gen(w) for w in c]) if c else np.zeros(1)
            qs.append((*q,C,ci))
        m['qs']=qs
    return D
def ev2(data,f,budgets):
    R=[[] for b in budgets]
    for m in data:
        for q in m['qs']:
            v=f(m,q)
            for r,b in zip(R,budgets):
                o=fill(v,m['tok'],b); r.append(q[3][o].sum()/q[3].sum())
    return [100*np.mean(r) for r in R]
def mk(kw=0,theta=.5,neu=0,hop=0,imp='own',a=.5,b=.5,power=1,agg='max'):
    def f(m,q):
        d,g,w,need,C,ci=q; n=m['n']
        z=zt(np.concatenate([d,g])); 
        if neu:
            S=np.clip((C-theta)/(1-theta),0,1)**power          # each cue word wakes the keywords near it
            A=(S*(ci[:,None]/8)).max(0)
            I={'own':m['own'],'gen':m['imp'],'both':np.sqrt(m['own']*m['imp'])}[imp]
            if hop:
                U=m['U']*I; U=U/(np.linalg.norm(U,axis=1,keepdims=True)+1e-9)
                e=U@(A*I)/ (np.linalg.norm(A*I)+1e-9); e=np.where(e>=np.sort(e)[-10:][0],e,0); H=U.T@e
                A=A+hop*H/(H.max()+1e-9)*A.max()
            z=z+neu*(m['X']@(A*I))
        v=z[:n]+kw*w; zg=z[n:]
        if a or b:
            mx=zg.copy();np.maximum.at(mx,m['eng'],v); v=v+a*mx[m['eng']]+b*sib(m,v,'mean',zg)
        return v
    return f
def show(S,V):
    print(f'{"":34}',*(f'{n[-13:]:>15}' for n in S))
    for k,f in V.items(): print(f'{k:34}',*('  '+' '.join(f'{x:6.1f}' for x in ev2(d,f,b)) for d,b in S.values()),flush=True)
if __name__=='__main__':
    wv=Words(); S={n:(build(n,wv),b) for n,b in(('locomo-tuning',(500,200)),('plus',(500,200)),('stories-related',(60,30)),('stories-unrelated',(60,30)))}
    e=wv(['restaurant','dinner','thai','peanuts','flight','airport','laptop','computer','book','allergic']); print(np.round(e@e.T,2))
    V={'keywords, no engram':mk(.2,a=0,b=0),'keywords+engram':mk(.2)}
    for th in(.4,.6,.8): 
        for x in(.1,.2): V[f'neurons th{th} x{x}, no engram']=mk(neu=x,theta=th,a=0,b=0)
    for x in(.1,.2): V[f'neurons th.6 x{x} + engram']=mk(neu=x,theta=.6)
    for h in(.2,.5): V[f'neurons th.6 x.2 hop{h}']=mk(neu=.2,theta=.6,hop=h,a=0,b=0); V[f'  + engram']=mk(neu=.2,theta=.6,hop=h) ; V[f'neurons + engram hop{h}']=V.pop('  + engram')
    V['neurons imp gen']=mk(neu=.1,theta=.6,imp='gen'); V['neurons imp both']=mk(neu=.15,theta=.6,imp='both')
    show(S,V)
