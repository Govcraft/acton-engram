"""Associations a model wrote, as weighted links from a cue to a detail, under the crate's own rule.

usage: written_links.py <associations.jsonl> <work folder> [--server <llama-server> <harrier.gguf> [its options]]

Each written phrase is a neuron that is linked to its message with the weight the model gave. A cue
wakes the phrases by how they stand among all phrases of that memory, and what wakes is passed on
and added up as in weighted_links.py. The shuffled run keeps every count and weight, and gives each
phrase another message's words. Only the gain over the shuffled run counts as knowledge.

The memories are LoCoMo's ten conversations, each with every hint of LoCoMo-Plus that belongs to it.
Conversations 0 to 2 are for choosing settings and 3 to 9 for checking them. All have been used before.
It prints only numbers, so it can run where the associations are.
"""
import sys,json,math,http.client,collections,numpy as np
from pathlib import Path
HERE=Path(__file__).resolve().parent;sys.path[:0]=[str(HERE.parent),str(HERE.parents[1]/'2026-12-28-associations')]
import associate,associations as first
path,W=sys.argv[1],Path(sys.argv[2]);rest=sys.argv[3:];sys.argv=['x','x','.51','.0255']
import weighted_links as L
SHARE=.15
def written(shuffled):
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
def told(p,passed):   # own waking and what is passed on, as reasons that add up
    return 1-(1-p)*np.exp(np.log1p(-np.minimum(passed,1-1e-12)))
def joint():
    """Each conversation's engrams as (gist, [(place, text)]), with the hints planted, and both kinds of cue."""
    raw,plus=first.locomo_data(W);talks=[first.models.read_conversation(s['conversation']) for s in raw]
    ask=[(s.group,s.cue,set(np.flatnonzero(s.needed).tolist())) for s in first.models.locomo_searches(raw)];hints=list(first.models.plus_searches(plus,raw));out=[]
    for c,talk in enumerate(talks):
        E=[(first.opening(first.said(talk.texts[e[0]])),[(p,talk.texts[p]) for p in e]) for e in first.engrams_of(talk)];seen={};H=[]
        for h in hints[c::len(talks)]:
            t=[h.memories[p] for p in np.flatnonzero(h.needed)];new=[(seen.setdefault(x,100000+len(seen)),x) for x in dict.fromkeys(t) if x not in seen]
            if new:E.append((first.opening(first.said(t[0])),new))
            H.append((h.cue,{seen[x] for x in t}))
        out.append((E,{'questions':[(q,n) for g,q,n in ask if g==c and n],'hints':H}))
    return out
def embedded(texts,counted,prompt):
    """The vector of every text, and the tokens of the counted ones."""
    if '--server' not in rest:
        h=first.Harrier(W);return dict(zip(texts,h.embed(texts))),{t:max(1,h.tokens(t)) for t in counted}
    with first.models.Server(rest[1],Path(rest[2]),'last',8199,['-b','2048','-ub','2048',*rest[3:]]) as server:
        line=http.client.HTTPConnection(server.url.removeprefix('http://'),timeout=60);tokens={}
        for t in counted:
            line.request('POST','/tokenize',json.dumps({'content':t,'add_special':False}),{'Content-Type':'application/json'});tokens[t]=max(1,len(json.loads(line.getresponse().read())['tokens']))
        texts=sorted(texts,key=len);return {t:v for i in range(0,len(texts),1024) for t,v in zip(texts[i:i+1024],server.embed(texts[i:i+1024]))},tokens
