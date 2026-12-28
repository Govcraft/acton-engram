# exploration only: 20% of users
import pickle,re,math,collections,numpy as np,sys
from multiprocessing import Pool
W=re.compile(r"[A-Za-z][A-Za-z0-9_'\-]+|\d[\d.,:/\-]*\d|\d")
def toks(s): return [w.lower().strip("'-_") for w in W.findall(s)]
def sessions(v,gap=3600):
    s=[[v[0]]]
    for a in v[1:]:
        if (a[1]-max(x[2] for x in s[-1])).total_seconds()>gap: s.append([a])
        else: s[-1].append(a)
    return s
def shing(t,k=8): return {tuple(t[i:i+k]) for i in range(max(1,len(t)-k+1))}
def user(v,maxlen):
    out=[];seen=set();act=0;rep=0;tot=0;prev=set()
    for s in sessions(v):
        ms=[];new=set()
        for c in s:
            for m in c[3]:
                if m in prev: continue      # regenerated turn or resent message
                prev.add(m); tot+=1
                act+=min(2000,len(m)/4)
                t=toks(m); sh=shing(t)
                if t and len(sh&seen)/len(sh)>=.5: rep+=1; new|=sh; continue
                new|=sh
                if len(m)<=maxlen and t: ms.append(t)
            act+=min(2000*len(c[3]),c[4]/4)
        seen|=new
        out.append((s[0][1].timestamp(),act,ms))
    return out,rep,tot
