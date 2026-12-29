"""The crate on the joint memories: ordinary questions and hints asked of the same memory."""
import sys,json,re,subprocess,csv,collections,pathlib
import numpy as np
P,name=sys.argv[1],sys.argv[2];W=pathlib.Path('/tmp/assoc')
O='slope=33.218 middle=0.7406';N=lambda s,m:f'slope={s} middle={m} rivals=50 usual=0.588 spread=0.024'
F='thrift=0 hops=1 link=0.25'
V={'plain':f'plain {O} thrift=0','recipe':f'recipe {O} least=0','crate, one curve':f'engram {O} {F}',
 'crate, rivals':f'engram {N(1.106,4.184)} {F}','no links, one curve':f'engram {O} thrift=0','no links, rivals':f'engram {N(1.106,4.184)} thrift=0'}
for l in(.06,.1,.15,.35): V[f'crate, rivals, link {l}']=f'engram {N(1.106,4.184)} thrift=0 hops=1 link={l}'
out=W/f'jc-{name}.csv';c=[P,'--out',str(out),'--recording',*(str(W/f'{name}.{x}') for x in('events','vectors','terms')),'--budget','500','--budget','200']
for k,v in V.items():c+=['--version-of',f"{k.replace(' ','_').replace(',','')} {v}"]
subprocess.run(c,check=True)
R=collections.defaultdict(list)
for r in csv.DictReader(open(out)):R[r['version'],int(r['budget'])].append(r)
def cell(rows):
    return np.array([(float(r['share']),int(r['asked'])) for r in sorted(rows,key=lambda r:int(r['group']))])
def rng(a,b):
    d=np.random.default_rng(0);t=[]
    for _ in range(4000):
        s=d.integers(len(a),size=len(a));t.append((a[s,0]-b[s,0]).sum()/a[s,1].sum()*100)
    return '{:+.1f} [{:+.1f},{:+.1f}]'.format((a[:,0]-b[:,0]).sum()/a[:,1].sum()*100,*np.quantile(t,[.025,.975]))
for b in(500,200):
    ref=cell(R['recipe',b])
    for v in V:
        v=v.replace(' ','_').replace(',','');x=cell(R[v,b]);print(name,b,v.ljust(24),f'{100*x[:,0].sum()/x[:,1].sum():.1f}',rng(x,ref),'wrong %.1f'%(sum(int(r['wrong']) for r in R[v,b])/sum(int(r['wakings']) for r in R[v,b])),sep=' | ',flush=True)
