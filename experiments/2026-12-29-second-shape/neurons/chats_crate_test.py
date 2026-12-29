import sys,json,re
sys.argv=['x','wildchat-test','/tmp/ll/replay-details-first']
sys.path.insert(0,'/home/user/engram/experiments/2026-12-29-second-shape/neurons')
import crate_steps as c;a=c.a
s=json.load(open(a.HERE/'settings.json'))['wildchat']['versions'];base=s['fading']
def st(sl,m,u,sp,link,thrift=1):
    x=re.sub(r'slope=\S+ middle=\S+',f'slope={sl} middle={m} rivals=50 usual={u} spread={sp}',base)
    return re.sub(r'thrift=\S+',f'thrift={thrift}',re.sub(r' link=\S+',f' link={link}',x))
old=a.results('wildchat-test');w=(.236,.0696);name='wildchat-test'
R=c.play(name+'-words0.25',{'links':st(.459,11.535,*w,.5),'no_links':st(.459,11.535,*w,.5).replace('hops=1','hops=0')},a.BUDGETS['wildchat'])
for (k,b),n in sorted(R.items()): print(b,k,round(a.score(name,n),1),*('vs '+q+' {:+.1f} [{:+.1f},{:+.1f}]'.format(*a.difference(name,n,old[q,b])) for q in('fading','plain','recipe')),'vs no links {:+.1f} [{:+.1f},{:+.1f}]'.format(*a.difference(name,n,R['no_links',b])),'wrong',round(a.wrong_wakes(n),1),flush=True)
