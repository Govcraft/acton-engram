exec(open('a3.py').read().split("print('reuse by")[0])
K=sim>=TH
src=open('a3.py').read(); exec(src[src.index('def mh'):src.index("print('raw")])
sb=np.digitize(sim,[.05,.1,.15,.2,.25,.3,.4,.5,.6]); nn=np.minimum(n,5)
def sh(x,lo,hi): return (x>=lo)&(x<=hi)
print('given sim:')
for lo,hi in((1,1),(2,3),(4,999)):
    print(' misses',lo,hi,'vs0 | user,session,n,sim      ',mh(K&sh(m,lo,hi),K&(m==0),(u,i,nn,sb)))
    print('                 + gap since use',mh(K&sh(m,lo,hi),K&(m==0),(u,i,nn,sb,gs)))
gb=np.digitize(gs,[2,3,4,6,9,14,21,33])
print(' misses>=2 vs <=1, + gap band',mh(K&(m>=2),K&(m<=1),(u,i,nn,sb,gb)))
print(' misses>=2 vs 0, unmatched skips instead: gap>=3',mh(K&(m>=2)&(gs>=3),K&(m==0)&(gs>=3),(u,i,nn,sb,gs)))
for lo,hi in((2,2),(3,4),(5,8),(9,999)): print(' gap',lo,hi,'vs 1, given sim,n,m=0',mh(K&sh(gs,lo,hi)&(m==0),K&(gs==1)&(m==0),(u,i,nn,sb)))
for lo,hi in((2,2),(3,4),(5,8),(9,999)): print(' gap',lo,hi,'vs 1, given sim,n',mh(K&sh(gs,lo,hi),K&(gs==1),(u,i,nn,sb)))
