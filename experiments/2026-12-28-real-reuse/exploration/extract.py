import pyarrow.parquet as p,glob,hashlib,pickle,re,collections
from multiprocessing import Pool
def h(*a): return hashlib.sha256('\x1f'.join(x or '' for x in a).encode()).hexdigest()
def one(f):
    out=[]; q=p.ParquetFile(f)
    for b in q.iter_batches(2000,columns=['timestamp','conversation','language','hashed_ip','header','conversation_hash']):
        for r in b.to_pylist():
            hd=r['header'] or {}
            u=h(r['hashed_ip'],hd.get('user-agent'),hd.get('accept-language'))
            c=r['conversation']; us=[t['content'] or '' for t in c if t['role']=='user']
            al=sum(len(t['content'] or '') for t in c if t['role']!='user')
            ts=[t['timestamp'] for t in c if t.get('timestamp')]
            out.append((u,r['language'],min(ts) if ts else r['timestamp'],max(ts) if ts else r['timestamp'],us,al,r['conversation_hash']))
    return out
if __name__=='__main__':
    by=collections.defaultdict(list)
    with Pool(4) as P:
        for o in P.imap(one,sorted(glob.glob('raw/*'))):
            for x in o: by[x[0]].append(x[1:])
    ex={};te={}
    for u,v in by.items():
        v.sort(key=lambda x:x[1]); (ex if int(u[:8],16)%5==0 else te)[u]=v
    pickle.dump(ex,open('explore.pkl','wb')); pickle.dump(te,open('held.pkl','wb'))
    print('users',len(by),'explore',len(ex),'held',len(te))
