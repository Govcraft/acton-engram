"""One memory per conversation: its details, every hint planted in it, and both kinds of need asked of it."""
import json,numpy as np,collections
A='/tmp/assoc/';T='/tmp/ll/texts/'
names=['plus','locomo-tuning','locomo-test'];off={};vec=[];terms=[];texts=[];n=0;d=None
for x in names:
    ev=open(A+x+'.events').read().splitlines();d=int(ev[0].split()[1]);v=np.fromfile(A+x+'.vectors','<f4').reshape(-1,d);t=json.load(open(T+x+'.json'));s=open(A+x+'.terms').read().split('\n')[:-1]
    assert len(v)==len(t)==len(s); off[x]=n;n+=len(v);vec.append(v);texts+=t;terms+=s
def split(x):
    M=[]
    for l in open(A+x+'.events').read().splitlines()[1:]:
        k,*r=l.split()
        if k=='U':M.append([])
        else:M[-1].append((k,r))
    return M
plus=split('plus');loc=[('locomo-tuning',m) for m in split('locomo-tuning')]+[('locomo-test',m) for m in split('locomo-test')]
head=open(A+'plus.events').readline()
for name,cs in(('joint-tuning',range(3)),('joint-test',range(3,10))):
    out=[head.rstrip()];kinds=[]
    for c in cs:
        out.append(f'U {c}');x,m=loc[c];o=off[x]
        base=[(k,r) for k,r in m if k in'GF'];ask=[(k,r) for k,r in m if k in'QN'];out+=[' '.join([k,*r[:-1],str(int(r[-1])+o)]) for k,r in base]
        seen={};hints=[]
        for i in range(c,len(plus),10):
            p=plus[i];g=max(j for j,(k,_) in enumerate(p) if k=='G');need=[];new=[]
            for k,r in p[g+1:]:
                if k!='F':continue
                t=texts[int(r[2])]
                if t not in seen: seen[t]=100000+len(seen);new.append(f'F {seen[t]} {r[1]} {r[2]}'+''.join(' '+z for z in r[3:]))
                need.append(seen[t])
            if new: out.append('G '+' '.join(p[g][1]));out+=new
            hints.append((next(r for k,r in p if k=='Q'),need))
        for k,r in ask:
            if k=='Q':out.append(' '.join(['Q',*r[:-1],str(int(r[-1])+o)]));cur=len(kinds)
            else:out.append(' '.join([k,*r]))
        nq=sum(1 for j,(k,_) in enumerate(ask) if k=='Q' and j+1<len(ask) and ask[j+1][0]=='N');kinds.append([nq,len(hints)])
        for q,need in hints: out.append('Q '+' '.join(q));out+=[f'N {p} 0 0' for p in need]
    open(A+name+'.events','w').write('\n'.join(out)+'\n');np.concatenate(vec).tofile(A+name+'.vectors');open(A+name+'.terms','w').write('\n'.join(terms)+'\n');json.dump(texts,open(T+name+'.json','w'));json.dump(kinds,open(f'/tmp/ll/{name}.kinds','w'));print(name,'questions and hints per conversation',kinds)
