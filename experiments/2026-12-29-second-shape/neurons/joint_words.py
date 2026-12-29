"""The joint memories with keywords mixed into the embeddings. Each memory counts for itself how rare a word is."""
import sys,json,math,os,collections,numpy as np
sys.path.insert(0,'/home/user/engram/experiments/2026-12-28-associations')
import associations as a
W='/tmp/assoc/'
for part in('joint-tuning','joint-test'):
    T=json.load(open(f'/tmp/ll/texts/{part}.json'));P='Instruct:'
    T=[t.split('Query:',1)[-1] if t.startswith(P) else t for t in T]
    st=a.stemmed(T);V=np.memmap(W+part+'.vectors','<f4','r').reshape(-1,1024)
    for kind in('questions','hints'):
        ls=open(f'{W}{part}-{kind}.events').read().splitlines();rows=[];rare=[];out={}
        blocks=[];
        for l in ls[1:]:
            if l[0]=='U':blocks.append([])
            blocks[-1].append(l)
        new=[];src=[];wv=[]
        for b in blocks:
            stored=[int(l.split()[-1]) for l in b if l[0]=='G']+[int(l.split()[3]) for l in b if l[0]=='F']
            r=a.rare_stems([st[i] for i in stored if True]);m={}
            def at(i):
                if i not in m:m[i]=len(src);src.append(i)
                return str(m[i])
            first=len(src)
            for l in b:
                f=l.split()
                if f[0]=='G':f[2]=at(int(f[2]))
                elif f[0]=='F':f[3]=at(int(f[3]))
                elif f[0]=='Q':f[-1]=at(int(f[-1]))
                new.append(' '.join(f))
            wv.append(a.keywords([st[i] for i in src[first:]],r))
        wv=np.vstack(wv);v=V[src]
        terms=open(W+part+'.terms').read().split('\n')
        for share in(.15,.25,.35,.5):
            n=f'{W}{part}-words{share}-{kind}'
            np.hstack([v*math.sqrt(1-share),wv*math.sqrt(share)]).astype('<f4').tofile(n+'.vectors')
            open(n+'.events','w').write('\n'.join(['D 2048',*new])+'\n');open(n+'.terms','w').write('\n'.join(terms[i] for i in src)+'\n')
        print(part,kind,len(src),flush=True)
