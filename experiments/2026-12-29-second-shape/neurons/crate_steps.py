"""A build of the crate on the first test's data with the first test's settings."""
import sys,json,subprocess,csv,collections,pathlib,time
sys.path.insert(0,str(pathlib.Path(__file__).resolve().parents[2]/'2026-12-28-associations'))
import associations as a
W=pathlib.Path('/tmp/assoc');P=sys.argv[2]
def play(name,versions,budgets):
    out=W/f'new-{name}-{pathlib.Path(P).name}.csv';c=[P,'--out',str(out),'--recording',*(str(W/f'{name}.{x}') for x in('events','vectors','terms'))]
    for b in budgets:c+=['--budget',str(b)]
    for k,v in versions.items():c+=['--version-of',f'{k} {v}']
    subprocess.run(c,check=True);R=collections.defaultdict(list)
    for r in csv.DictReader(open(out)): R[r.pop('version'),int(r.pop('budget'))].append({k:float(v) for k,v in r.items()})
    return R
if __name__=='__main__':
    name=sys.argv[1];s=json.load(open(a.HERE/'settings.json'))['wildchat' if 'wild' in name else 'locomo']['versions'];t=time.time()
    whole='fading' if 'wild' in name else 'within'
    R=play(name,{whole:s[whole]},a.BUDGETS[name.split('-')[0]]);old=a.results(name)
    for v in(whole,):
        for b in sorted({b for _,b in R},reverse=True):
            n=R[v,b];print(name,b,v,f'now {a.score(name,n):.1f}, before {a.score(name,old[v,b]):.1f};',*(f'{x}: '+'{:+.1f} [{:+.1f},{:+.1f}]'.format(*a.difference(name,n,old[x,b])) for x in(v,'plain','recipe')),f'wrong {a.wrong_wakes(n):.1f} was {a.wrong_wakes(old[v,b]):.1f}',sep=' | ',flush=True)
    print(name,round(time.time()-t),'s')
