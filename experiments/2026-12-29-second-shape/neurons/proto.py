import sys,math,collections,numpy as np
def load(name):
    ls=open(f'/tmp/assoc/{name}.events').read().splitlines(); d=int(ls[0].split()[1])
    V=np.memmap(f'/tmp/assoc/{name}.vectors','<f4','r').reshape(-1,d)
    T=[l.split() for l in open(f'/tmp/assoc/{name}.terms').read().split('\n')[:-1]]
    out=[];M=None
    for l in ls[1:]:
        k,*r=l.split()
        if k=='U': M=dict(tok=[],row=[],eng=[],place=[],gist=[],gtok=[],q=[]); out.append(M); g=-1; 
        elif k=='G': M['gist'].append(int(r[1])); M['gtok'].append(int(r[0]))
        elif k=='F': M['place'].append(int(r[0]));M['tok'].append(int(r[1]));M['row'].append(int(r[2]));M['eng'].append(len(M['gist'])-1)
        elif k=='Q': M['q'].append([int(r[-1]),set()])
        elif k=='N': M['q'][-1][1].add(int(r[0]))
    res=[]
    for m in out:
        q=[x for x in m['q'] if x[1]]
        if not q: continue
        for k in('tok','row','eng','place','gist'): m[k]=np.array(m[k])
        D=np.array(V[m['row']]);G=np.array(V[m['gist']])
        df=collections.Counter(s for r in m['row'] for s in set(T[r])); n=len(m['row']); avg=np.mean([len(T[r]) for r in m['row']])
        voc={s:i for i,s in enumerate(df)}; W=np.zeros((n,len(voc)),'f4')
        for i,r in enumerate(m['row']):
            c=collections.Counter(T[r]); L=len(T[r])
            for s,f in c.items(): W[i,voc[s]]=math.log(1+(n-df[s]+.5)/(df[s]+.5))*f*2.2/(f+1.2*(.25+.75*L/avg))
        qs=[]
        for row,need in q:
            v=np.zeros(len(voc),'f4')
            for s in set(T[row]):
                if s in voc: v[voc[s]]=1
            qs.append((D@V[row],G@V[row],W@v,np.array([p in need for p in m['place']])))
        m['qs']=qs; res.append(m)
    return res
def zt(s,n=50):
    t=np.sort(s)[-n:]; return (s-t.mean())/(t.std()+1e-6)
def fill(score,tok,b):
    o=[];left=b
    for i in np.argsort(-score,kind='stable'):
        if tok[i]<=left: o.append(i);left-=tok[i]
        if left<5: break
    return o
def ev(data,f,budgets):
    r=[]
    for b in budgets:
        x=[]
        for m in data:
            for q in m['qs']:
                o=fill(f(m,*q[:3]),m['tok'],b); x.append(q[3][o].sum()/q[3].sum())
        r.append(100*np.mean(x))
    return r
def rrf(a,b):
    s=np.zeros(len(a))
    for x,pos in((a,False),(b,True)):
        o=np.argsort(-x,kind='stable')[:20]
        for k,i in enumerate(o):
            if not pos or x[i]>0: s[i]+=1/(61+k)
    return s
def sib(m,v,how,g=None):
    e=m['eng'];n=len(m['gist'])
    if how=='max':
        o=np.full(n,-9.);np.maximum.at(o,e,v)
        if g is not None:o=np.maximum(o,g)
        return o[e]
    s=np.bincount(e,v,n);c=np.bincount(e,minlength=n).astype(float)
    if g is not None:s+=g;c+=1
    return (s/c)[e]
def zz(m,d,g,w,kw):
    a=np.concatenate([d,g]); z=zt(a); zd,zg=z[:len(d)],z[len(d):]
    return zd+(kw*w/(np.sort(w)[-50:].std()+1e-6) if kw else 0),zg
F={'plain':lambda m,d,g,w:d,'recipe':lambda m,d,g,w:rrf(d,w)}
for kw in(0,.25,.5,1): F[f'kw{kw}']=lambda m,d,g,w,kw=kw:zz(m,d,g,w,kw)[0]
for kw in(0,.5):
  for how in('max','mean'):
    for lam in(.1,.25,.5,1):
      def f(m,d,g,w,kw=kw,how=how,lam=lam):
          z,zg=zz(m,d,g,w,kw); return z+lam*sib(m,z,how,zg)
      F[f'kw{kw}+{how}{lam}']=f
if __name__=='__main__':
    S={n:(load(n),b) for n,b in(('locomo-tuning',(500,200)),('locomo-test',(500,200)),('plus',(500,200)),('stories-related',(60,30)),('stories-unrelated',(60,30)))}
    print(f'{"":16}',*(f'{n:>17}' for n in S))
    for k,f in F.items(): print(f'{k:16}',*('   '+' '.join(f'{x:6.1f}' for x in ev(d,f,b)) for d,b in S.values()),flush=True)
