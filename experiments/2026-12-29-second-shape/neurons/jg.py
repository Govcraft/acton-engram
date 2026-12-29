"""usage: jg.py part {name: (share, settings)} as JSON; everything against the recipe and against plain with words"""
import sys,subprocess,csv,collections,json,numpy as np
W='/tmp/assoc/';P='/tmp/ll/replay-details-first' if len(sys.argv)<4 else sys.argv[3]
part=sys.argv[1];V=json.loads(sys.argv[2])
def rng(a,b):
    d=np.random.default_rng(0);g=(a-b)[:,0];w=a[:,1];s=d.integers(len(a),size=(4000,len(a)));t=100*g[s].sum(1)/w[s].sum(1);return '{:+.1f} [{:+.1f},{:+.1f}]'.format(100*g.sum()/w.sum(),*np.quantile(t,[.025,.975]))
R={}
for k in('questions','hints'):
    for sh in sorted({v[0] for v in V.values()}):
        n=f'{part}-{k}' if not sh else f'{part}-words{sh}-{k}';o=f'{W}jg-{part}-{k}.csv'
        c=[P,'--out',o,'--recording',*(f'{W}{n}.{x}' for x in('events','vectors','terms')),'--budget','500','--budget','200']
        for a,(q,b) in V.items():
            if q==sh:c+=['--version-of',f'{a} {b}']
        subprocess.run(c,check=True)
        X=collections.defaultdict(list)
        for r in csv.DictReader(open(o)):X[r['version'],int(r['budget'])].append((int(r['group']),float(r['share']),int(r['asked'])))
        for (v,b),x in X.items():R[v,k,b]=np.array([y[1:] for y in sorted(x)])
f=next(iter(V))
for v in V:
    x=[R[v,k,b] for k in('questions','hints') for b in(500,200)];s=[100*y[:,0].sum()/y[:,1].sum() for y in x]
    print(v.ljust(22),*(f'{q:.1f}' for q in s),f'mean {np.mean(s):.1f}','against',f,*(rng(y,R[f,k,b]) for y,(k,b) in zip(x,[(k,b) for k in('questions','hints') for b in(500,200)])),sep=' | ',flush=True)
