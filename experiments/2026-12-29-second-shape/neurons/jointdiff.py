"""The best new version against the best rival, each at its own best way of waking."""
import numpy as np
from jointrun import job,V,M
from learn import spread
import multiprocessing as mp
if __name__=='__main__':
    with mp.Pool(4) as p: R={k:v for r,_ in p.map(job,V.items(),chunksize=1) for k,v in r.items()}
    a=('everything',M[1])
    for y in(('meaning + words',M[0]),('recipe',M[0]),('+ engram',M[1]),('+ neurons and spread',M[1])):
        s=[]
        for k in('questions','hints'):
            for j in(0,1):
                d=[np.subtract(p,q) for p,q in zip(R[(*a,k)][j],R[(*y,k)][j])];lo,hi=spread(d,draws=1500);s.append(f'{np.mean(np.concatenate(d)):+.1f} [{lo:+.1f},{hi:+.1f}]')
        print(a,'-',y,':',' | '.join(s))
