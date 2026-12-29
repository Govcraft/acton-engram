"""Two senses of a cue, meaning and meaning with words: each judged against its own rivals, then joined."""
import sys,numpy as np
W='/tmp/assoc/';part=sys.argv[1]
U={0:(.588,.024),.15:(.51,.0255),.25:(.459,.027),.35:(.409,.0295),.5:(.339,.034),1:None}
def stand(x,u,most=50):
    k=min(most,len(x));t=np.sort(x)[-k:];lack=1-k/most
    return (x-((1-lack)*t.mean()+lack*u[0]))/max((1-lack)*t.std()+lack*u[1],u[1]*.1)
def load(kind,share):
    n=f'{W}{part}-{kind}' if not share else f'{W}{part}-words{share}-{kind}'
    ls=open(n+'.events').read().splitlines();d=int(ls[0].split()[1]);V=np.memmap(n+'.vectors','<f4','r').reshape(-1,d);return ls[1:],V
def cues(kind,shares):
    D={s:load(kind,s) for s in shares};L=[D[s][0] for s in shares];g=-1;out=[]
    F=[]   # engram, tokens, place, is gist, row per share
    i=0;n=len(L[0])
    while i<n:
        f=[l[i].split() for l in L];k=f[0][0]
        if k=='U':F=[];eng=-1;g+=1;A=None
        elif k=='G':eng+=1;F.append((eng,int(f[0][1]),-1,1,*[int(x[2]) for x in f]))
        elif k=='F':F.append((eng,int(f[0][2]),int(f[0][1]),0,*[int(x[3]) for x in f]))
        elif k=='Q':
            need=set();j=i+1
            while j<n and L[0][j][0]=='N':need.add(int(L[0][j].split()[1]));j+=1
            if A is None:
                A=np.array(F);M=[np.asarray(D[s][1][A[:,4+q]]) for q,s in enumerate(shares)]
            Z=[stand(M[q]@D[s][1][int(f[q][-1])],U[s]) for q,s in enumerate(shares)]
            out.append((g,A,Z,need))
        i+=1
    return out
sig=lambda z:1/(1+np.exp(-1.106*(z-4.184)))
def score(C,join,link,budgets=(500,200)):
    R={b:{} for b in budgets}
    for g,A,Z,need in C:
        P=join([sig(z) for z in Z],Z)
        e=A[:,0];best=np.zeros(e.max()+1);np.maximum.at(best,e,P);P=np.maximum(P,link*best[e])
        o=np.lexsort((np.arange(len(P)),-P,A[:,3]))
        for b in budgets:
            left=b;got=0
            for i in o:
                if P[i]<.001:continue
                if A[i,1]<=left:
                    left-=A[i,1];got+=A[i,2] in need
                    if left<3:break
            r=R[b].setdefault(g,[0,0]);r[0]+=got/len(need);r[1]+=1
    return {b:np.array(list(R[b].values())) for b in budgets}
if __name__=='__main__':
    s=lambda x:100*x[:,0].sum()/x[:,1].sum()
    V={'mixed .15':((.15,),lambda P,Z:P[0]),'mixed .25':((.25,),lambda P,Z:P[0]),'meaning':((0,),lambda P,Z:P[0])}
    for w in(.15,.25,.35,.5):
        V[f'max 0,{w}']=((0,w),lambda P,Z:np.maximum(*P));V[f'mean 0,{w}']=((0,w),lambda P,Z:(P[0]+P[1])/2);V[f'either 0,{w}']=((0,w),lambda P,Z:1-(1-P[0])*(1-P[1]))
        V[f'max.7 0,{w}']=((0,w),lambda P,Z:np.maximum(P[0],.7*P[1]))
    cache={}
    for v,(sh,j) in V.items():
        row=[]
        for k in('questions','hints'):
            if (k,sh) not in cache:cache[k,sh]=cues(k,sh)
            x=score(cache[k,sh],j,.1);row+=[s(x[500]),s(x[200])]
        print(v.ljust(16),*(f'{r:.1f}' for r in row),f'mean {np.mean(row):.1f}',flush=True)