W5=lambda w:w/5
V={'nothing written':None,'written, all equal':lambda w:np.full(len(w),.6),'written, by weight':W5,'written, by weight squared':lambda w:(w/5)**2}
def score(by,memories,kind,vec,tokens,stem,prompt):
    S,any_=(collections.defaultdict(lambda:{500:[],200:[]}) for _ in range(2));group=[]
    for g,(E,cues) in enumerate(memories):
        A,texts=[],[]
        for e,(gist,details) in enumerate(E):
            for place,t,is_gist in [(-1,gist,1),*((p,t,0) for p,t in details)]:A.append((e,tokens[t],place,is_gist));texts.append(t)
        A=np.array(A);rarity=first.rare_stems([stem[t] for t in texts]);X=np.array([vec[t] for t in texts]);K=first.keywords([stem[t] for t in texts],rarity)
        own=[(i,t,w) for i,m in enumerate(texts) if not A[i,3] for t,w in by.get(m,[])]
        at=np.array([i for i,_,_ in own]);w=np.array([w for *_,w in own],float);M=np.array([vec[t] for _,t,_ in own])
        same=A[:,0][:,None]==A[:,0][None,:];np.fill_diagonal(same,False)
        links={'no links':lambda z:None,'equal links':lambda z:.25*same,'neuron links':lambda z:(16,.25*same)}
        for cue,need in cues[kind]:
            group.append(g);c=vec[prompt+cue];z=L.stand((1-SHARE)*(X@c)+SHARE*(K@first.keywords([stem[cue]],rarity)[0]))
            a=M@c;t=np.sort(a)[-50:];pa=L.sig((a-t.mean())/(t.std()+1e-9))
            for l,f in links.items():
                p=L.waking(z,f(z),.5)
                for v,h in V.items():
                    for k in((1.,) if h is None else(.5,1.)):
                        P=p if h is None else told(p,1-np.exp(np.bincount(at,np.log1p(-np.minimum(k*h(w)*pa,1-1e-12)),len(p))))
                        for b in(500,200):
                            x=L.filled(P,A,b,need);key=f'{l}, {v}'+('' if h is None else f' x{k}');S[key][b].append(x);any_[key][b].append(x>0)
    return S,any_,np.array(group)
def table(title,S,any_,group):
    n=group.max()+1;draw=np.random.default_rng(0).integers(n,size=(2000,n));count=np.bincount(group,minlength=n)
    print(f'\n{title}: {len(group)} cues, {n} memories; 500 tokens, 200 tokens, then the share of cues that found anything')
    for v in S:
        base=v.split(',')[0]+', nothing written';o=[]
        for D in(S,any_):
            for b in(500,200):
                x=np.array(D[v][b],float);y=np.bincount(group,x-np.array(D[base][b],float),n);lo,hi=np.quantile(100*y[draw].sum(1)/count[draw].sum(1),[.025,.975])
                o.append(f'{100*x.mean():5.1f} ({100*y.sum()/len(x):+.1f} [{lo:+.1f},{hi:+.1f}])')
        print(f'  {v:46}','  '.join(o),flush=True)
if __name__=='__main__':
    both={s:written(s) for s in(False,True)};memories=joint();prompt=next(m for m in first.models.MODELS if m.name=='harrier-0.6b').query_prompts['memory']
    stored=sorted({t for E,_ in memories for gist,d in E for t in(gist,*(t for _,t in d))});cues=sorted({q for _,C in memories for k in C.values() for q,_ in k})
    phrases=sorted({t for v in both[False][0].values() for t,_ in v});vec,tokens=embedded([*stored,*(prompt+q for q in cues),*phrases],stored,prompt);stem=dict(zip([*stored,*cues],first.stemmed([*stored,*cues])))
    by,missing=both[False];print(sum(map(len,by.values())),'associations on',len(by),'messages;',missing,'engrams without any answer;',len(stored),'texts',len(cues),'cues')
    for shuffled,(by,_) in both.items():
        for part,some in(('conversations 0 to 2',memories[:3]),('conversations 3 to 9',memories[3:])):
            for kind in('questions','hints'):table(f"{'SHUFFLED' if shuffled else 'AS WRITTEN'}, {part}, {kind}",*score(by,some,kind,vec,tokens,stem,prompt))
