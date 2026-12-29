import sys,json; sys.path.insert(0,'../../2026-12-28-associations')
import associations as a, reuse, pickle; from pathlib import Path
W=Path('/tmp/assoc')
def write(self,path,vectors,rarity=None):
    Path('/tmp/ll/texts').mkdir(exist_ok=True); json.dump([t.removeprefix(self.prompt) for t in self.texts],open(f'/tmp/ll/texts/{path.name}.json','w')); print(path.name,len(self.texts),flush=True); return rarity
a.Replay.write=write
if __name__=='__main__':
    a.stories(W); a.locomo(W)
    typed,_=pickle.loads((W/'wildchat.pkl').read_bytes()); print(len(typed),typed.most_common(12)); pickle.dump(dict(typed),open('/tmp/ll/texts/typed.pkl','wb'))
