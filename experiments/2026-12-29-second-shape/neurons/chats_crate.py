import sys,json,re
sys.argv=['x','wildchat-tuning','/tmp/ll/replay-details-first']
sys.path.insert(0,'/home/user/engram/experiments/2026-12-29-second-shape/neurons')
import crate_steps as c;a=c.a
s=json.load(open(a.HERE/'settings.json'))['wildchat']['versions'];base=s['fading']
def st(sl,m,u,sp,link,thrift=1):
    x=re.sub(r'slope=\S+ middle=\S+',f'slope={sl} middle={m} rivals=50 usual={u} spread={sp}',base)
    return re.sub(r'thrift=\S+',f'thrift={thrift}',re.sub(r' link=\S+',f' link={link}',x))
old=c.play('wildchat-tuning',{'old':base,'recipe':s['recipe']},a.BUDGETS['wildchat'])
def show(tag,name,V):
    R=c.play(name,V,a.BUDGETS['wildchat'])
    for (k,b),n in sorted(R.items()): print(tag,b,k,round(a.score('wildchat-tuning',n),1),*('vs '+q+' {:+.1f} [{:+.1f},{:+.1f}]'.format(*a.difference('wildchat-tuning',n,old[q,b])) for q in('old','recipe')),'wrong',round(a.wrong_wakes(n),1),flush=True)
T=sys.argv
u=(.2913,.0769);w=(.236,.0696)
show('words 0','wildchat-tuning',{'link_.1':st(.411,12.859,*u,.1),'link_.5':st(.411,12.859,*u,.5),'link_.95':st(.411,12.859,*u,.95)})
show('words .25','wildchat-tuning-words0.25',{'link_.1':st(.459,11.535,*w,.1),'link_.5':st(.459,11.535,*w,.5),'link_.95':st(.459,11.535,*w,.95)})
