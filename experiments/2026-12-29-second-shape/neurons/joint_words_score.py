"""usage: jw.py <engram-replay> <part> <kind> <share> <link,...>: the crate with keywords in its embeddings, against the recipe."""
import sys,subprocess,csv,collections,pathlib,numpy as np
P,part,kind,share,links=sys.argv[1:6];W='/tmp/assoc/'
U={'0':(.588,.024),'0.15':(.510,.0255),'0.25':(.459,.027),'0.35':(.409,.0295),'0.5':(.339,.034)}[share]
def run(name,V):
    out=f'{W}jw-{name}.csv';c=[P,'--out',out,'--recording',*(f'{W}{name}.{x}' for x in('events','vectors','terms')),'--budget','500','--budget','200']
    for k,v in V.items():c+=['--version-of',f'{k} {v}']
    subprocess.run(c,check=True);R=collections.defaultdict(list)
    for r in csv.DictReader(open(out)):R[r['version'],int(r['budget'])].append(r)
    return R
def cell(rows):return np.array([(float(r['share']),int(r['asked'])) for r in sorted(rows,key=lambda r:int(r['group']))])
def rng(a,b):
    d=np.random.default_rng(0);t=[]
    for _ in range(4000):
        s=d.integers(len(a),size=len(a));t.append((a[s,0]-b[s,0]).sum()/a[s,1].sum()*100)
    return '{:+.1f} [{:+.1f},{:+.1f}]'.format((a[:,0]-b[:,0]).sum()/a[:,1].sum()*100,*np.quantile(t,[.025,.975]))
name=f'{part}-{kind}' if share=='0' else f'{part}-words{share}-{kind}'
R=run(name,{f'link_{l}':f'engram slope=1.106 middle=4.184 rivals=50 usual={U[0]} spread={U[1]} thrift=0 hops={int(float(l)>0)} link={l if float(l)>0 else .1}' for l in links.split(',')})
B=run(f'{part}-{kind}',{'recipe':'recipe slope=33.218 middle=0.7406 least=0'})
for b in(500,200):
    ref=cell(B['recipe',b])
    for l in links.split(','):
        r=R[f'link_{l}',b];x=cell(r);print(part,kind,b,f'words {share} link {l}',f'{100*x[:,0].sum()/x[:,1].sum():.1f}','recipe '+rng(x,ref),'wrong %.1f'%(sum(int(q['wrong']) for q in r)/sum(int(q['wakings']) for q in r)),sep=' | ',flush=True)
