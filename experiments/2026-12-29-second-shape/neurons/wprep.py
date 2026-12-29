import json,pickle,numpy as np,multiprocessing as mp
from wild import people,V
from neuro import words,gen,Words
TX=json.load(open('/tmp/ll/texts/wildchat-tuning.json'))
def init(): global WV; WV=Words()
def prep(steps):
    """Keyword neurons for one person: every candidate detail's keywords, and what each cue wakes. No policy involved."""
    import collections
    rows=[x[2] for s in steps for x in s[2]+s[3]]; g=[s[4][1] for s in steps if s[4]]; cues=[s[1] for s in steps if s[1] is not None]
    tw={r:[w for w in words(TX[r]) if gen(w)>=2] for r in {*rows,*g,*cues}}
    voc=sorted({w for x in tw.values() for w in x}); ix={w:i for i,w in enumerate(voc)}
    if not voc: return None
    E=WV(voc).astype('f4'); imp=np.array([gen(w) for w in voc])
    K={r:(np.array([ix[w] for w in c],int),np.array([f*2.2/(f+1.2) for f in c.values()])) for r,x in tw.items() for c in [collections.Counter(x)]}
    A={}
    for c in set(cues):
        k=K[c][0]; k=k[np.argsort(-imp[k],kind='stable')[:64]]          # a pasted page wakes its 64 rarest words
        S=(np.clip((E[k]@E.T-.6)/.4,0,1)*(imp[k][:,None]/8)).max(0) if len(k) else np.zeros(len(voc)); i=np.flatnonzero(S); A[c]=(i,S[i])
    return steps,len(voc),K,A
if __name__=='__main__':
    P=people(); P=[p for p in P if sum(len(s[2])+len(s[3]) for s in p)<=600]
    with mp.Pool(4,init) as pool: R=pool.map(prep,sorted(P,key=len,reverse=True),chunksize=1)
    R=[r for r in R if r]; pickle.dump(R,open('/tmp/ll/wprep.pkl','wb')); print(len(R),'people')
