import sys,json
name=sys.argv[1];sys.argv=['x',name,'/tmp/ll/replay-details-first']
sys.path.insert(0,'/home/user/engram/experiments/2026-12-29-second-shape/neurons')
import crate_steps as c;a=c.a
s=json.load(open(a.HERE/'settings.json'))['wildchat' if 'wild' in name else 'locomo']['versions'];old=a.results(name)
g='graph-free-gists'
R=c.play(name,{'plain0':s['plain']+' least=0','graph0':s[g]+' least=0'},a.BUDGETS[name.split('-')[0]])
for b in a.BUDGETS[name.split('-')[0]]:
    for k in('plain0','graph0'):
        n=R[k,b];print(name,b,k,round(a.score(name,n),1),*('| against '+q+' {:+.1f} [{:+.1f},{:+.1f}]'.format(*a.difference(name,n,o)) for q,o in(('plain0',R['plain0',b]),('recipe',old['recipe',b]))),'wrong %.1f'%a.wrong_wakes(n),flush=True)
