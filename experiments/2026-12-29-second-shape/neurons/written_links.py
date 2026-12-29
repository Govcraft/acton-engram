"""Associations a model wrote, as weighted links from a cue to a detail, under the crate's own rule.

usage: written_links.py <associations.jsonl> <joint-tuning or joint-test> [--shuffled]

Each written phrase is a neuron that is linked to its message with the weight the model gave. A cue
wakes the phrases by how they stand among all phrases of that memory, and what wakes is passed on
and added up as in weighted_links.py. Shuffled keeps every count and weight, and gives each phrase
another message's words. Only the gain over the shuffled run counts as knowledge.
"""
import sys,json,collections,numpy as np
from pathlib import Path
path,part=sys.argv[1:3];shuffled='--shuffled' in sys.argv;W=Path('/tmp/assoc');sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
sys.argv=['x',f'{W}/{part}-words0.15-questions','.51','.0255']
import weighted_links as L
def written():
    import associate
    got={r['key']:r for r in map(json.loads,open(path))};by=collections.defaultdict(dict);missing=0
    for ms in associate.engrams(W):
        r=got.get(associate.key(ms))
        if r is None:missing+=1;continue
        for a in r['associations']:
            t=a['matters_when'].strip()
            if t and 1<=a['message']<=len(ms):by[ms[a['message']-1]][t]=a['weight']
    by={m:list(d.items()) for m,d in by.items()}
    if shuffled:
        t=[t for v in by.values() for t,_ in v];np.random.default_rng(0).shuffle(t);t=iter(t);by={m:[(next(t),w) for _,w in v] for m,v in by.items()}
    return by,missing
def embed(texts):
    import associations as first
    h=first.Harrier(W);return dict(zip(texts,h.embed(texts)))
def told(p,passed):   # own waking and what is passed on, as reasons that add up
    return 1-(1-p)*np.exp(np.log1p(-np.minimum(passed,1-1e-12)))
by,missing=written();texts=sorted({t for v in by.values() for t,_ in v});vec=embed(texts)
print(part,'shuffled' if shuffled else 'as written',sum(map(len,by.values())),'associations on',len(by),'messages;',missing,'engrams without any answer')
T=json.load(open(f'/tmp/ll/texts/{part}.json'))
def rows(kind):
    """Each memory's details as rows of T, and its cues' meaning, in the order of weighted_links.memories()."""
    ls=open(f'{W}/{part}-{kind}.events').read().splitlines()[1:];V=np.memmap(f'{W}/{part}-{kind}.vectors','<f4','r').reshape(-1,1024);d,q=[],[]
    for l in [*ls,'U']:
        k,*r=l.split()
        if k=='U':
            if d and q:yield d,[V[c] for c,n in q if n]
            d,q=[],[]
        elif k=='G':d.append(None)
        elif k=='F':d.append(int(r[2]))
        elif k=='Q':q.append([int(r[-1]),0])
        elif k=='N' and q:q[-1][1]+=1
W5=lambda w:w/5
V={'nothing written':None,'written, all equal':lambda w:np.full(len(w),.6),'written, by weight':W5,'written, by weight squared':lambda w:(w/5)**2}
for kind in('questions','hints'):
    L.name=f'{W}/{part}-words0.15-{kind}';S=collections.defaultdict(lambda:{500:[],200:[]});any_=collections.defaultdict(lambda:{500:[],200:[]});group=[]
    for g,((A,X,qs),(d,cues)) in enumerate(zip(L.memories(),rows(kind),strict=True)):
        assert len(d)==len(A) and len(cues)==len(qs)
        own=[(i,t,w) for i,r in enumerate(d) if r is not None for t,w in by.get(T[r],[])]
        at=np.array([i for i,_,_ in own]);w=np.array([w for *_,w in own],float);M=np.array([vec[t] for _,t,_ in own])
        R=L.related(A,X);same=A[:,0][:,None]==A[:,0][None,:];np.fill_diagonal(same,False)
        links={'no links':None,'equal links':lambda z:.25*same,'threshold links':lambda z:.5*L.STEP(2*(z-1))[None,:]*same}
        for (z,need),c in zip(qs,cues):
            group.append(g);a=M@c;t=np.sort(a)[-50:];pa=L.sig((a-t.mean())/t.std())
            for l,f in links.items():
                p=L.waking(z,None if f is None else f(z),.5)
                for v,h in V.items():
                    for k in((1.,) if h is None else(.5,1.)):
                        P=p if h is None else told(p,1-np.exp(np.bincount(at,np.log1p(-np.minimum(k*h(w)*pa,1-1e-12)),len(p))))
                        for b in(500,200):
                            x=L.filled(P,A,b,need);key=f'{l}, {v}'+('' if h is None else f' x{k}');S[key][b].append(x);any_[key][b].append(x>0)
    group=np.array(group);n=group.max()+1;draw=np.random.default_rng(0).integers(n,size=(2000,n));count=np.bincount(group,minlength=n)
    print(f'\n{kind}: {len(group)} cues, {n} memories; 500 tokens, 200 tokens, then the share of cues that found anything')
    for v in S:
        base=v.split(',')[0]+', nothing written';o=[]
        for D in(S,any_):
            for b in(500,200):
                x=np.array(D[v][b],float);y=np.bincount(group,x-np.array(D[base][b],float),n);lo,hi=np.quantile(100*y[draw].sum(1)/count[draw].sum(1),[.025,.975])
                o.append(f'{100*x.mean():5.1f} ({100*y.sum()/len(x):+.1f} [{lo:+.1f},{hi:+.1f}])')
        print(f'  {v:46}','  '.join(o),flush=True)
