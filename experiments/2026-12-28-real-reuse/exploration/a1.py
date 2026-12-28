from feat import *
e=pickle.load(open('explore.pkl','rb'))
E={u:[c for c in v if c[0]=='English'] for u,v in e.items()}; E={u:v for u,v in E.items() if v}
df=collections.Counter()
L=[]
for v in E.values():
    w=set()
    for c in v:
        for m in c[3]: w|=set(toks(m[:4000])); L.append(len(m))
    df.update(w)
print('users',len(E),'vocab',len(df)); print('msg len pct',np.percentile(L,[10,25,50,75,90,95]))
for k in(1,2,5,10,25,50,100,250): print('words used by <=',k,'users:',sum(1 for x in df.values() if x<=k))
pickle.dump((len(E),df),open('df.pkl','wb'))
B={u:v for u,v in E.items() if len(sessions(v))>=5}
r=[user(v,2000) for v in B.values()]
print('users>=5 sessions',len(B),'repasted',sum(x[1] for x in r),'of',sum(x[2] for x in r))
pickle.dump({u:x[0] for u,x in zip(B,r)},open('sess.pkl','wb'))
n=[sum(len(m) for m in s[2])>0 for x in r for s in x[0]]; print('sessions with text',sum(n),len(n))
