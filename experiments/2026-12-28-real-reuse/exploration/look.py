import pickle,collections,numpy as np
e=pickle.load(open('explore.pkl','rb'))
print('langs',collections.Counter(c[0] for v in e.values() for c in v).most_common(6))
S=[];top=[]
for u,v in e.items():
    v=[c for c in v if c[0]=='English']
    if not v: continue
    s=[[v[0]]]
    for a in v[1:]:
        if (a[1]-max(x[2] for x in s[-1])).total_seconds()>3600: s.append([a])
        else: s[-1].append(a)
    S.append(len(s)); span=(v[-1][2]-v[0][1]).days
    top.append((len(s),len(v),span,u))
S=np.array(S); print('users with English',len(S)); 
for k in(2,3,5,10,20,50,100): print('>=',k,'sessions:',(S>=k).sum(),'users,',S[S>=k].sum(),'sessions')
top.sort(reverse=True)
for n,c,sp,u in top[:15]: print(n,'sessions',c,'convs',sp,'days')
