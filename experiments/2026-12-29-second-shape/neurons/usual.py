import sys,numpy as np
# usual average and spread of a cue's 50 best matches, measured on full memories
sys.argv.append('');name=sys.argv[1]
ls=open(f'/tmp/assoc/{name}.events').read().splitlines();L=int(ls[0].split()[1]);V=np.memmap(f'/tmp/assoc/{name}.vectors','<f4','r').reshape(-1,L)
M=[];S=[];ids=[]
for l in ls[1:]:
    k,*r=l.split()
    if k=='U':ids=[]
    elif k=='F':ids.append(int(r[2]))
    elif k in'MQ' and len(ids)>=50:
        t=np.sort(V[ids]@V[int(r[-1])])[-50:];M.append(t.mean());S.append(t.std())
print(name,len(M),round(np.mean(M),4),round(np.mean(S),4))
