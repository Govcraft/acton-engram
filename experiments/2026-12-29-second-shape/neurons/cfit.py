import sys,numpy as np,senses as S
C=S.cues  # one curve for every cue, with 15% keywords
sys.path.insert(0,'/home/user/engram/experiments/2026-12-28-associations')
import associations as a
A=[];N=[]
S.stand=lambda x,u:x
for g,X,Z,need in S.cues('questions',(.15,)):
    d=X[:,3]==0;A.append(Z[0][d]);N.append(np.isin(X[d,2],list(need)))
print(a.models.fit(np.concatenate(A).astype(float),np.concatenate(N)))
