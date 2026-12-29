import pickle,numpy as np
from learn import spread
Z,T=pickle.load(open('/tmp/ll/wrun.pkl','rb')); E='+ links in engram, past uses'
for x,y in ((E,'recipe'),('all, use links, half-life none',E),('all, use links, half-life 50','all, use links, half-life none'),('all, use links, half-life none','neurons, fixed links, engram, uses'),(E,'+ past uses'),('all, every link fades, half-life 200','all, use links, half-life none')):
    s=[]
    for j in(0,1):
        d=Z[x][j]-Z[y][j];d=d[~np.isnan(d)];lo,hi=spread([[v] for v in d],draws=2000);s.append(f'{d.mean():+.1f} [{lo:+.1f},{hi:+.1f}]')
    print(x,'-',y,':',' | '.join(s))
