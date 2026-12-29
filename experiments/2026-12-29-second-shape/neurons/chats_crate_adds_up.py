import sys,json,re
sys.argv=['x','wildchat-tuning','/tmp/ll/replay-adds-up']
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
w=(.236,.0696)
add=lambda x,p:x+f' passed_on={p}'
show('words .25','wildchat-tuning-words0.25',{f'link_{l}_{p}':add(st(.459,11.535,*w,l),p) for l,p in((.25,.5),(.5,.5),(.95,.95),(.1,.5))}|{'plain':'plain slope=7.068 middle=1.0148 thrift=1 least=0'})
