import sys,json
name=sys.argv[1];sys.argv=['x',name,'/tmp/ll/replay-details-first']
sys.path.insert(0,'/home/user/engram/experiments/2026-12-29-second-shape/neurons')
import crate_steps as c;a=c.a
s=json.load(open(a.HERE/'settings.json'))['wildchat' if 'wild' in name else 'locomo']['versions']
O={'wildchat-test':'fading'}.get(name,'within');old=a.results(name)
R=c.play(name,{'plain0':s['plain']+' least=0','within0':s['within']+' least=0','similarity0':s['similarity']+' least=0'},a.BUDGETS[name.split('-')[0]])
for (k,b),n in sorted(R.items()):print(name,b,k,round(a.score(name,n),1),'was plain',round(a.score(name,old['plain',b]),1),'| against plain0 {:+.1f} [{:+.1f},{:+.1f}]'.format(*a.difference(name,n,R['plain0',b])),'| first test\'s whole against plain0 {:+.1f} [{:+.1f},{:+.1f}]'.format(*a.difference(name,old[O,b],R['plain0',b])),flush=True)
