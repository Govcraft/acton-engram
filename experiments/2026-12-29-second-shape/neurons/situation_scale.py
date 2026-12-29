"""How much should a situation that is like the cue count? Fits its scale, and scores it.

usage: situation_scale.py <associations.jsonl> <work folder> [--server <llama-server> <harrier.gguf> options...]

`written_links.py` judged situations on the scale that had been fitted to
memories. This fits the two numbers of that scale to situations, on
conversations 0 to 2, and scores them on conversations 3 to 9.
Everything else is as it was there. Embeddings are kept in the work folder.

The run of 2026-12-29 called "slope 1, middle 0" "the old scale", because its
author had misread which one the earlier script used. The numbers are the same.
"""
import sys,collections,pickle,numpy as np
from scipy.optimize import minimize
import written_links as W
L,first,SHARE=W.L,W.first,W.SHARE
OWN=(1.106,4.184)
sig=lambda x:1/(1+np.exp(-x))
def cued(by,memories,kind,vec,stem,prompt):
    """For every cue: its memory, what is needed, how each trace stands and how each situation does."""
    for g,(E,cues) in enumerate(memories):
        A,texts=[],[]
        for e,(gist,details) in enumerate(E):
            for place,t,is_gist in [(-1,gist,1),*((p,t,0) for p,t in details)]:A.append((e,W.tokens[t],place,is_gist));texts.append(t)
        A=np.array(A);rarity=first.rare_stems([stem[t] for t in texts]);X=np.array([vec[t] for t in texts]);K=first.keywords([stem[t] for t in texts],rarity)
        own=[(i,t,w) for i,m in enumerate(texts) if not A[i,3] for t,w in by.get(m,[])]
        at=np.array([i for i,_,_ in own]);w=np.array([w for *_,w in own],float)/5;M=np.array([vec[t] for _,t,_ in own])
        for cue,need in cues[kind]:
            c=vec[prompt+cue];z=L.stand((1-SHARE)*(X@c)+SHARE*(K@first.keywords([stem[cue]],rarity)[0]))
            a=M@c;t=np.sort(a)[-50:];yield g,A,need,z,at,w,(a-t.mean())/(t.std()+1e-9)
def reasons(scale,at,w,za,n):
    """How likely each trace is to stay asleep, going by its situations alone."""
    s,m,power,k=scale;return np.exp(np.bincount(at,np.log1p(-np.minimum(k*w**power*sig(s*(za-m)),1-1e-12)),n))
def fitted(rows):
    """The scale under which what was needed is likeliest. Each kind of cue counts for half."""
    def cost(x,power=1,k=1):
        total=0
        for kind in rows:
            of=0
            for _,A,need,z,at,w,za in kind:
                P=1-(1-sig(OWN[0]*(z-OWN[1])))*reasons((np.exp(x[0]),x[1],power,k),at,w,za,len(z))
                d=A[:,3]==0;y=np.isin(A[d,2],list(need));p=np.clip(P[d],1e-9,1-1e-9);of-=np.log(np.where(y,p,1-p)).sum()
            total+=of/len(kind)
        return total
    best=min((minimize(cost,x,method='Nelder-Mead',options={'xatol':1e-3,'fatol':1e-4}) for x in((0.,0.),(0.,4.),(-1.,8.))),key=lambda r:r.fun)
    return (float(np.exp(best.x[0])),float(best.x[1]),1,1),best.fun,cost((0.,0.)),cost((0.,99.))
def score(rows,scales):
    S,any_=(collections.defaultdict(lambda:{500:[],200:[]}) for _ in range(2));group=[]
    for g,A,need,z,at,w,za in rows:
        group.append(g);p=sig(OWN[0]*(z-OWN[1]));same=.25*(A[:,0][:,None]==A[:,0][None,:]);np.fill_diagonal(same,0);kept=np.minimum(1,.5/np.maximum(same.sum(1),1e-9))
        def spread(p):return 1-(1-p)*np.exp(np.log1p(-np.minimum(p[:,None]*same*kept[:,None],1-1e-12)).sum(0))
        for name,scale in{'nothing written':None,**scales}.items():
            r=1. if scale is None else reasons(scale,at,w,za,len(z))
            ways={'no links':1-(1-p)*r,'equal links':spread(1-(1-p)*r)}
            if scale is not None:ways['equal links, situations after']=1-(1-spread(p))*r
            for way,P in ways.items():
                for b in(500,200):
                    x=L.filled(P,A,b,need);key=f'{way}, {name}';S[key][b].append(x);any_[key][b].append(x>0)
    return S,any_,np.array(group)
if __name__=='__main__':
    both={s:W.written(s) for s in(False,True)};memories=W.joint();prompt=next(m for m in first.models.MODELS if m.name=='harrier-0.6b').query_prompts['memory']
    stored=sorted({t for E,_ in memories for gist,d in E for t in(gist,*(t for _,t in d))});cues=sorted({q for _,C in memories for k in C.values() for q,_ in k});phrases=sorted({t for v in both[False][0].values() for t,_ in v})
    kept=W.W/'situation-embeddings.pkl'
    if kept.exists():vec,W.tokens=pickle.loads(kept.read_bytes())
    else:vec,W.tokens=W.embedded([*stored,*(prompt+q for q in cues),*phrases],stored,prompt);kept.write_bytes(pickle.dumps((vec,W.tokens)))
    stem=dict(zip([*stored,*cues],first.stemmed([*stored,*cues])));print(len(phrases),'situations,',len(stored),'texts,',len(cues),'cues')
    rows={(s,part,kind):list(cued(by,some,kind,vec,stem,prompt)) for s,(by,_) in both.items() for part,some in(('0 to 2',memories[:3]),('3 to 9',memories[3:])) for kind in('questions','hints')}
    fit,now,before,nothing=fitted([rows[False,'0 to 2',k] for k in('questions','hints')])
    print(f'fitted on conversations 0 to 2: slope {fit[0]:.3f}, middle {fit[1]:.3f}; cost {now:.3f}, at slope 1 and middle 0 {before:.3f}, with nothing written {nothing:.3f}')
    scales={'slope 1, middle 0':(1,0,1,1),"the traces' scale":(*OWN,1,1),'fitted':fit,'fitted, all weights equal':(*fit[:2],0,.6),'fitted, weights squared':(*fit[:2],2,1)}
    for m in(1,2,3):scales[f'slope 1.106, middle {m}']=(OWN[0],m,1,1)
    for (s,part,kind),r in rows.items():W.table(f"{'SHUFFLED' if s else 'AS WRITTEN'}, conversations {part}, {kind}",*score(r,scales))
